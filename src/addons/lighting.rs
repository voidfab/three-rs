//! Port of `three.js/examples/jsm/lighting/LightProbeGrid.js` (the
//! `WebGPURenderer` grid) and `examples/jsm/tsl/lighting/LightProbeGridNode.js`
//! (three.js r187, 5f610f5, MIT; see LICENSE-three.js).
//!
//! A [`LightProbeGrid`] is a 3D grid of order-2 spherical-harmonic irradiance
//! probes: [`bake`](LightProbeGrid::bake) renders a cube map at every probe,
//! projects it to nine coefficients and packs them into one RGBA half-float
//! atlas, and the grid, a light, adds the atlas' trilinear read to every lit
//! node material (`LightProbeGridNode`).
//!
//! # What the port does differently
//!
//! The bake never leaves the GPU, as three's does not (TRS47; it projected on
//! the CPU over a read-back cube until the port had a `RenderTarget3D`): each
//! probe's cube is projected by a fullscreen quad into one row of a
//! `9 x probes` batch target (`projectSHNode`, a coefficient a fragment), and
//! seven repack quads (`repackNode`) draw the batch into the slices of the
//! atlas, a `RenderTarget3D` ([`RenderTarget::new_3d`]). Two differences, both
//! in what is shared and neither in a texel:
//!
//! - The batch target is `HalfFloatType` where three's is `FloatType`: the
//!   port's render targets have no `rgba32float` colour attachment. The
//!   repack copies a batch texel into the half-float atlas unchanged, so
//!   rounding the coefficient to half at the batch, as here, or at the atlas,
//!   as three does, is the same rounding once.
//! - Three pools the bake targets and materials across grids (module
//!   `let`s); the port keeps them on the grid, so two grids compile the bake
//!   shaders twice.
//!
//! Shadow-casting [`SunLight`](crate::addons::lights::SunLight)s are swapped
//! for fitted directional lights for the bake, as three's
//! `LightProbeGridUtils.js` `replaceSunLights()` / `restoreSunLights()` do
//! (their cascades follow the view camera, which a probe's cube camera is
//! not). The shadow maps are re-rendered with every face rather than frozen
//! for the bake (`LightShadow.autoUpdate` is not ported), which costs time and
//! not a texel.

use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::{Rc, Weak};

use crate::cameras::CubeCamera;
use crate::core::{ObjectRef, WeakObjectRef};
use crate::error::Error;
use crate::lights::{probe_grid_node, DirectionalLight, ShadowCamera};
use crate::materials::{Blending, MeshBasicNodeMaterial};
use crate::math::{Box3, Vector3};
use crate::nodes::node::{LiveValue, SettableValue};
use crate::nodes::tsl::{
    block, cube_texture_level, float, get_sh_irradiance_at_nodes, int, ivec2, loop_n, normal_world,
    position_world, screen_coordinate, texture_3d_sampled, texture_load, to_var, uniform,
    uniform_settable, vec3, vec3_join, vec4_join,
};
use crate::nodes::{NodeRef, Type, UniformGroup, UniformSource};
use crate::objects::{QuadMesh, Scene};
use crate::renderer::{CubeRenderTarget, RenderTarget, RenderTargetOptions, Renderer};
use crate::textures::{Data3DTexture, TextureFilter, TextureType};

/// `restoreSunLights( scene, replacements )` (`LightProbeGridUtils.js`) —
/// the bake lights leave the scene and their suns are shown again.
fn restore_sun_lights(scene: &Scene, replacements: &[(ObjectRef, ObjectRef)]) {
    for (sun_light, bake_light) in replacements {
        let target = bake_light
            .borrow()
            .light()
            .and_then(|light| light.target.clone());
        scene.remove(bake_light);
        if let Some(target) = target {
            scene.remove(&target);
        }
        sun_light.borrow_mut().visible = true;
    }
}

/// `ATLAS_PADDING` — the padding slices at each end of every atlas sub-volume
/// (a copy of the nearest edge slice), so the hardware trilinear filter never
/// reads across a sub-volume boundary.
pub const ATLAS_PADDING: u32 = 1;

/// Golden-angle increment for the equal-area Fibonacci sphere.
const GOLDEN_ANGLE: f64 = PI * (3.0 - 2.236_067_977_499_79);

/// `LightProbeGrid.bake()`'s `options`, three's defaults in
/// [`Default`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BakeOptions {
    /// `cubemapSize` — the resolution of each cube face, default 8.
    pub cubemap_size: u32,
    /// `near` — the cube camera's near plane, default 0.1.
    pub near: f64,
    /// `far` — the cube camera's far plane, default 100.
    pub far: f64,
    /// `bounces` — additional bounce passes, default 0. Only for a bake of the
    /// whole grid.
    pub bounces: u32,
    /// `sampleCount` — directions integrated per projection, default 512.
    pub sample_count: u32,
    /// `start` — the first probe to bake, default 0.
    pub start: usize,
    /// `count` — the probes to bake, default (`None`) the rest of the grid.
    pub count: Option<usize>,
    /// `pass` — the starting pass, default 0: direct light; later passes
    /// sample the previous pass.
    pub pass: u32,
}

