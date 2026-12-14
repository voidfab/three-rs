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
//! Three's bake never leaves the GPU: the SH projection is a fullscreen quad
//! into a `9 x probes` float target, and the repack renders seven quads into
//! the slices of a `RenderTarget3D`. The port has no `RenderTarget3D`, so the
//! six faces of each probe's cube are read back (as
//! `LightProbeGenerator.fromCubeRenderTarget()` reads them) and projected on
//! the CPU with the bake shader's own quadrature: `sampleCount` directions on
//! an equal-area Fibonacci sphere, each a bilinear tap of level 0 of the cube
//! (three's `cube.sample( dir ).level( 0 )`, `CubeTextureNode`'s `x` negation
//! included), weighted by the L2 basis, times `4π / sampleCount`, in `f32`.
//! The coefficients are packed into a [`Data3DTexture`] of three's atlas
//! layout and format (`rgba16float`, `LinearFilter`, rounded to nearest as the
//! GPU writes a half-float target). What reaches a material is three's atlas;
//! the cost is a readback per probe.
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
use crate::math::{Box3, Vector3};
use crate::nodes::node::LiveValue;
use crate::nodes::tsl::{
    get_sh_irradiance_at_nodes, normal_world, position_world, texture_3d_sampled, uniform, vec3,
    vec3_join,
};
use crate::nodes::{NodeRef, Type, UniformGroup, UniformSource};
use crate::objects::Scene;
use crate::renderer::{CubeRenderTarget, Renderer};
use crate::textures::{Data3DTexture, MinFilter, TextureFilter, TextureType};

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
    /// `this.texture` — the atlas, `None` until the first bake.
    texture: Option<Data3DTexture>,
    /// The atlas' texels as half-float bits, four a texel: what the texture
    /// is uploaded from, and what a ranged bake updates in place.
    atlas: Vec<u16>,
    /// `this._bounceGrid` / `this._bouncePass`.
    bounce_grid: Option<LightProbeGrid>,
    bounce_pass: i64,
    /// `LightProbeGridUtils.js`' `_bakeLights` `WeakMap`: one bake light per
    /// `SunLight`, kept across bakes.
    sun_bake_lights: Vec<(WeakObjectRef, ObjectRef)>,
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
            .field("baked", &state.texture.is_some())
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
                texture: None,
                atlas: Vec::new(),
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
        self.state.borrow().texture.clone()
    }

    /// The nine coefficients of the probe at `( ix, iy, iz )` as the atlas
    /// holds them (half floats, widened back), `None` before the first bake:
    /// what the grid's node reads at that probe's texel centre.
    pub fn probe_coefficients(&self, ix: u32, iy: u32, iz: u32) -> Option<[Vector3; 9]> {
        let state = self.state.borrow();
        state.texture.as_ref()?;
        let [nx, ny, nz] = state.resolution;
        let padded = nz + 2 * ATLAS_PADDING;
        let texel = |t: u32| {
            let z = t * padded + ATLAS_PADDING + iz;
            let i = (((z * ny + iy) * nx + ix) * 4) as usize;
            std::array::from_fn::<f32, 4, _>(|c| crate::extras::from_half_float(state.atlas[i + c]))
        };
        let s: [[f32; 4]; 7] = std::array::from_fn(|t| texel(t as u32));
        let v = |x: f32, y: f32, z: f32| Vector3::new(x as f64, y as f64, z as f64);
        Some([
            v(s[0][0], s[0][1], s[0][2]),
            v(s[0][3], s[1][0], s[1][1]),
            v(s[1][2], s[1][3], s[2][0]),
            v(s[2][1], s[2][2], s[2][3]),
            v(s[3][0], s[3][1], s[3][2]),
            v(s[3][3], s[4][0], s[4][1]),
            v(s[4][2], s[4][3], s[5][0]),
            v(s[5][1], s[5][2], s[5][3]),
            v(s[6][0], s[6][1], s[6][2]),
        ])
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
    /// and projects it to L2 SH, then, with `bounces`, repeats the capture
    /// with the previous pass lighting the scene, one bounce per pass.
    /// Blocking, as every native readback is; see
    /// [`bake_async`](Self::bake_async) for a browser.
    ///
    /// # Errors
    ///
    /// [`Error::LightProbeGrid`] with three's message for a range or pass
    /// three refuses, and whatever the cube readback fails with.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn bake(
        &self,
        renderer: &mut Renderer,
        scene: &mut Scene,
        options: &BakeOptions,
    ) -> Result<(), Error> {
        pollster::block_on(self.bake_async(renderer, scene, options))
    }

    /// [`bake`](Self::bake) for a caller that cannot block: each probe's six
    /// faces are awaited (issue #261's readback).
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

        self.ensure_texture();
        self.update_bounding_box();

        // `ensureBakeTargets()`: a half-float cube without mipmaps.
        let target = CubeRenderTarget::new(options.cubemap_size, TextureType::HalfFloat)?;
        let mut cube_camera = CubeCamera::new(options.near, options.far, target);

        let visible = self.node.borrow().visible;
        self.node.borrow_mut().visible = false;
        // The scene is static during the bake: update it once.
        scene.update_matrix_world();

        let replaced_sun_lights = self.replace_sun_lights(scene);

        let mut result = Ok(());
        for pass in first_pass..=first_pass + bounces {
            self.update_bounce_grid(scene, pass, start);
            result = self
                .capture_probes(renderer, scene, &mut cube_camera, start, end, options)
                .await;
            if result.is_err() {
                break;
            }
            self.upload_atlas();
        }

        if let Some(replacements) = replaced_sun_lights {
            restore_sun_lights(scene, &replacements);
        }
        self.node.borrow_mut().visible = visible;
        if let Some(bounce) = &self.state.borrow().bounce_grid {
            scene.remove(&bounce.node);
        }
        result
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
    fn update_bounce_grid(&self, scene: &mut Scene, pass: u32, start: usize) {
        if pass == 0 {
            if start == 0 {
                self.state.borrow_mut().bounce_pass = -1;
            }
            return;
        }

        if start == 0 {
            let (atlas, bounce) = {
                let state = self.state.borrow();
                (state.atlas.clone(), state.bounce_grid.clone())
            };
            let bounce = bounce.unwrap_or_else(|| {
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
            });
            bounce.ensure_texture();
            bounce.state.borrow_mut().atlas = atlas;
            bounce.upload_atlas();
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

    /// `_captureProbes()` + `_repackProbes()`: a cube at each probe in
    /// `start..end` (X, then Z, then Y), projected and packed into the atlas,
    /// the boundary padding slices included.
    async fn capture_probes(
        &self,
        renderer: &mut Renderer,
        scene: &mut Scene,
        cube_camera: &mut CubeCamera,
        start: usize,
        end: usize,
        options: &BakeOptions,
    ) -> Result<(), Error> {
        let [nx, _, nz] = self.resolution();
        let (nx, nz) = (nx as usize, nz as usize);
        let probes_per_layer = nx * nz;
        let size = options.cubemap_size as usize;

        for probe_index in start..end {
            let ix = probe_index % nx;
            let iy = probe_index / probes_per_layer;
            let iz = (probe_index / nx) % nz;

            let position = self.probe_position(ix as u32, iy as u32, iz as u32);
            cube_camera.node.borrow_mut().position = position;
            cube_camera.node.update_matrix_world(false);
            cube_camera.update(renderer, scene);

            let mut faces: [Vec<f32>; 6] = Default::default();
            for (layer, face) in faces.iter_mut().enumerate() {
                let (_, _, pixels) = renderer
                    .read_cube_pixels_rgba16f_async(
                        &cube_camera.render_target.texture,
                        layer as u32,
                        0,
                    )
                    .await?;
                *face = pixels;
            }

            let coefficients = project_sh(&faces, size, options.sample_count);
            self.pack(ix as u32, iy as u32, iz as u32, &coefficients);
        }
        Ok(())
    }

    /// `repackNode()`'s seven texels for one probe, written at its slice of
    /// every sub-volume and, at either end of the grid, into the padding slice
    /// too.
    fn pack(&self, ix: u32, iy: u32, iz: u32, c: &[[f32; 3]; 9]) {
        let packed: [[f32; 4]; 7] = [
            [c[0][0], c[0][1], c[0][2], c[1][0]],
            [c[1][1], c[1][2], c[2][0], c[2][1]],
            [c[2][2], c[3][0], c[3][1], c[3][2]],
            [c[4][0], c[4][1], c[4][2], c[5][0]],
            [c[5][1], c[5][2], c[6][0], c[6][1]],
            [c[6][2], c[7][0], c[7][1], c[7][2]],
            [c[8][0], c[8][1], c[8][2], 0.0],
        ];
        let mut state = self.state.borrow_mut();
        let [nx, ny, nz] = state.resolution;
        let padded = nz + 2 * ATLAS_PADDING;
        for (t, texel) in packed.iter().enumerate() {
            let base = t as u32 * padded;
            let mut slices = vec![base + ATLAS_PADDING + iz];
            if iz == 0 {
                slices.push(base);
            }
            if iz == nz - 1 {
                slices.push(base + ATLAS_PADDING + nz);
            }
            for z in slices {
                let i = (((z * ny + iy) * nx + ix) * 4) as usize;
                for (k, &value) in texel.iter().enumerate() {
                    state.atlas[i + k] = half_rne(value);
                }
            }
        }
    }

    /// `_ensureTextures()` — the atlas, `nx x ny x 7 ( nz + 2 )`, half float,
    /// `LinearFilter` both ways and no mipmaps, made once.
    fn ensure_texture(&self) {
        let mut state = self.state.borrow_mut();
        if state.texture.is_some() {
            return;
        }
        let [nx, ny, nz] = state.resolution;
        let depth = 7 * (nz + 2 * ATLAS_PADDING);
        let texels = (nx * ny * depth) as usize;
        state.atlas = vec![0; texels * 4];
        let texture = Data3DTexture::new(
            vec![0; texels * 8],
            nx,
            ny,
            depth,
            wgpu::TextureFormat::Rgba16Float,
        );
        texture.set_min_filter(MinFilter::Linear);
        texture.set_mag_filter(TextureFilter::Linear);
        state.texture = Some(texture);
        drop(state);
        self.rebuild_node();
    }

    /// The atlas' CPU texels to the texture (`needsUpdate`).
    fn upload_atlas(&self) {
        let state = self.state.borrow();
        if let Some(texture) = &state.texture {
            texture.set_data(bytemuck::cast_slice(&state.atlas).to_vec());
        }
    }

    /// `LightProbeGridNode.setup()` again: the light's node from the current
    /// atlas and falloff, `None` before there is an atlas.
    fn rebuild_node(&self) {
        let node = self.state.borrow().texture.clone().map(|atlas| {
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
            state.texture = None;
            state.atlas = Vec::new();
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

/// `projectSHNode( cube, sampleCount )`, on the CPU over a cube's six faces
/// (`rgba` `f32`, `size x size`, top-down, px nx py ny pz nz): for each of
/// `sample_count` equal-area Fibonacci directions, a bilinear tap of the cube
/// by world direction times each L2 basis function, summed and scaled by
/// `4π / sample_count`. Kept in `f32`, the shader's precision.
#[doc(hidden)]
pub fn project_sh(faces: &[Vec<f32>; 6], size: usize, sample_count: u32) -> [[f32; 3]; 9] {
    let n = sample_count as f32;
    let golden = GOLDEN_ANGLE as f32;
    let mut accum = [[0.0f32; 3]; 9];
    for i in 0..sample_count {
        let fi = i as f32;

        // Equal-area Fibonacci sphere direction.
        let z = 1.0 - (fi * 2.0 + 1.0) / n;
        let r = (1.0 - z * z).max(0.0).sqrt();
        let phi = fi * golden;
        let (x, y, zc) = (r * phi.cos(), z, r * phi.sin());

        let radiance = sample_cube(faces, size, [x, y, zc]);

        // The L2 SH basis functions.
        let basis = [
            0.282_095,
            y * 0.488_603,
            zc * 0.488_603,
            x * 0.488_603,
            x * y * 1.092_548,
            y * zc * 1.092_548,
            (zc * zc * 3.0 - 1.0) * 0.315_392,
            x * zc * 1.092_548,
            (x * x - y * y) * 0.546_274,
        ];
        for (sum, b) in accum.iter_mut().zip(basis) {
            for c in 0..3 {
                sum[c] += radiance[c] * b;
            }
        }
    }

    // Equal-area quadrature: each direction covers 4*PI / sampleCount.
    let norm = (4.0 * PI / f64::from(sample_count)) as f32;
    accum.map(|c| c.map(|v| v * norm))
}

/// `cubeTexture( cube ).sample( dir ).level( 0 )` on the CPU: the `x`
/// negation `CubeTextureNode.setupUV()` applies under WebGPU, the cube face
/// and face coordinates the WebGPU (Vulkan) cube table picks for the result,
/// and a bilinear tap of that face with its edges clamped.
fn sample_cube(faces: &[Vec<f32>; 6], size: usize, dir: [f32; 3]) -> [f32; 3] {
    let (hx, hy, hz) = (-dir[0], dir[1], dir[2]);
    let (ax, ay, az) = (hx.abs(), hy.abs(), hz.abs());
    let (face, sc, tc, ma) = if ax >= ay && ax >= az {
        if hx >= 0.0 {
            (0, -hz, -hy, ax)
        } else {
            (1, hz, -hy, ax)
        }
    } else if ay >= az {
        if hy >= 0.0 {
            (2, hx, hz, ay)
        } else {
            (3, hx, -hz, ay)
        }
    } else if hz >= 0.0 {
        (4, hx, -hy, az)
    } else {
        (5, -hx, -hy, az)
    };
    let s = 0.5 * (sc / ma + 1.0);
    let t = 0.5 * (tc / ma + 1.0);

    let pixels = &faces[face];
    let last = size as isize - 1;
    let fx = s * size as f32 - 0.5;
    let fy = t * size as f32 - 0.5;
    let x0 = fx.floor();
    let y0 = fy.floor();
    let (wx, wy) = (fx - x0, fy - y0);
    let texel = |x: isize, y: isize| {
        let (x, y) = (x.clamp(0, last) as usize, y.clamp(0, last) as usize);
        let i = (y * size + x) * 4;
        [pixels[i], pixels[i + 1], pixels[i + 2]]
    };
    let (x0, y0) = (x0 as isize, y0 as isize);
    let (a, b) = (texel(x0, y0), texel(x0 + 1, y0));
    let (c, d) = (texel(x0, y0 + 1), texel(x0 + 1, y0 + 1));
    std::array::from_fn(|k| {
        let top = a[k] + (b[k] - a[k]) * wx;
        let bottom = c[k] + (d[k] - c[k]) * wx;
        top + (bottom - top) * wy
    })
}

/// `f32` to half-float bits, rounded to nearest even — how the GPU writes a
/// half-float render target (three's repack). `DataUtils.toHalfFloat()`
/// truncates instead, which is not what three's atlas holds.
fn half_rne(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = ((bits >> 23) & 0xff) as i32;
    let mant = bits & 0x007f_ffff;
    if exp == 0xff {
        // Inf / NaN.
        return sign | 0x7c00 | if mant != 0 { 0x200 } else { 0 };
    }
    let e = exp - 127 + 15;
    if e >= 0x1f {
        return sign | 0x7c00;
    }
    if e <= 0 {
        // Subnormal half, or zero.
        if e < -10 {
            return sign;
        }
        let m = mant | 0x0080_0000;
        let shift = (14 - e) as u32;
        let half = m >> shift;
        let rem = m & ((1 << shift) - 1);
        let midpoint = 1 << (shift - 1);
        let round = rem > midpoint || (rem == midpoint && (half & 1) == 1);
        return sign | (half + u32::from(round)) as u16;
    }
    let half = ((e as u32) << 10) | (mant >> 13);
    let rem = mant & 0x1fff;
    let round = rem > 0x1000 || (rem == 0x1000 && (half & 1) == 1);
    // A carry out of the mantissa rounds up into the exponent, as it should.
    sign | (half + u32::from(round)) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_rne_rounds_to_nearest_even() {
        for v in [0.0f32, 1.0, -2.5, 0.333_333, 65504.0, 1e-6, 6.1e-5] {
            let h = half_rne(v);
            let back = crate::extras::from_half_float(h);
            let ulp = (back.abs() * 2f32.powi(-10)).max(2f32.powi(-24));
            assert!(
                (back - v).abs() <= ulp / 2.0 + f32::EPSILON,
                "{v} -> {back}"
            );
        }
        // 1 + 2^-11 is the midpoint between 1 and 1 + 2^-10: ties to even (1).
        assert_eq!(half_rne(1.0 + 2f32.powi(-11)), 0x3c00);
        // 1 + 3 * 2^-11 ties up to the even 1 + 2^-9.
        assert_eq!(half_rne(1.0 + 3.0 * 2f32.powi(-11)), 0x3c02);
        assert_eq!(half_rne(1e6), 0x7c00);
    }

    /// A constant cube projects to the constant times the band-0 basis'
    /// integral, `c * sqrt( 4π )`, and nothing in the higher bands.
    #[test]
    fn a_constant_cube_projects_to_band_zero() {
        let size = 4;
        let face = vec![0.5f32; size * size * 4];
        let faces: [Vec<f32>; 6] = std::array::from_fn(|_| face.clone());
        let sh = project_sh(&faces, size, 512);
        let expected = 0.5 * 0.282_095 * 4.0 * std::f32::consts::PI;
        for c in 0..3 {
            assert!((sh[0][c] - expected).abs() < 1e-4, "{:?}", sh[0]);
        }
        for coef in &sh[1..] {
            for &v in coef {
                assert!(v.abs() < 0.01, "{sh:?}");
            }
        }
    }

    /// Light from world +x only — the face three's `px` camera looks at is
    /// `-x` (the WebGPU cube convention), so the bright face is `nx`, layer
    /// 1 — gives a positive `x` (`L1,1`, index 3) coefficient and nothing
    /// along `y` or `z`.
    #[test]
    fn the_x_basis_follows_the_world_x_of_the_light() {
        let size = 8;
        let mut faces: [Vec<f32>; 6] = std::array::from_fn(|_| vec![0.0f32; size * size * 4]);
        faces[1] = vec![1.0f32; size * size * 4];
        let sh = project_sh(&faces, size, 2048);
        assert!(sh[3][0] > 0.5, "{sh:?}");
        assert!(sh[1][0].abs() < 0.02 && sh[2][0].abs() < 0.02, "{sh:?}");
    }
}
