//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/jsm/lighting/ClusteredLighting.js` and
//! `examples/jsm/tsl/lighting/ClusteredLightsNode.js`: Forward+ clustered
//! shading.
//!
//! The view frustum is cut into a grid of clusters — `tileSize`-pixel screen
//! tiles times `zSlices` exponentially spaced depth slices — and a compute
//! kernel lists, for every cluster, the point lights whose spheres reach it
//! (at most `maxLightsPerCluster`). A lit fragment then finds its own cluster
//! and loops over that list alone, so a scene can hold hundreds of point
//! lights without every fragment paying for all of them.
//!
//! [`ClusteredLighting`] is the [`Lighting`] a renderer is given
//! (`renderer.lighting = lighting`); its [`ClusteredLightsNode`] takes every
//! point light that casts no shadow out of the materials' built-in list. Each
//! render, before any material is built, it
//!
//! * sorts those lights by view depth and writes them into two float data
//!   textures (`updateLightsTexture()`, on the CPU, as three does);
//! * records, per depth slice, the range of sorted lights that can reach it;
//! * and dispatches the kernel that fills the cluster lists.
//!
//! # What the port does differently
//!
//! * The kernel's light loop ends with `Break()` where three's has `Return()`:
//!   the loop is the kernel's last statement, so the two stop the same
//!   invocation at the same point.
//! * [`get_cluster_light_count`](ClusteredLightsNode::get_cluster_light_count)
//!   starts its cluster index at 0 rather than at a copy of the shading-side
//!   index (which reads `positionView`, a value a full-screen quad does not
//!   have); three overwrites that copy whenever the slice it is given is 0 or
//!   more, which is every slice the page's slider offers.
//! * Three runs the node's `updateBefore()` only when a lit material draws
//!   with it; the port runs it once per render, before any material is built.

use std::cell::RefCell;
use std::rc::Rc;

use crate::cameras::RenderCamera;
use crate::core::ObjectRef;
use crate::lights::LightKind;
use crate::math::{Color, Matrix4, Vector3};
use crate::nodes::node::SettableValue;
use crate::nodes::tsl::*;
use crate::nodes::{ComputeFlow, NodeRef, Type};
use crate::objects::Scene;
use crate::renderer::lighting::{CustomLights, CustomLightsContext, CustomLightsNode, Lighting};
use crate::renderer::Renderer;
use crate::textures::DataTexture;

/// `new ClusteredLighting( maxLights, tileSize, zSlices, maxLightsPerCluster )`
/// — the lighting system: it makes one [`ClusteredLightsNode`] per scene.
#[derive(Debug)]
pub struct ClusteredLighting {
    /// `maxLights` — the most point lights the data texture holds (1024).
    pub max_lights: usize,
    /// `tileSize` — a cluster's width and height in pixels (32).
    pub tile_size: u32,
    /// `zSlices` — the number of exponential depth slices (24).
    pub z_slices: usize,
    /// `maxLightsPerCluster` — each cluster's list capacity (64).
    pub max_lights_per_cluster: usize,
    /// `Lighting._nodes`, three's `ChainMap` keyed on the scene: here, the
    /// scene root's id.
    nodes: RefCell<Vec<(u32, Rc<ClusteredLightsNode>)>>,
}

impl Default for ClusteredLighting {
    fn default() -> Self {
        Self::new()
    }
}

impl ClusteredLighting {
    /// `new ClusteredLighting()`: 1024 lights, 32-pixel tiles, 24 slices,
    /// 64 lights a cluster.
    pub fn new() -> Self {
        Self::with_options(1024, 32, 24, 64)
    }

    /// `new ClusteredLighting( maxLights, tileSize, zSlices,
    /// maxLightsPerCluster )`.
    pub fn with_options(
        max_lights: usize,
        tile_size: u32,
        z_slices: usize,
        max_lights_per_cluster: usize,
    ) -> Self {
        Self {
            max_lights,
            tile_size,
            z_slices,
            max_lights_per_cluster,
            nodes: RefCell::new(Vec::new()),
        }
    }