impl Default for BakeOptions {
    fn default() -> Self {
        Self {
            cubemap_size: 8,
            near: 0.1,
            far: 100.0,
            bounces: 0,
            sample_count: 512,
            start: 0,
            count: None,
            pass: 0,
        }
    }
}

/// What the grid's node reads each draw, shared with it.
struct GridState {
    width: f64,
    height: f64,
    depth: f64,
    resolution: [u32; 3],
    bounding_box: Box3,
    falloff: f64,
    /// `this._renderTarget` — the atlas, a `RenderTarget3D` whose texture is
    /// `this.texture`; `None` until the first bake.
    render_target: Option<RenderTarget>,
    /// The bake's cube camera, batch target and materials, kept between bakes
    /// of this grid (three keeps them in module `let`s for every grid).
    kit: Option<BakeKit>,
    /// `this._bounceGrid` / `this._bouncePass`.
    bounce_grid: Option<LightProbeGrid>,
    bounce_pass: i64,
    /// `LightProbeGridUtils.js`' `_bakeLights` `WeakMap`: one bake light per
    /// `SunLight`, kept across bakes.
    sun_bake_lights: Vec<(WeakObjectRef, ObjectRef)>,
}

/// `ensureBakeTargets()` + `ensureBakeMaterials()`'s pool: the cube camera
/// and its half-float cube, the `9 x probes` batch target, the projection
/// quad and the seven repack quads with their two uniforms.
struct BakeKit {
    /// `cubemapSize, near, far` and `sampleCount`: a change rebuilds the kit.
    key: (u32, u64, u64, u32, usize),
    cube_camera: CubeCamera,
    batch: RenderTarget,
    sh_quad: QuadMesh,
    repack_quads: Vec<QuadMesh>,
    /// `_resolutionUniform` (`vec3`) and `_sliceZUniform` (`int`).
    resolution: SettableValue,
    slice_z: SettableValue,
}

impl BakeKit {
    fn key(options: &BakeOptions, total_probes: usize) -> (u32, u64, u64, u32, usize) {
        (
            options.cubemap_size,
            options.near.to_bits(),
            options.far.to_bits(),
            options.sample_count,
            total_probes,
        )
    }

    fn new(options: &BakeOptions, total_probes: usize) -> Result<Self, Error> {
        // `new CubeRenderTarget( cubemapSize, { type: HalfFloatType,
        // generateMipmaps: false } )`.
        let target = CubeRenderTarget::new(options.cubemap_size, TextureType::HalfFloat)?;
        let cube_camera = CubeCamera::new(options.near, options.far, target);

        // `new RenderTarget( 9, totalProbes, { type: FloatType, minFilter:
        // NearestFilter, magFilter: NearestFilter, depthBuffer: false } )`,
        // half float here (the module docs).
        let batch = RenderTarget::new_with_options(
            9,
            total_probes as u32,
            RenderTargetOptions {
                texture_type: TextureType::HalfFloat,
                samples: 0,
                depth_buffer: false,
                min_filter: TextureFilter::Nearest,
                mag_filter: TextureFilter::Nearest,
            },
        )?;

        let (resolution_node, resolution) = uniform_settable(Type::Vec3, vec![0.0; 3]);
        let (slice_z_node, slice_z) = uniform_settable(Type::I32, vec![0.0]);

        let sh_quad = QuadMesh::new(bake_material(project_sh_node(
            &cube_camera.render_target.texture,
            options.sample_count,
        )));
        let batch_texture = batch.texture();
        let repack_quads = (0..7)
            .map(|t| {
                QuadMesh::new(bake_material(repack_node(
                    &batch_texture,
                    t,
                    &resolution_node,
                    &slice_z_node,
                )))
            })
            .collect();

        Ok(Self {
            key: Self::key(options, total_probes),
            cube_camera,
            batch,
            sh_quad,
            repack_quads,
            resolution,
            slice_z,
        })
    }
}

/// A bake material: `new NodeMaterial()` with the pass as its output, no
/// depth test or write. The port's fullscreen passes write their fragment
/// node unblended.
fn bake_material(output: NodeRef) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.blending = Blending::No;
    material.depth_test = false;
    material.depth_write = false;
    material.fragment_node = Some(output);
    material
}