    /// `createNode()` — a fresh [`ClusteredLightsNode`] with this system's
    /// parameters.
    pub fn create_node(&self) -> Rc<ClusteredLightsNode> {
        Rc::new(ClusteredLightsNode::new(
            self.max_lights,
            self.tile_size,
            self.z_slices,
            self.max_lights_per_cluster,
        ))
    }

    /// `lighting.getNode( scene )` — the scene's node, made the first time
    /// it is asked for. The page asks before its first render, to size the
    /// grid and to read it in a debug overlay.
    pub fn get_node(&self, scene: &Scene) -> Rc<ClusteredLightsNode> {
        let id = scene.node.borrow().id;
        if let Some((_, node)) = self.nodes.borrow().iter().find(|(key, _)| *key == id) {
            return node.clone();
        }
        let node = self.create_node();
        self.nodes.borrow_mut().push((id, node.clone()));
        node
    }
}

impl Lighting for ClusteredLighting {
    fn update_before(
        &self,
        renderer: &mut Renderer,
        scene: &Scene,
        camera: &dyn RenderCamera,
        lights: &[ObjectRef],
    ) -> Option<CustomLights> {
        let node = self.get_node(scene);
        let taken = node.set_lights(lights);
        node.update_before(renderer, camera);
        Some(CustomLights {
            taken,
            node: CustomLightsContext(node),
        })
    }
}

/// One light as `updateLightsTexture()` reads it: the world position (from
/// `matrixWorld`), the colour and intensity, `distance` and `decay`.
#[derive(Clone, Copy, Debug)]
pub struct ClusteredLight {
    /// `setFromMatrixPosition( light.matrixWorld )`.
    pub position: Vector3,
    /// `light.color`.
    pub color: Color,
    /// `light.intensity`.
    pub intensity: f64,
    /// `light.distance` — the cutoff; 0 is none.
    pub distance: f64,
    /// `light.decay`.
    pub decay: f64,
}

/// `updateLightsTexture( camera )`'s arithmetic, over plain data.
///
/// The lights are sorted by their view-space depth (as a `Float32Array`
/// holds it, with three's stable sort), then written, sorted, into
/// `lights_data` — row 0 (`[0, line_size)`) the world position and the
/// distance, row 1 the colour times the intensity and the decay — and for
/// every depth slice `z` the range `[start, end)` of sorted lights whose
/// spheres reach it goes into `z_ranges[z * 4]` and `z_ranges[z * 4 + 1]`
/// (both 0 when none does). A light with no cutoff reaches as far as the far
/// plane. Entries past the lights' count are left as they were, as three
/// leaves them.
pub fn update_lights_data(
    lights: &[ClusteredLight],
    view: &Matrix4,
    near: f64,
    far: f64,
    line_size: usize,
    lights_data: &mut [f32],
    z_ranges: &mut [f32],
) {
    let count = lights.len();

    // Sort lights by view-space depth for Z-culling.
    let view_z: Vec<f32> = lights
        .iter()
        .map(|light| {
            let mut v = light.position;
            v.apply_matrix4(view);
            v.z as f32
        })
        .collect();
    let mut order: Vec<usize> = (0..count).collect();
    // `order.sort( ( a, b ) => viewZ[ a ] - viewZ[ b ] )` — stable in V8, as
    // `sort_by` is.
    order.sort_by(|&a, &b| {
        (f64::from(view_z[a]) - f64::from(view_z[b]))
            .partial_cmp(&0.0)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    // Write sorted lights to texture.
    for (i, &index) in order.iter().enumerate() {
        let light = &lights[index];
        let offset = i * 4;
        lights_data[offset] = light.position.x as f32;
        lights_data[offset + 1] = light.position.y as f32;
        lights_data[offset + 2] = light.position.z as f32;
        lights_data[offset + 3] = light.distance as f32;

        lights_data[line_size + offset] = (light.color.r * light.intensity) as f32;
        lights_data[line_size + offset + 1] = (light.color.g * light.intensity) as f32;
        lights_data[line_size + offset + 2] = (light.color.b * light.intensity) as f32;
        lights_data[line_size + offset + 3] = light.decay as f32;
    }

    // Compute per Z-slice light ranges.
    let nz = z_ranges.len() / 4;
    for z in 0..nz {
        // Exponential Z-slice bounds (view-space, negative values).
        let slice_near = -(near * (far / near).powf(z as f64 / nz as f64));
        let slice_far = -(near * (far / near).powf((z + 1) as f64 / nz as f64));

        let mut range_start = count;
        let mut range_end = 0;

        for (i, &index) in order.iter().enumerate() {
            let vz = f64::from(view_z[index]);
            let r = lights[index].distance;
            let radius = if r > 0.0 { r } else { far };

            // Light sphere Z: [vz - radius, vz + radius]; slice Z: [sliceFar,
            // sliceNear] (both negative, sliceFar < sliceNear).
            if vz + radius >= slice_far && vz - radius <= slice_near {
                if i < range_start {
                    range_start = i;
                }
                if i + 1 > range_end {
                    range_end = i + 1;
                }
            }
        }

        if range_start >= count {
            range_start = 0;
            range_end = 0;
        }

        z_ranges[z * 4] = range_start as f32;
        z_ranges[z * 4 + 1] = range_end as f32;
    }
}

/// A `uniform()` the node writes each render: the graph's node and the cell
/// behind it.
#[derive(Clone, Debug)]
struct Settable {
    node: NodeRef,
    cell: SettableValue,
}

impl Settable {
    fn new(ty: Type, values: Vec<f64>) -> Self {
        let (node, cell) = uniform_settable(ty, values);
        Self { node, cell }
    }
}

/// What `create( width, height )` builds for one grid size.
struct Grid {
    /// `_bufferSize`, the drawing buffer rounded up to whole tiles.
    buffer_size: (u32, u32),
    /// `NX`, `NY`.
    nx: u32,
    ny: u32,
    /// `_lightIndexes` — per cluster, `chunksPerCluster` `ivec4`s of light
    /// indices plus one, 0 ending the list.
    light_indexes: StorageArray,
    /// `_screenClusterIndex` — the shading fragment's cluster.
    screen_cluster_index: NodeRef,
    /// `_compute` — the kernel that fills `light_indexes`.
    compute: ComputeFlow,
}

impl std::fmt::Debug for Grid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Grid")
            .field("buffer_size", &self.buffer_size)
            .field("nx", &self.nx)
            .field("ny", &self.ny)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Default)]
struct State {
    /// `clusteredLights`.
    clustered: Vec<ObjectRef>,
    grid: Option<Grid>,
    /// Bumped by every `create()`: the share of the program key that makes
    /// the materials built over the last grid rebuild.
    generation: u64,
}

/// `ClusteredLightsNode` — the `LightsNode` a [`ClusteredLighting`] makes.
#[derive(Debug)]
pub struct ClusteredLightsNode {
    /// `maxLights`.
    pub max_lights: usize,
    /// `tileSize`.
    pub tile_size: u32,
    /// `zSlices`.
    pub z_slices: usize,
    /// `maxLightsPerCluster`.
    pub max_lights_per_cluster: usize,
    chunks_per_cluster: usize,
    /// `_lightsTexture` — `maxLights` x 2 RGBA floats.
    lights_texture: DataTexture,
    /// `_zSliceRangesTexture` — `zSlices` x 1 RGBA floats.
    z_slice_ranges_texture: DataTexture,
    /// `_lightsCount`.
    lights_count: Settable,
    camera_near: Settable,
    camera_far: Settable,
    camera_view_matrix: Settable,
    camera_projection_matrix: Settable,
    /// `_gridDimensions` — `( NX, NY )`.
    grid_dimensions: Settable,
    state: RefCell<State>,
}

/// The identity matrix's sixteen elements, a fresh `mat4` uniform's value.
fn identity() -> Vec<f64> {
    Matrix4::identity().elements.to_vec()
}