/// `projectSHNode( cube, sampleCount )` — the spherical-harmonic projection
/// pass. Each fragment of the 9-wide batch row computes a single SH
/// coefficient by integrating the captured cubemap over an equal-area
/// Fibonacci sphere, selecting the basis function for its column. Sampling
/// the cubemap by world direction keeps the projection independent of the
/// cube face layout.
///
/// Three picks the basis with `array( [ … ] ).element( coefIndex )`; the
/// port selects it from the same nine expressions, which is the same value.
fn project_sh_node(cube: &crate::textures::CubeTexture, sample_count: u32) -> NodeRef {
    let coef_index = to_var(None, screen_coordinate().x().to(Type::I32));
    let accum = to_var(None, vec3(0.0, 0.0, 0.0));
    let samples = f64::from(sample_count);

    let integrate = loop_n("i", int(i64::from(sample_count)), |i| {
        let fi = i.to(Type::F32);

        // Equal-area Fibonacci sphere direction.
        let z = float(1.0).sub(fi.mul(2.0).add(1.0).div(samples));
        let r = z.mul(z.clone()).one_minus().max(0.0).sqrt();
        let phi = fi.mul(GOLDEN_ANGLE);
        let dir = to_var(None, vec3_join(vec![r.mul(phi.cos()), z, r.mul(phi.sin())]));

        let radiance = cube_texture_level(cube, dir.clone(), float(0.0)).rgb();

        // The L2 SH basis function for this fragment's coefficient.
        let (x, y, zc) = (dir.x(), dir.y(), dir.z());
        let bases = [
            float(0.282095),
            y.mul(0.488603),
            zc.mul(0.488603),
            x.mul(0.488603),
            x.mul(y.clone()).mul(1.092548),
            y.mul(zc.clone()).mul(1.092548),
            zc.mul(zc.clone()).mul(3.0).sub(1.0).mul(0.315392),
            x.mul(zc.clone()).mul(1.092548),
            x.mul(x.clone()).sub(y.mul(y.clone())).mul(0.546274),
        ];
        let basis = bases
            .into_iter()
            .enumerate()
            .rev()
            .reduce(|(_, otherwise), (k, value)| {
                (k, coef_index.equal(int(k as i64)).select(value, otherwise))
            })
            .map(|(_, basis)| basis)
            .expect("nine bases");

        vec![accum.add_assign(radiance.mul(basis))]
    });

    // Equal-area quadrature: each direction covers 4*PI / sampleCount.
    let norm = 4.0 * PI / samples;
    block(
        vec![coef_index.clone(), accum.clone(), integrate],
        vec4_join(vec![accum.mul(norm), float(1.0)]),
    )
}

/// `repackNode( batch, textureIndex, resolution, sliceZ )` — one of the
/// seven SH textures: the nine projected coefficients of the probe at the
/// current texel, read from the batch, packed four floats a texel.
fn repack_node(
    batch: &crate::textures::Texture,
    texture_index: usize,
    resolution: &NodeRef,
    slice_z: &NodeRef,
) -> NodeRef {
    let ix = screen_coordinate().x().to(Type::I32);
    let iy = screen_coordinate().y().to(Type::I32);
    let nx = resolution.x().to(Type::I32);
    let ny = resolution.y().to(Type::I32);
    let probe_index = ix.add(iy.mul(nx.clone())).add(slice_z.mul(nx).mul(ny));

    let c = |k: i64| texture_load(batch, ivec2(int(k), probe_index.clone()));
    let join = |parts: Vec<NodeRef>| vec4_join(parts);

    match texture_index {
        0 => join(vec![c(0).xyz(), c(1).x()]),
        1 => join(vec![c(1).yz(), c(2).xy()]),
        2 => join(vec![c(2).z(), c(3).xyz()]),
        3 => join(vec![c(4).xyz(), c(5).x()]),
        4 => join(vec![c(5).yz(), c(6).xy()]),
        5 => join(vec![c(6).z(), c(7).xyz()]),
        _ => join(vec![c(8).xyz(), float(0.0)]),
    }
}

/// `class LightProbeGrid extends Light` — a 3D grid of L2 spherical-harmonic
/// irradiance probes that gives position-dependent diffuse global
/// illumination.
///
/// [`node`](Self::node) is the grid's `Object3D`: add it to the scene and
/// every lit node material picks up the baked irradiance, as an ambient light
/// would add its colour. The volume is centred on the node's position. The
/// handle is shared: a clone is the same grid, as a JavaScript reference is.
#[derive(Clone)]
pub struct LightProbeGrid {
    /// The grid's `Object3D` (a light; `light.intensity` scales the
    /// irradiance).
    pub node: ObjectRef,
    state: Rc<RefCell<GridState>>,
}

impl std::fmt::Debug for LightProbeGrid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let state = self.state.borrow();
        f.debug_struct("LightProbeGrid")
            .field("width", &state.width)
            .field("height", &state.height)
            .field("depth", &state.depth)
            .field("resolution", &state.resolution)
            .field("falloff", &state.falloff)
            .field("baked", &state.render_target.is_some())
            .finish()
    }
}

impl LightProbeGrid {
    /// `new LightProbeGrid( width, height, depth, widthProbes, heightProbes,
    /// depthProbes )`: a probe count left `None` is `Math.max( 2,
    /// Math.round( size ) + 1 )`.
    pub fn new(
        width: f64,
        height: f64,
        depth: f64,
        width_probes: Option<u32>,
        height_probes: Option<u32>,
        depth_probes: Option<u32>,
    ) -> Self {
        let count = |size: f64, probes: Option<u32>| {
            probes.unwrap_or_else(|| ((size.round() + 1.0).max(2.0)) as u32)
        };
        let grid = Self {
            node: probe_grid_node(),
            state: Rc::new(RefCell::new(GridState {
                width,
                height,
                depth,
                resolution: [
                    count(width, width_probes),
                    count(height, height_probes),
                    count(depth, depth_probes),
                ],
                bounding_box: Box3::default(),
                falloff: 0.0,
                render_target: None,
                kit: None,
                bounce_grid: None,
                bounce_pass: -1,
                sun_bake_lights: Vec::new(),
            })),
        };
        grid.update_bounding_box();
        grid
    }