impl ClusteredLightsNode {
    /// `new ClusteredLightsNode( maxLights, tileSize, zSlices,
    /// maxLightsPerCluster )`.
    pub fn new(
        max_lights: usize,
        tile_size: u32,
        z_slices: usize,
        max_lights_per_cluster: usize,
    ) -> Self {
        Self {
            max_lights,
            tile_size,
            z_slices,
            max_lights_per_cluster,
            chunks_per_cluster: max_lights_per_cluster.div_ceil(4),
            lights_texture: DataTexture::new_f32(
                vec![0.0; max_lights * 4 * 2],
                max_lights as u32,
                2,
            ),
            z_slice_ranges_texture: DataTexture::new_f32(
                vec![0.0; z_slices * 4],
                z_slices as u32,
                1,
            ),
            lights_count: Settable::new(Type::I32, vec![0.0]),
            camera_near: Settable::new(Type::F32, vec![0.0]),
            camera_far: Settable::new(Type::F32, vec![0.0]),
            camera_view_matrix: Settable::new(Type::Mat4, identity()),
            camera_projection_matrix: Settable::new(Type::Mat4, identity()),
            grid_dimensions: Settable::new(Type::Vec2, vec![0.0, 0.0]),
            state: RefCell::new(State::default()),
        }
    }

    /// `setLights( lights )`: every point light that casts no shadow is
    /// clustered, the rest stay the materials' (`getBuiltinLights()`).
    /// Returns the clustered lights' indices into `lights`, ascending.
    pub fn set_lights(&self, lights: &[ObjectRef]) -> Vec<usize> {
        let mut taken = Vec::new();
        let mut clustered = Vec::new();
        for (index, node) in lights.iter().enumerate() {
            let object = node.borrow();
            let is_point = object
                .light()
                .is_some_and(|light| light.kind == LightKind::Point);
            if is_point && !object.cast_shadow {
                taken.push(index);
                clustered.push(node.clone());
            }
        }
        self.state.borrow_mut().clustered = clustered;
        taken
    }

    /// The number of lights the last [`set_lights`](Self::set_lights)
    /// clustered (`_lightsCount.value` after an update).
    pub fn clustered_count(&self) -> usize {
        self.state.borrow().clustered.len()
    }

    /// `_lightsTexture` — row 0 the sorted lights' world positions and
    /// distances, row 1 their colours times intensity and decays.
    pub fn lights_texture(&self) -> &DataTexture {
        &self.lights_texture
    }

    /// `_zSliceRangesTexture` — each depth slice's `[start, end)` range of
    /// sorted lights in `.x` / `.y`.
    pub fn z_slice_ranges_texture(&self) -> &DataTexture {
        &self.z_slice_ranges_texture
    }

    /// `updateLightsTexture( camera )` with the camera's view matrix, near
    /// and far given: see [`update_lights_data`].
    pub fn update_lights_texture(&self, view: &Matrix4, near: f64, far: f64) {
        let lights: Vec<ClusteredLight> = self
            .state
            .borrow()
            .clustered
            .iter()
            .map(|node| {
                let object = node.borrow();
                let light = object
                    .light()
                    .expect("three-rs: a clustered light is a light");
                let mut position = Vector3::default();
                position.set_from_matrix_position(&object.matrix_world);
                ClusteredLight {
                    position,
                    color: light.light.color,
                    intensity: light.light.intensity,
                    distance: light.distance,
                    decay: light.decay,
                }
            })
            .collect();
        self.lights_count.cell.set(vec![lights.len() as f64]);
        let line_size = self.max_lights * 4;
        let mut z_ranges = self.z_slice_ranges_texture.with_f32(<[f32]>::to_vec);
        self.lights_texture.with_f32_mut(|data| {
            update_lights_data(&lights, view, near, far, line_size, data, &mut z_ranges);
        });
        self.z_slice_ranges_texture
            .with_f32_mut(|data| data.copy_from_slice(&z_ranges));
    }