    /// `this.width`, `this.height`, `this.depth` — the volume's full size.
    pub fn size(&self) -> (f64, f64, f64) {
        let state = self.state.borrow();
        (state.width, state.height, state.depth)
    }

    /// `this.resolution` — the probes along each axis.
    pub fn resolution(&self) -> [u32; 3] {
        self.state.borrow().resolution
    }

    /// `this.boundingBox` — the world-space box, refreshed by
    /// [`update_bounding_box`](Self::update_bounding_box) and every bake.
    pub fn bounding_box(&self) -> Box3 {
        self.state.borrow().bounding_box
    }

    /// `this.falloff` — the distance past the volume over which the grid
    /// fades out; 0 (the default) applies it everywhere, clamped.
    pub fn falloff(&self) -> f64 {
        self.state.borrow().falloff
    }

    /// `this.falloff = value`. Whether it is zero decides the node's shape
    /// (`if ( light.falloff > 0 )` at setup), so crossing zero rebuilds it.
    pub fn set_falloff(&self, falloff: f64) {
        let was = self.state.borrow().falloff > 0.0;
        self.state.borrow_mut().falloff = falloff;
        if was != (falloff > 0.0) {
            self.rebuild_node();
        }
    }

    /// `this.texture` — the RGBA atlas holding the seven packed SH
    /// sub-volumes stacked along Z, `None` before the first bake.
    pub fn texture(&self) -> Option<Data3DTexture> {
        self.state
            .borrow()
            .render_target
            .as_ref()
            .and_then(RenderTarget::texture_3d)
    }

    /// `this._renderTarget` — the `RenderTarget3D` the bake draws the atlas
    /// into, `None` before the first bake.
    pub fn render_target(&self) -> Option<RenderTarget> {
        self.state.borrow().render_target.clone()
    }

    /// The nine coefficients of the probe at `( ix, iy, iz )` as the atlas
    /// holds them (half floats, widened back), read back from the GPU: what
    /// the grid's node reads at that probe's texel centre. `Ok( None )` before
    /// the first bake.
    ///
    /// # Errors
    ///
    /// Whatever the slice readback fails with.
    pub fn probe_coefficients(
        &self,
        renderer: &mut Renderer,
        ix: u32,
        iy: u32,
        iz: u32,
    ) -> Result<Option<[Vector3; 9]>, Error> {
        let Some(atlas) = self.texture() else {
            return Ok(None);
        };
        let [nx, _, nz] = self.resolution();
        let padded = nz + 2 * ATLAS_PADDING;
        let mut s = [[0.0_f32; 4]; 7];
        for (t, texel) in s.iter_mut().enumerate() {
            let z = t as u32 * padded + ATLAS_PADDING + iz;
            let (_, _, pixels) = renderer.read_3d_slice_rgba16f(&atlas, z)?;
            let i = ((iy * nx + ix) * 4) as usize;
            texel.copy_from_slice(&pixels[i..i + 4]);
        }
        let v = |x: f32, y: f32, z: f32| Vector3::new(x as f64, y as f64, z as f64);
        Ok(Some([
            v(s[0][0], s[0][1], s[0][2]),
            v(s[0][3], s[1][0], s[1][1]),
            v(s[1][2], s[1][3], s[2][0]),
            v(s[2][1], s[2][2], s[2][3]),
            v(s[3][0], s[3][1], s[3][2]),
            v(s[3][3], s[4][0], s[4][1]),
            v(s[4][2], s[4][3], s[5][0]),
            v(s[5][1], s[5][2], s[5][3]),
            v(s[6][0], s[6][1], s[6][2]),
        ]))
    }

    /// `getProbePosition( ix, iy, iz, target )` — the world-space position of
    /// the probe at those grid indices, from the node's `position`.
    pub fn probe_position(&self, ix: u32, iy: u32, iz: u32) -> Vector3 {
        let pos = self.node.borrow().position;
        let state = self.state.borrow();
        let [rx, ry, rz] = state.resolution;
        let (w, h, d) = (state.width, state.height, state.depth);
        let at = |p: f64, size: f64, i: u32, r: u32| {
            if r > 1 {
                p - size / 2.0 + i as f64 * size / (r - 1) as f64
            } else {
                p
            }
        };
        Vector3::new(
            at(pos.x, w, ix, rx),
            at(pos.y, h, iy, ry),
            at(pos.z, d, iz, rz),
        )
    }

    /// `updateBoundingBox()` — the world-space box from the node's position
    /// and the grid's size.
    pub fn update_bounding_box(&self) {
        let center = self.node.borrow().position;
        let mut state = self.state.borrow_mut();
        let size = Vector3::new(state.width, state.height, state.depth);
        state.bounding_box.set_from_center_and_size(&center, &size);
    }

    /// `bake( renderer, scene, options )` — renders a cube map at each probe
    /// and projects it to L2 SH on the GPU, then, with `bounces`, repeats the
    /// capture with the previous pass lighting the scene, one bounce per pass.
    /// Nothing is read back, so it never waits on the GPU.
    ///
    /// # Errors
    ///
    /// [`Error::LightProbeGrid`] with three's message for a range or pass
    /// three refuses, and whatever making the bake targets fails with.
    pub fn bake(
        &self,
        renderer: &mut Renderer,
        scene: &mut Scene,
        options: &BakeOptions,
    ) -> Result<(), Error> {
        let [nx, ny, nz] = self.resolution();
        let total = (nx * ny * nz) as usize;
        let start = options.start;
        let first_pass = options.pass;
        let bounces = options.bounces;

        if start > total {
            return Err(Error::LightProbeGrid {
                reason: "Invalid probe range.",
            });
        }
        let count = options.count.unwrap_or(total - start);
        let end = start + count;
        if end > total {
            return Err(Error::LightProbeGrid {
                reason: "Invalid probe range.",
            });
        }
        if bounces > 0 && count != total {
            return Err(Error::LightProbeGrid {
                reason: "For ranged baking, use pass instead of bounces.",
            });
        }
        if count == 0 {
            return Ok(());
        }
        if first_pass > 0 && start > 0 && self.state.borrow().bounce_pass != i64::from(first_pass) {
            return Err(Error::LightProbeGrid {
                reason: "Start each indirect pass at probe 0.",
            });
        }

        self.ensure_texture()?;
        self.update_bounding_box();

        // Bind the pooled bake resources to the current textures.
        let key = BakeKit::key(options, total);
        let stale = self
            .state
            .borrow()
            .kit
            .as_ref()
            .is_none_or(|kit| kit.key != key);
        if stale {
            let kit = BakeKit::new(options, total)?;
            self.state.borrow_mut().kit = Some(kit);
        }
        let mut kit = self
            .state
            .borrow_mut()
            .kit
            .take()
            .expect("three-rs: the bake kit was just made");
        kit.resolution
            .set(vec![f64::from(nx), f64::from(ny), f64::from(nz)]);

        // Save renderer / scene state to restore after the bake.
        let current_render_target = renderer.render_target();
        let current_active_cube_face = renderer.active_cube_face();
        let current_active_mipmap_level = renderer.active_mipmap_level();
        let current_auto_clear = renderer.auto_clear;
        let atlas = self
            .render_target()
            .expect("three-rs: the atlas was just made");
        let current_viewport = atlas.viewport();

        let visible = self.node.borrow().visible;
        self.node.borrow_mut().visible = false;
        // The scene is static during the bake: update it once.
        scene.update_matrix_world();

        let replaced_sun_lights = self.replace_sun_lights(scene);

        for pass in first_pass..=first_pass + bounces {
            self.update_bounce_grid(renderer, scene, pass, start);
            self.capture_probes(renderer, scene, &mut kit, start, end);
            self.repack_probes(renderer, &kit, start, end);
        }

        // Restore renderer / scene state (pooled targets and materials kept).
        atlas.set_viewport(
            current_viewport.x,
            current_viewport.y,
            current_viewport.z,
            current_viewport.w,
        );
        renderer.set_render_target_face(
            current_render_target,
            current_active_cube_face,
            current_active_mipmap_level,
        );
        renderer.auto_clear = current_auto_clear;
        if let Some(replacements) = replaced_sun_lights {
            restore_sun_lights(scene, &replacements);
        }
        self.node.borrow_mut().visible = visible;
        if let Some(bounce) = &self.state.borrow().bounce_grid {
            scene.remove(&bounce.node);
        }
        self.state.borrow_mut().kit = Some(kit);
        Ok(())
    }

    /// [`bake`](Self::bake) for a caller written against the readback bake
    /// (the web shell awaits it): the bake no longer waits on anything, so
    /// this is `bake` itself.
    ///
    /// # Errors
    ///
    /// As [`bake`](Self::bake).
    pub async fn bake_async(
        &self,
        renderer: &mut Renderer,
        scene: &mut Scene,
        options: &BakeOptions,
    ) -> Result<(), Error> {
        self.bake(renderer, scene, options)
    }