    /// `updateBefore( frame )`: the grid sized to the drawing buffer, the
    /// lights texture and slice ranges, the camera uniforms, and the kernel's
    /// dispatch.
    pub fn update_before(&self, renderer: &mut Renderer, camera: &dyn RenderCamera) {
        let (width, height) = renderer.drawing_buffer_size();
        self.update_program(f64::from(width), f64::from(height));

        let view = camera.matrix_world_inverse();
        self.update_lights_texture(&view, camera.near(), camera.far());

        self.camera_near.cell.set(vec![camera.near()]);
        self.camera_far.cell.set(vec![camera.far()]);
        self.camera_view_matrix.cell.set(view.elements.to_vec());
        self.camera_projection_matrix
            .cell
            .set(camera.projection_matrix().elements.to_vec());

        let state = self.state.borrow();
        let grid = state
            .grid
            .as_ref()
            .expect("three-rs: update_program() made the grid");
        renderer
            .compute(&grid.compute)
            .expect("three-rs: the clustered lights kernel dispatches");
    }

    /// `getBufferFitSize( value )` — rounded up to whole tiles.
    fn buffer_fit_size(&self, value: f64) -> u32 {
        let multiple = f64::from(self.tile_size);
        ((value / multiple).ceil() * multiple) as u32
    }

    /// `setSize( width, height )` — the grid for a drawing buffer of this
    /// size, made now (the page sizes it before its first render, to read it
    /// in its overlay).
    pub fn set_size(&self, width: f64, height: f64) -> &Self {
        self.update_program(width, height);
        self
    }

    /// `updateProgram( renderer )`'s body: `create()` when the fitted size
    /// moved.
    fn update_program(&self, width: f64, height: f64) {
        let size = (self.buffer_fit_size(width), self.buffer_fit_size(height));
        let current = self
            .state
            .borrow()
            .grid
            .as_ref()
            .map(|grid| grid.buffer_size);
        if current != Some(size) {
            self.create(size.0, size.1);
        }
    }

    /// `getLightData( index )` — the light's world position, its view-space
    /// position, cutoff distance, colour and decay, read from the lights
    /// texture.
    fn light_data(&self, index: NodeRef) -> LightData {
        let data_a = texture_load_texel(
            &self.lights_texture,
            ivec2(index.clone(), int(0)),
            Type::Vec4,
        );
        let data_b = texture_load_texel(&self.lights_texture, ivec2(index, int(1)), Type::Vec4);

        let position = data_a.clone().xyz();
        let view_position = self
            .camera_view_matrix
            .node
            .clone()
            .mul(vec4_join(vec![position, float(1.0)]))
            .xyz();
        LightData {
            view_position,
            distance: data_a.w(),
            color: data_b.clone().xyz(),
            decay: data_b.w(),
        }
    }