    /// `replaceSunLights( scene )` (`LightProbeGridUtils.js`) — every visible,
    /// shadow-casting `SunLight` is hidden and a `DirectionalLight` fitted to
    /// the shadow casters takes its place: the casters' bounding sphere
    /// (radius at least 1) is the shadow camera's square, `0.5 r` to `3.5 r`
    /// deep, the light `2 r` from the centre along the sun's direction. The
    /// replacements, or `None` without such a sun, go to
    /// [`restore_sun_lights`].
    fn replace_sun_lights(&self, scene: &Scene) -> Option<Vec<(ObjectRef, ObjectRef)>> {
        let mut sun_lights = Vec::new();
        scene.node.traverse(&mut |object| {
            let o = object.borrow();
            if o.object_type == "SunLight" && o.visible && o.cast_shadow {
                sun_lights.push(object.clone());
            }
        });
        if sun_lights.is_empty() {
            return None;
        }

        let mut caster_box = Box3::default();
        caster_box.make_empty();
        scene.node.traverse(&mut |object| {
            let is_caster = {
                let o = object.borrow();
                o.is_mesh() && o.cast_shadow
            };
            if is_caster {
                caster_box.expand_by_object(object, false);
            }
        });
        let caster_sphere = caster_box.get_bounding_sphere();
        let center = caster_sphere.center;
        let radius = caster_sphere.radius.max(1.0);

        let mut replacements = Vec::new();
        for sun_light in sun_lights {
            let bake_light = {
                let mut state = self.state.borrow_mut();
                state
                    .sun_bake_lights
                    .retain(|(sun, _)| sun.upgrade().is_some());
                let cached = state.sun_bake_lights.iter().find_map(|(sun, light)| {
                    sun.upgrade()
                        .filter(|sun| ObjectRef::ptr_eq(sun, &sun_light))
                        .map(|_| light.clone())
                });
                cached.unwrap_or_else(|| {
                    let light = DirectionalLight::new(crate::math::Color::from_hex(0xffffff), 1.0);
                    light.borrow_mut().cast_shadow = true;
                    state
                        .sun_bake_lights
                        .push((sun_light.downgrade(), light.clone()));
                    light
                })
            };

            let (color, intensity, map_size, sun_world) = {
                let sun = sun_light.borrow();
                let light = sun.light().expect("a SunLight is a light");
                let shadow = light.shadow.as_ref().expect("a SunLight has a shadow");
                (
                    light.light.color,
                    light.light.intensity,
                    shadow.map_size,
                    sun.matrix_world,
                )
            };
            let mut sun_direction = Vector3::default();
            sun_direction
                .set_from_matrix_position(&sun_world)
                .normalize();

            let target = {
                let mut object = bake_light.borrow_mut();
                let light = object.light_mut().expect("a DirectionalLight is a light");
                light.light.color = color;
                light.light.intensity = intensity;
                let shadow = light
                    .shadow
                    .as_mut()
                    .expect("a DirectionalLight has a shadow");
                shadow.map_size = map_size;
                if let ShadowCamera::Orthographic(camera) = &mut shadow.camera {
                    camera.left = -radius;
                    camera.right = radius;
                    camera.top = radius;
                    camera.bottom = -radius;
                    camera.near = radius * 0.5;
                    camera.far = radius * 3.5;
                    camera.update_projection_matrix();
                }
                let target = light
                    .target
                    .clone()
                    .expect("a DirectionalLight has a target");
                let mut position = center;
                position.add_scaled_vector(&sun_direction, radius * 2.0);
                object.position = position;
                target
            };
            target.borrow_mut().position = center;

            scene.add(&bake_light);
            scene.add(&target);
            target.update_matrix_world(false);
            bake_light.update_matrix_world(false);

            sun_light.borrow_mut().visible = false;
            replacements.push((sun_light, bake_light));
        }
        Some(replacements)
    }

    /// `_updateBounceGrid( renderer, scene, pass, start )` — before an
    /// indirect pass starts at probe 0, snapshot the atlas into a second grid
    /// that lights the captures while this one is rewritten.
    fn update_bounce_grid(
        &self,
        renderer: &mut Renderer,
        scene: &mut Scene,
        pass: u32,
        start: usize,
    ) {
        if pass == 0 {
            if start == 0 {
                self.state.borrow_mut().bounce_pass = -1;
            }
            return;
        }

        if start == 0 {
            let bounce = self.state.borrow().bounce_grid.clone();
            let bounce = match bounce {
                Some(bounce) => bounce,
                None => {
                    let bounce = {
                        let state = self.state.borrow();
                        let [rx, ry, rz] = state.resolution;
                        LightProbeGrid::new(
                            state.width,
                            state.height,
                            state.depth,
                            Some(rx),
                            Some(ry),
                            Some(rz),
                        )
                    };
                    bounce
                        .ensure_texture()
                        .expect("three-rs: the bounce atlas has this grid's own size");
                    bounce
                }
            };
            let source = self.texture().expect("three-rs: the atlas exists");
            let destination = bounce.texture().expect("three-rs: the bounce atlas exists");
            renderer.copy_texture_3d_to_texture_3d(&source, &destination);
            let mut state = self.state.borrow_mut();
            state.bounce_grid = Some(bounce);
            state.bounce_pass = i64::from(pass);
        }

        let state = self.state.borrow();
        let bounce = state
            .bounce_grid
            .as_ref()
            .expect("three-rs: an indirect pass has its bounce grid");
        {
            let mut bounce_state = bounce.state.borrow_mut();
            bounce_state.bounding_box = state.bounding_box;
            bounce_state.falloff = state.falloff;
        }
        let intensity = self
            .node
            .borrow()
            .light()
            .map_or(1.0, |light| light.light.intensity);
        if let Some(light) = bounce.node.borrow_mut().light_mut() {
            light.light.intensity = intensity;
        }
        bounce.rebuild_node();
        scene.add(&bounce.node);
    }