    /// `create( width, height )` — the cluster grid, its index storage, the
    /// kernel that fills it and the shading side's cluster index.
    fn create(&self, width: u32, height: u32) {
        let tile_size = self.tile_size;
        let z_slices = self.z_slices;
        let max_lights_per_cluster = self.max_lights_per_cluster;
        let chunks_per_cluster = self.chunks_per_cluster;

        let nx = width / tile_size;
        let ny = height / tile_size;
        let nz = z_slices as u32;
        let cluster_count = (nx * ny * nz) as usize;

        self.grid_dimensions
            .cell
            .set(vec![f64::from(nx), f64::from(ny)]);

        // Per-cluster light-index storage (ivec4 chunks). Kept when the new
        // grid fits in it, as three keeps its array.
        let light_indexes_length = cluster_count * chunks_per_cluster;
        let light_indexes = match self.state.borrow().grid.as_ref() {
            Some(grid) if grid.light_indexes.count() >= light_indexes_length => {
                grid.light_indexes.clone()
            }
            _ => attribute_array(light_indexes_length, Type::IVec4),
        };

        let near = self.camera_near.node.clone();
        let far = self.camera_far.node.clone();
        let projection = self.camera_projection_matrix.node.clone();

        // compute-side accessors (use instanceIndex)
        let cluster_chunk = |chunk: NodeRef| {
            light_indexes.element(
                instance_index()
                    .mul(uint(chunks_per_cluster as u32))
                    .add(chunk),
            )
        };
        let cluster_slot = |slot: NodeRef| {
            let stride = int(4);
            let chunk_offset = slot.clone().div(stride.clone());
            light_indexes
                .element(
                    instance_index()
                        .mul(uint(chunks_per_cluster as u32))
                        .add(chunk_offset),
                )
                .element_node(slot.modulo(stride))
        };

        // compute: one thread per cluster
        let compute = {
            // view-space scale factors derived from the projection matrix:
            //   view_x = ndc_x * (-view_z) / focal_x = ndc_x * (-view_z) * invFocalX
            //   view_y = ndc_y * (-view_z) / focal_y = ndc_y * (-view_z) * invFocalY
            // where focal_x = projMatrix[0][0] and focal_y = projMatrix[1][1].
            let inv_focal_x = float(1.0).div(projection.element(0).element(0));
            let inv_focal_y = float(1.0).div(projection.element(1).element(1));

            // 3D cluster coordinates from instanceIndex
            let cx = instance_index().modulo(uint(nx));
            let cy = instance_index().div(uint(nx)).modulo(uint(ny));
            let cz = instance_index().div(uint(nx * ny));

            // NDC X/Y bounds of the cluster.
            // Y is flipped: cy=0 is the top screen row (fragment y=0), which is NDC y=+1.
            let ndc_x_min = cx.to(Type::F32).mul(2.0 / f64::from(nx)).sub(1.0);
            let ndc_x_max = cx
                .add(uint(1))
                .to(Type::F32)
                .mul(2.0 / f64::from(nx))
                .sub(1.0);
            let ndc_y_max = float(1.0).sub(cy.to(Type::F32).mul(2.0 / f64::from(ny)));
            let ndc_y_min = float(1.0).sub(cy.add(uint(1)).to(Type::F32).mul(2.0 / f64::from(ny)));

            // View-space Z bounds (negative, exponential slicing)
            let far_over_near = far.div(near.clone());
            let z_near_cluster = near
                .clone()
                .mul(
                    far_over_near
                        .clone()
                        .pow(cz.to(Type::F32).mul(1.0 / f64::from(nz))),
                )
                .negate();
            let z_far_cluster = near
                .mul(far_over_near.pow(cz.add(uint(1)).to(Type::F32).mul(1.0 / f64::from(nz))))
                .negate();

            let scale_near_x = z_near_cluster.negate().mul(inv_focal_x.clone());
            let scale_far_x = z_far_cluster.negate().mul(inv_focal_x);
            let scale_near_y = z_near_cluster.negate().mul(inv_focal_y.clone());
            let scale_far_y = z_far_cluster.negate().mul(inv_focal_y);

            let x_min_near = ndc_x_min.clone().mul(scale_near_x.clone());
            let x_max_near = ndc_x_max.clone().mul(scale_near_x);
            let x_min_far = ndc_x_min.mul(scale_far_x.clone());
            let x_max_far = ndc_x_max.mul(scale_far_x);

            let y_min_near = ndc_y_min.clone().mul(scale_near_y.clone());
            let y_max_near = ndc_y_max.clone().mul(scale_near_y);
            let y_min_far = ndc_y_min.mul(scale_far_y.clone());
            let y_max_far = ndc_y_max.mul(scale_far_y);

            // AABB of the 8 view-space corners (tile boundaries can straddle the view axis)
            let aabb_min_x = x_min_near.min(x_min_far);
            let aabb_max_x = x_max_near.max(x_max_far);
            let aabb_min_y = y_min_near.min(y_min_far);
            let aabb_max_y = y_max_near.max(y_max_far);

            let aabb_min = vec3_join(vec![aabb_min_x, aabb_min_y, z_far_cluster]);
            let aabb_max = vec3_join(vec![aabb_max_x, aabb_max_y, z_near_cluster]);

            let mut statements = Vec::new();

            // clear stale data from previous frame
            statements.push(loop_n("i", int(chunks_per_cluster as i64), |i| {
                vec![cluster_chunk(i.clone()).assign(int(0).to(Type::IVec4))]
            }));

            // `int( 0 ).toVar()`: declared and zeroed here, once per
            // invocation, before the light loop (the port emits a var's
            // initialiser where it is first generated, which would otherwise
            // be inside the loop and reset the count every light).
            let index = to_var(None, int(0));
            statements.push(index.clone());

            // Z-culling: only test lights that can reach this cluster's Z-slice
            let z_range =
                texture_load_texel(&self.z_slice_ranges_texture, ivec2(cz, int(0)), Type::Vec4);
            let range_start = z_range.clone().x().to(Type::I32);
            let range_end = z_range.y().to(Type::I32);

            statements.push(loop_n("i", int(self.max_lights as i64), |i| {
                let light_idx = range_start.add(i.clone());

                let stop = if_then(
                    index
                        .greater_than_equal(int(max_lights_per_cluster as i64))
                        .or(light_idx.greater_than_equal(range_end)),
                    vec![break_loop()],
                );

                let data = self.light_data(light_idx.clone());

                // sphere-AABB intersection in view space
                let pos = data.view_position;
                let closest = aabb_min.max(pos.clone().min(aabb_max));
                let diff = pos.sub(closest);
                let dist_sq = dot(diff.clone(), diff);

                let add = if_then(
                    dist_sq.less_than_equal(data.distance.clone().mul(data.distance)),
                    vec![
                        cluster_slot(index.clone()).assign(light_idx.add(int(1))),
                        index.add_assign(int(1)),
                    ],
                );

                vec![stop, add]
            }));

            let mut flow = ComputeFlow::new(statements, cluster_count);
            flow.name = Some("Update Clustered Lights".to_string());
            flow
        };

        // shading-side: fragment → cluster index
        let screen_cluster_index = {
            let screen_tile = screen_coordinate().div(f64::from(tile_size)).floor();

            // view-space depth from positionView (negative in front); take magnitude
            let view_depth = position_view().z().negate();

            // exponential Z slice: tz = floor( log(depth/near) / log(far/near) * NZ )
            let near = self.camera_near.node.clone();
            let far = self.camera_far.node.clone();
            let inv_log_far_over_near = float(1.0).div(log(far.div(near.clone())));
            let slice_float = log(view_depth.div(near))
                .mul(inv_log_far_over_near)
                .mul(float(f64::from(nz)));
            let z_slice = slice_float.floor().clamp(0.0, f64::from(nz - 1));

            to_var(
                None,
                screen_tile
                    .clone()
                    .x()
                    .to(Type::I32)
                    .add(screen_tile.y().to(Type::I32).mul(int(i64::from(nx))))
                    .add(z_slice.to(Type::I32).mul(int(i64::from(nx * ny)))),
            )
        };

        let mut state = self.state.borrow_mut();
        state.generation += 1;
        state.grid = Some(Grid {
            buffer_size: (width, height),
            nx,
            ny,
            light_indexes,
            screen_cluster_index,
            compute,
        });
    }

    /// `getTile( element )` — the `element`th light index (plus one) of the
    /// shading fragment's cluster.
    fn tile(&self, grid: &Grid, element: NodeRef) -> NodeRef {
        let stride = int(4);
        let chunk_offset = element.clone().div(stride.clone());
        let idx = grid
            .screen_cluster_index
            .clone()
            .mul(int(self.chunks_per_cluster as i64))
            .add(chunk_offset);
        grid.light_indexes
            .element(idx)
            .element_node(element.modulo(stride))
    }

    /// `getClusterLightCount( zSliceNode )` — how many lights the cluster
    /// under the fragment's screen tile holds in depth slice `z_slice` (an
    /// `int` node), for a debug overlay. The grid must exist
    /// ([`set_size`](Self::set_size) first).
    pub fn get_cluster_light_count(&self, z_slice: NodeRef) -> NodeRef {
        let state = self.state.borrow();
        let grid = state
            .grid
            .as_ref()
            .expect("three-rs: getClusterLightCount() after setSize()");

        let count = to_var(None, int(0));
        let debug_cluster_index = to_var(None, int(0));

        let tile_size = int(i64::from(self.tile_size));
        let screen_tile = screen_coordinate().div(tile_size.to(Type::F32)).floor();
        let nx = self.grid_dimensions.node.clone().x().to(Type::I32);
        let ny = self.grid_dimensions.node.clone().y().to(Type::I32);

        let pick = if_then(
            z_slice.greater_than_equal(int(0)),
            vec![debug_cluster_index.assign(
                screen_tile
                    .clone()
                    .x()
                    .to(Type::I32)
                    .add(screen_tile.y().to(Type::I32).mul(nx.clone()))
                    .add(z_slice.mul(nx.mul(ny))),
            )],
        );

        let chunks = self.chunks_per_cluster as i64;
        let light_indexes = grid.light_indexes.clone();
        let count_loop = loop_n("i", int(self.max_lights_per_cluster as i64), |i| {
            let element = i.clone();
            let stride = int(4);
            let chunk_offset = element.clone().div(stride.clone());
            let idx = debug_cluster_index
                .clone()
                .mul(int(chunks))
                .add(chunk_offset);
            let light_index = light_indexes
                .element(idx)
                .element_node(element.modulo(stride));
            vec![
                if_then(light_index.equal(int(0)), vec![break_loop()]),
                count.add_assign(int(1)),
            ]
        });

        // Both vars declared and zeroed before the pick and the loop that
        // add to them.
        block(
            vec![count.clone(), debug_cluster_index.clone(), pick, count_loop],
            count,
        )
    }