    /// `_captureProbes( renderer, scene, start, end )` — a cube at each probe
    /// in `start..end` (X, then Z, then Y), projected into its batch row.
    fn capture_probes(
        &self,
        renderer: &mut Renderer,
        scene: &mut Scene,
        kit: &mut BakeKit,
        start: usize,
        end: usize,
    ) {
        let [nx, ny, nz] = self.resolution();
        let (nx, ny, nz) = (nx as usize, ny as usize, nz as usize);
        let probes_per_layer = nx * nz;

        for probe_index in start..end {
            let ix = probe_index % nx;
            let iy = probe_index / probes_per_layer;
            let iz = (probe_index / nx) % nz;

            let position = self.probe_position(ix as u32, iy as u32, iz as u32);
            kit.cube_camera.node.borrow_mut().position = position;
            kit.cube_camera.node.update_matrix_world(false);

            // The cube faces must be cleared per face.
            renderer.auto_clear = true;
            kit.cube_camera.update(renderer, scene);

            // Keep batch rows in texture order (X, Y, Z).
            let batch_row = ix + iy * nx + iz * nx * ny;

            renderer.auto_clear = false;
            kit.batch.set_viewport(0.0, batch_row as f64, 9.0, 1.0);
            renderer.set_render_target(Some(kit.batch.clone()));
            renderer.render_quad(&kit.sh_quad);
        }
    }

    /// `_repackProbes( renderer, start, end )` — packs a probe range into the
    /// live atlas, including its boundary padding: each complete row run of a
    /// Z slice is one viewport, drawn by the seven repack quads into their
    /// sub-volume's slice (and, at either end of the grid, its padding
    /// slice).
    fn repack_probes(&self, renderer: &mut Renderer, kit: &BakeKit, start: usize, end: usize) {
        let [nx, ny, nz] = self.resolution();
        let (nx, ny, nz) = (nx as usize, ny as usize, nz as usize);
        let probes_per_layer = nx * nz;
        let start_y = start / probes_per_layer;
        let end_y = end / probes_per_layer;
        let padded_slices = (nz + 2 * ATLAS_PADDING as usize) as u32;
        let padding = ATLAS_PADDING;
        let render_target = self.render_target().expect("three-rs: the atlas exists");
        let clamp = |v: i64| v.clamp(0, nx as i64) as usize;

        // Map the horizontal bake range to contiguous rows in each Z slice.
        for iz in 0..nz {
            let slice_start =
                start_y * nx + clamp((start % probes_per_layer) as i64 - (iz * nx) as i64);
            let slice_end = end_y * nx + clamp((end % probes_per_layer) as i64 - (iz * nx) as i64);

            let mut probe_index = slice_start;
            while probe_index < slice_end {
                let ix = probe_index % nx;
                let iy = probe_index / nx;

                // Coalesce complete rows within a slice into one rectangle.
                let width = (nx - ix).min(slice_end - probe_index);
                let mut height = 1;
                if width == nx {
                    height = (ny - iy).min((slice_end - probe_index) / nx);
                }

                render_target.set_viewport(ix as f64, iy as f64, width as f64, height as f64);
                kit.slice_z.set(vec![iz as f64]);

                for (t, quad) in kit.repack_quads.iter().enumerate() {
                    let base = t as u32 * padded_slices;

                    renderer.set_render_target_face(
                        Some(render_target.clone()),
                        base + padding + iz as u32,
                        0,
                    );
                    renderer.render_quad(quad);

                    if iz == 0 {
                        renderer.set_render_target_face(Some(render_target.clone()), base, 0);
                        renderer.render_quad(quad);
                    }

                    if iz == nz - 1 {
                        renderer.set_render_target_face(
                            Some(render_target.clone()),
                            base + padding + nz as u32,
                            0,
                        );
                        renderer.render_quad(quad);
                    }
                }

                probe_index += width * height;
            }
        }
    }

    /// `_ensureTextures()` — the atlas, a `RenderTarget3D` of `nx x ny x 7 (
    /// nz + 2 )`, half float, `LinearFilter` both ways, no mipmaps and no
    /// depth buffer, made once.
    fn ensure_texture(&self) -> Result<(), Error> {
        if self.state.borrow().render_target.is_some() {
            return Ok(());
        }
        let [nx, ny, nz] = self.resolution();
        // Atlas depth: 7 sub-volumes, each with ATLAS_PADDING slices at both ends.
        let atlas_depth = 7 * (nz + 2 * ATLAS_PADDING);
        let target = RenderTarget::new_3d(
            nx,
            ny,
            atlas_depth,
            RenderTargetOptions {
                texture_type: TextureType::HalfFloat,
                samples: 0,
                depth_buffer: false,
                min_filter: TextureFilter::Linear,
                mag_filter: TextureFilter::Linear,
            },
        )?;
        if let Some(volume) = target.texture_3d() {
            volume.set_mag_filter(TextureFilter::Linear);
        }
        self.state.borrow_mut().render_target = Some(target);
        self.rebuild_node();
        Ok(())
    }

    /// `LightProbeGridNode.setup()` again: the light's node from the current
    /// atlas and falloff, `None` before there is an atlas.
    fn rebuild_node(&self) {
        let node = self.texture().map(|atlas| {
            let falloff = self.state.borrow().falloff > 0.0;
            light_probe_grid_node(&self.state, &self.node, &atlas, falloff)
        });
        if let Some(light) = self.node.borrow_mut().light_mut() {
            light.color_node = node;
        }
    }

    /// `dispose()` — drops the bounce grid and the atlas; the grid adds
    /// nothing until it is baked again.
    pub fn dispose(&self) {
        {
            let mut state = self.state.borrow_mut();
            state.bounce_grid = None;
            state.bounce_pass = -1;
            state.render_target = None;
            state.kit = None;
        }
        self.rebuild_node();
    }
}