    /// `_lightIndexes` of the current grid, for a readback.
    pub fn light_indexes(&self) -> Option<StorageArray> {
        self.state
            .borrow()
            .grid
            .as_ref()
            .map(|grid| grid.light_indexes.clone())
    }

    /// `_compute` of the current grid: the kernel that fills
    /// [`light_indexes`](Self::light_indexes), for a test that builds it.
    #[doc(hidden)]
    pub fn compute_flow(&self) -> Option<ComputeFlow> {
        self.state
            .borrow()
            .grid
            .as_ref()
            .map(|grid| grid.compute.clone())
    }

    /// `( NX, NY )` of the current grid.
    pub fn grid_size(&self) -> Option<(u32, u32)> {
        self.state
            .borrow()
            .grid
            .as_ref()
            .map(|grid| (grid.nx, grid.ny))
    }
}

/// `getLightData()`'s result, less the world position nothing here reads.
struct LightData {
    view_position: NodeRef,
    distance: NodeRef,
    color: NodeRef,
    decay: NodeRef,
}

impl CustomLightsNode for ClusteredLightsNode {
    fn cache_key(&self) -> u64 {
        // `customCacheKey()`: the kernel's key, which is the grid's.
        self.state.borrow().generation
    }

    /// `setupLights()`'s loop: for each of the fragment's cluster's lights,
    /// `directPointLight()` into the lighting model's `direct()` — behind the
    /// early-out that skips a fragment past the light's cutoff.
    fn setup_lights(
        &self,
        direct: &mut dyn FnMut(NodeRef, NodeRef, &mut Vec<NodeRef>),
        out: &mut Vec<NodeRef>,
    ) {
        let state = self.state.borrow();
        let Some(grid) = state.grid.as_ref() else {
            return;
        };

        // `_screenClusterIndex` is a var of the fragment: computed once, ahead
        // of the loop that reads it.
        out.push(grid.screen_cluster_index.clone());
        out.push(loop_n("i", int(self.max_lights_per_cluster as i64), |i| {
            let light_index = self.tile(grid, i.clone());

            let stop = if_then(light_index.equal(int(0)), vec![break_loop()]);

            let data = self.light_data(light_index.sub(int(1)));

            let light_vector = data.view_position.sub(position_view());

            // Early-out: skip full BRDF if fragment is beyond the light's cutoff
            let (light_direction, light_color) = crate::materials::phong::direct_point_light(
                data.color,
                light_vector.clone(),
                data.distance.clone(),
                data.decay,
            );
            let mut body = Vec::new();
            direct(light_direction, light_color, &mut body);
            let shade = if_then(
                data.distance
                    .clone()
                    .equal(float(0.0))
                    .or(dot(light_vector.clone(), light_vector)
                        .less_than_equal(data.distance.clone().mul(data.distance))),
                body,
            );

            vec![stop, shade]
        }));
    }
}