/// A `uniform()` the renderer re-reads each draw from the grid's state —
/// `LightProbeGridNode.update()` copying it in.
fn live(state: &Rc<RefCell<GridState>>, ty: Type, read: fn(&GridState) -> Vec<f64>) -> NodeRef {
    let state: Weak<RefCell<GridState>> = Rc::downgrade(state);
    uniform(
        UniformSource::Live(LiveValue::new(move || match state.upgrade() {
            Some(state) => read(&state.borrow()),
            None => vec![0.0; ty.components()],
        })),
        ty,
        UniformGroup::Object,
        None,
    )
}

/// `LightProbeGridNode.setup( builder )`'s irradiance: the atlas read at the
/// surface position, offset half a probe spacing along the normal and
/// remapped to texel centres, times `light.intensity`, and with a falloff
/// past the volume when `falloff > 0`.
fn light_probe_grid_node(
    state: &Rc<RefCell<GridState>>,
    light: &ObjectRef,
    atlas: &Data3DTexture,
    falloff: bool,
) -> NodeRef {
    let min = live(state, Type::Vec3, |s| {
        let m = s.bounding_box.min;
        vec![m.x, m.y, m.z]
    });
    let max = live(state, Type::Vec3, |s| {
        let m = s.bounding_box.max;
        vec![m.x, m.y, m.z]
    });
    let res = live(state, Type::Vec3, |s| {
        s.resolution.iter().map(|&r| r as f64).collect()
    });
    let falloff_uniform = live(state, Type::F32, |s| vec![s.falloff]);
    let light = light.downgrade();
    let intensity = uniform(
        UniformSource::Live(LiveValue::new(move || {
            let intensity = light
                .upgrade()
                .and_then(|node| node.borrow().light().map(|l| l.light.intensity));
            vec![intensity.unwrap_or(0.0)]
        })),
        Type::F32,
        UniformGroup::Object,
        None,
    );

    let range = max.sub(min.clone());
    let res_minus_one = res.sub(1.0);
    let spacing = range.div(res_minus_one.clone());

    // Offset along the normal by half a probe spacing, then remap to texel centers.

    let sample_pos = position_world().add(normal_world().mul(spacing).mul(0.5));
    let uvw = sample_pos
        .sub(min.clone())
        .div(range)
        .clamp(0.0, 1.0)
        .mul(res_minus_one)
        .div(res.clone())
        .add(vec3(0.5, 0.5, 0.5).div(res.clone()));

    let result = evaluate_grid_irradiance(atlas, uvw, res, normal_world());

    let mut irradiance = result.mul(intensity);

    // Optional smooth boundary for blending grids; falloff 0 applies everywhere.

    if falloff {
        let outside = min
            .sub(position_world())
            .max(0.0)
            .add(position_world().sub(max).max(0.0));
        let weight = outside
            .length()
            .smoothstep(0.0, falloff_uniform)
            .one_minus();
        irradiance = irradiance.mul(weight);
    }

    irradiance
}

/// `evaluateGridIrradiance( atlas, uvw, res, normal )` — the seven RGBA
/// sub-volumes read at `uvw` (each `nz + 2` slices deep), unpacked to nine
/// `vec3` coefficients and evaluated for `normal`, clamped at zero.
pub(crate) fn evaluate_grid_irradiance(
    atlas: &Data3DTexture,
    uvw: NodeRef,
    res: NodeRef,
    normal: NodeRef,
) -> NodeRef {
    let atlas = texture_3d_sampled(atlas);
    let nz = res.z();
    let padded_slices = nz.add(2.0 * f64::from(ATLAS_PADDING));
    let atlas_depth = padded_slices.mul(7.0);
    let uvz_base = uvw.z().mul(nz).add(f64::from(ATLAS_PADDING));

    let slice = |t: f64| {
        atlas.sample(vec3_join(vec![
            uvw.xy(),
            uvz_base.add(padded_slices.mul(t)).div(atlas_depth.clone()),
        ]))
    };
    let s: [NodeRef; 7] = std::array::from_fn(|t| slice(t as f64));

    // Unpack 9 vec3 L2 SH coefficients and evaluate irradiance.

    let sh = unpack_sh(&s);
    get_sh_irradiance_at_nodes(normal, sh).max(vec3(0.0, 0.0, 0.0))
}

/// The nine coefficients out of the seven packed texels, three's `array( [
/// s0.xyz, vec3( s0.w, s1.xy ), … ] )`.
pub(crate) fn unpack_sh(s: &[NodeRef; 7]) -> [NodeRef; 9] {
    [
        s[0].swizzle("xyz"),
        vec3_join(vec![s[0].swizzle("w"), s[1].swizzle("xy")]),
        vec3_join(vec![s[1].swizzle("zw"), s[2].swizzle("x")]),
        s[2].swizzle("yzw"),
        s[3].swizzle("xyz"),
        vec3_join(vec![s[3].swizzle("w"), s[4].swizzle("xy")]),
        vec3_join(vec![s[4].swizzle("zw"), s[5].swizzle("x")]),
        s[5].swizzle("yzw"),
        s[6].swizzle("xyz"),
    ]
}
