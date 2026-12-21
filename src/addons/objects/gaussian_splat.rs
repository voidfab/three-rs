//! Port of `three.js/examples/jsm/objects/GaussianSplat.js`: a minimal
//! renderer for 3D Gaussian splat geometry, as `webgpu_gaussian_splat` draws
//! it — one instanced quad per splat, depth-sorted back to front on the GPU
//! by a [`CountingSort`], projected to a screen-space ellipse from its 3D
//! covariance, and alpha-blended with a Gaussian falloff.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! The splats live in read-only storage buffers the vertex stage reads by
//! the sorted index: centres and the two halves of each covariance as
//! `vec4`s, the colour as one packed `u32` (`unpackUnorm4x8`), and each
//! spherical-harmonics band as packed words. Higher-order harmonics are
//! evaluated once per camera move by a compute pass into a per-splat
//! contribution the vertex stage adds (three's WebGPU path; its WebGL
//! fallback evaluates them in the vertex stage, and the port has no WebGL
//! backend).
//!
//! Three hooks the harmonics update, and with `autoSort` the sort, into the
//! mesh's `onBeforeRender`. The port's objects have no such hook, so a page
//! calls [`update_spherical_harmonics`](GaussianSplat::update_spherical_harmonics)
//! and [`update_sort`](GaussianSplat::update_sort) (or
//! [`before_render`](GaussianSplat::before_render), both in three's order)
//! before `renderer.render()`. Not ported: `raycast()` (the page's
//! click-to-mark, input only).

use std::rc::Rc;

use crate::addons::counting_sort::CountingSort;
use crate::addons::gaussian_splat_utils::{
    spherical_harmonics_degree, SplatGeometryError, SH_BAND_COMPONENTS, SH_BAND_WORDS,
};
use crate::cameras::RenderCamera;
use crate::core::{
    ArrayKind, BufferAttribute, BufferGeometry, ObjectRef, StorageBufferAttribute, TypedArray,
};
use crate::materials::MeshBasicNodeMaterial;
use crate::math::{Matrix4, Vector3};
use crate::nodes::node::SettableValue;
use crate::nodes::tsl::{
    block, camera_projection_matrix, discard, dot, exp, float, highp_model_view_matrix, if_then,
    instance_index, max, position_geometry, screen_size, storage, to_const, to_var, uint,
    uniform_settable, unpack_unorm_4x8, varying_property, vec2, vec2_join, vec3, vec3_join,
    vec4_join, StorageArray,
};
use crate::nodes::{ComputeFlow, NodeRef, Type};
use crate::objects::Mesh;
use crate::renderer::Renderer;
use crate::Error;

const BIN_COUNT: usize = 4096;
const WORKGROUP_SIZE: u32 = 256;
const SORT_DIRECTION_THRESHOLD: f64 = 0.9995;
const KERNEL_2D_SIZE: f64 = 0.3;
const SPLAT_KERNEL_CUTOFF: f64 = 2.0;
const MAX_SCREEN_SPACE_SPLAT_SIZE: f64 = 1024.0;
const CLIP_XY: f64 = 1.4;

/// The splats' storage buffers (`createStorageBuffers()`).
struct Buffers {
    count: usize,
    degree: usize,
    center_read: StorageArray,
    covariance_a_read: StorageArray,
    covariance_b_read: StorageArray,
    color_read: StorageArray,
    /// `sphericalHarmonics<d>Read` for d = 1 to `degree`.
    bands: Vec<StorageArray>,
    /// `sphericalHarmonicsContributionRead` / `…Write`: allocated up front
    /// here (three allocates it on the first WebGPU pre-pass).
    contribution_read: Option<StorageArray>,
    contribution_write: Option<StorageArray>,
}

/// `new GaussianSplat( splatGeometry, { autoSort } )`.
pub struct GaussianSplat {
    /// The `Mesh` itself: an `InstancedBufferGeometry` quad (`±2` in each
    /// axis, two triangles) instanced once per splat, with the splat material.
    pub mesh: ObjectRef,
    /// `splatGeometry`, the loader's geometry.
    pub splat_geometry: Rc<BufferGeometry>,
    /// `autoSort`. The port has no `onBeforeRender`, so this only says
    /// whether [`before_render`](Self::before_render) sorts.
    pub auto_sort: bool,
    /// `boundingBox`: every splat expanded by its drawn extent.
    pub bounding_box: Option<(Vector3, Vector3)>,
    /// `boundingSphere`, likewise: `(centre, radius)`.
    pub bounding_sphere: Option<(Vector3, f64)>,
    buffers: Buffers,
    sort: CountingSort,
    sort_matrix: SettableValue,
    sort_depth_range: SettableValue,
    sort_initialized: bool,
    last_sort_direction: Vector3,
    local_camera_position: SettableValue,
    spherical_harmonics_compute: Option<ComputeFlow>,
    spherical_harmonics_initialized: bool,
    last_spherical_harmonics_camera: Matrix4,
    last_spherical_harmonics_world: Matrix4,
}

impl GaussianSplat {
    /// `new GaussianSplat( splatGeometry, { autoSort } )`.
    pub fn new(
        splat_geometry: Rc<BufferGeometry>,
        auto_sort: bool,
    ) -> Result<Self, SplatGeometryError> {
        let degree = spherical_harmonics_degree(&splat_geometry)?;
        let position = splat_geometry
            .get_attribute("position")
            .expect("three-rs: a splat geometry has a position attribute");
        let count = position.count();

        let buffers = create_storage_buffers(&splat_geometry, count, degree);
        let (local_camera_node, local_camera_position) = uniform_settable(Type::Vec3, vec![0.0; 3]);
        let spherical_harmonics_compute =
            spherical_harmonics_compute_node(&buffers, &local_camera_node);

        let mut sort = CountingSort::new(count, BIN_COUNT, WORKGROUP_SIZE);
        let (sort_matrix_node, sort_matrix) =
            uniform_settable(Type::Mat4, Matrix4::identity().elements.to_vec());
        let (sort_depth_range_node, sort_depth_range) =
            uniform_settable(Type::Vec2, vec![0.0, 1.0]);

        let center_read = buffers.center_read.clone();
        sort.set_bin_node(|| {
            let center = to_var(Some("center"), center_read.element(instance_index()).xyz());
            let view_center = to_var(
                Some("viewCenter"),
                sort_matrix_node
                    .mul(vec4_join(vec![center.clone(), float(1.0)]))
                    .xyz(),
            );
            let depth = to_var(Some("depth"), view_center.clone().z().negate());
            let range = to_var(
                Some("range"),
                max(
                    sort_depth_range_node
                        .clone()
                        .y()
                        .sub(sort_depth_range_node.clone().x()),
                    0.0001,
                ),
            );
            let normalized = to_var(
                Some("normalized"),
                depth
                    .clone()
                    .sub(sort_depth_range_node.x())
                    .div(range.clone())
                    .clamp(0.0, 1.0),
            );
            let depth_bin = to_var(
                Some("depthBin"),
                normalized.clone().mul((BIN_COUNT - 1) as f64).to(Type::U32),
            );
            block(
                vec![
                    center,
                    view_center,
                    depth,
                    range,
                    normalized,
                    depth_bin.clone(),
                ],
                uint((BIN_COUNT - 1) as u32).sub(depth_bin),
            )
        });

        let (vertex_node, fragment_node) = create_material_nodes(&buffers, &sort);
        let mut material = MeshBasicNodeMaterial::new();
        material.vertex_node = Some(vertex_node);
        material.color_node = Some(fragment_node);
        material.transparent = true;
        material.depth_write = false;
        material.depth_test = true;
        material.force_single_pass = true;
        material.fog = false;

        let mesh = Mesh::new(Rc::new(create_geometry(count)), material);
        {
            let mut object = mesh.borrow_mut();
            object.object_type = "GaussianSplat";
            // Three culls a `GaussianSplat` by its own `boundingSphere` (the
            // splats', which `Frustum.intersectsObject` prefers to the
            // geometry's); the port culls by the geometry's, here the `±2`
            // quad, which would drop splats far from the origin. Not culled.
            object.frustum_culled = false;
        }

        let mut splat = Self {
            mesh,
            splat_geometry,
            auto_sort,
            bounding_box: None,
            bounding_sphere: None,
            buffers,
            sort,
            sort_matrix,
            sort_depth_range,
            sort_initialized: false,
            last_sort_direction: Vector3::ZERO,
            local_camera_position,
            spherical_harmonics_compute,
            spherical_harmonics_initialized: false,
            last_spherical_harmonics_camera: Matrix4::identity(),
            last_spherical_harmonics_world: Matrix4::identity(),
        };
        splat.compute_bounding_sphere();
        Ok(splat)
    }

    /// The splat count.
    pub fn count(&self) -> usize {
        self.buffers.count
    }

    /// The spherical-harmonics degree the splats carry.
    pub fn spherical_harmonics_degree(&self) -> usize {
        self.buffers.degree
    }

    /// The sort's order buffer, for reading back in a test.
    pub fn order(&self) -> &StorageArray {
        &self.sort.order_write
    }

    /// `onBeforeRender( renderer, scene, camera )`: the harmonics, then the
    /// sort when [`auto_sort`](Self::auto_sort) is set.
    pub fn before_render(
        &mut self,
        renderer: &mut Renderer,
        camera: &impl RenderCamera,
    ) -> Result<(), Error> {
        self.update_spherical_harmonics(renderer, camera)?;
        if self.auto_sort {
            self.update_sort(renderer, camera)?;
        }
        Ok(())
    }

    /// `updateSphericalHarmonics( renderer, camera )`: the camera's position
    /// in the splats' space, and the compute pass, when the camera or the
    /// mesh has moved since the last one. Whether a pass was dispatched.
    pub fn update_spherical_harmonics(
        &mut self,
        renderer: &mut Renderer,
        camera: &impl RenderCamera,
    ) -> Result<bool, Error> {
        let Some(flow) = &self.spherical_harmonics_compute else {
            return Ok(false);
        };
        let camera_world = camera.matrix_world();
        let world = self.mesh.borrow().matrix_world;
        if self.spherical_harmonics_initialized
            && camera_world == self.last_spherical_harmonics_camera
            && world == self.last_spherical_harmonics_world
        {
            return Ok(false);
        }
        let mut world_inverse = world;
        world_inverse.invert();
        let mut local = Vector3::ZERO;
        local.set_from_matrix_position(&camera_world);
        local.apply_matrix4(&world_inverse);
        self.local_camera_position
            .set(vec![local.x, local.y, local.z]);
        self.last_spherical_harmonics_camera = camera_world;
        self.last_spherical_harmonics_world = world;
        self.spherical_harmonics_initialized = true;
        renderer.compute(flow)?;
        Ok(true)
    }

    /// `computeBoundingBox()`: each splat expanded by `SPLAT_KERNEL_CUTOFF`
    /// standard deviations of its widest variance.
    pub fn compute_bounding_box(&mut self) {
        let mut min = Vector3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
        let mut max = Vector3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        self.for_each_extent(|center, radius| {
            min.x = min.x.min(center.x - radius);
            min.y = min.y.min(center.y - radius);
            min.z = min.z.min(center.z - radius);
            max.x = max.x.max(center.x + radius);
            max.y = max.y.max(center.y + radius);
            max.z = max.z.max(center.z + radius);
        });
        self.bounding_box = Some((min, max));
    }

    /// `computeBoundingSphere()`: the box's centre, and the largest distance
    /// from it to a splat's centre plus that splat's extent.
    pub fn compute_bounding_sphere(&mut self) {
        self.compute_bounding_box();
        let (min, max) = self.bounding_box.expect("computed above");
        let center = Vector3::new(
            (min.x + max.x) * 0.5,
            (min.y + max.y) * 0.5,
            (min.z + max.z) * 0.5,
        );
        let mut max_radius = 0.0f64;
        self.for_each_extent(|point, radius| {
            max_radius = max_radius.max(center.distance_to(&point) + radius);
        });
        self.bounding_sphere = Some((center, max_radius));
    }

    /// Each splat's centre and drawn radius, `SPLAT_KERNEL_CUTOFF * sqrt(
    /// max( c00, c11, c22 ) )`, in `f64` over the `f32` attributes as three's
    /// `getX()` / `getComponent()` read them.
    fn for_each_extent(&self, mut f: impl FnMut(Vector3, f64)) {
        let position = self
            .splat_geometry
            .get_attribute("position")
            .expect("position");
        let covariance = self
            .splat_geometry
            .get_attribute("covariance")
            .expect("covariance");
        let p = position.array();
        let c = covariance.array();
        for i in 0..position.count() {
            let center = Vector3::new(
                f64::from(p[i * 3]),
                f64::from(p[i * 3 + 1]),
                f64::from(p[i * 3 + 2]),
            );
            let widest = f64::from(c[i * 6])
                .max(f64::from(c[i * 6 + 3]))
                .max(f64::from(c[i * 6 + 5]));
            f(center, SPLAT_KERNEL_CUTOFF * widest.sqrt());
        }
    }

    /// `updateSort( renderer, camera )`: a new sort the first time, or when
    /// the view direction in the splats' space has turned by more than
    /// `acos( 0.9995 )`. Whether a sort was dispatched.
    pub fn update_sort(
        &mut self,
        renderer: &mut Renderer,
        camera: &impl RenderCamera,
    ) -> Result<bool, Error> {
        self.mesh.update_world_matrix(true, false);
        let (direction, needs_sort) = self.needs_sort(camera);
        if !self.sort_initialized || needs_sort {
            self.update_sort_uniforms(camera);
            self.sort.compute(renderer)?;
            self.sort_initialized = true;
            self.last_sort_direction = direction;
            return Ok(true);
        }
        Ok(false)
    }

    /// `_needsSort( camera )`: the model-view matrix's third row (the view
    /// direction in the splats' space), and whether it moved past the
    /// threshold.
    fn needs_sort(&self, camera: &impl RenderCamera) -> (Vector3, bool) {
        let mut model_view = Matrix4::identity();
        model_view.multiply_matrices(
            &camera.matrix_world_inverse(),
            &self.mesh.borrow().matrix_world,
        );
        let e = &model_view.elements;
        let mut direction = Vector3::new(e[2], e[6], e[10]);
        direction.normalize();
        let moved = direction.dot(&self.last_sort_direction) < SORT_DIRECTION_THRESHOLD;
        (direction, moved)
    }

    /// `_updateSortUniforms( camera )`: the model-view matrix, and the depth
    /// range the bounding sphere spans in view space, from the near plane.
    fn update_sort_uniforms(&mut self, camera: &impl RenderCamera) {
        let world = self.mesh.borrow().matrix_world;
        let mut sort_matrix = Matrix4::identity();
        sort_matrix.multiply_matrices(&camera.matrix_world_inverse(), &world);
        self.sort_matrix.set(sort_matrix.elements.to_vec());

        if self.bounding_sphere.is_none() {
            self.compute_bounding_sphere();
        }
        let (center, radius) = self.bounding_sphere.expect("computed above");
        let mut world_center = center;
        world_center.apply_matrix4(&world);
        let mut view_center = world_center;
        view_center.apply_matrix4(&camera.matrix_world_inverse());
        let mut world_scale = Vector3::ZERO;
        world_scale.set_from_matrix_scale(&world);
        let radius = radius * world_scale.x.max(world_scale.y).max(world_scale.z);
        let depth = -view_center.z;
        let near_depth = camera.near().max(depth - radius);
        let far_depth = (near_depth + 0.0001).max(depth + radius);
        self.sort_depth_range.set(vec![near_depth, far_depth]);
    }
}

impl std::ops::Deref for GaussianSplat {
    type Target = ObjectRef;

    fn deref(&self) -> &ObjectRef {
        &self.mesh
    }
}

/// `createGeometry( count )`: the `±2` quad, instanced `count` times.
fn create_geometry(count: usize) -> BufferGeometry {
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute(
        "position",
        BufferAttribute::new(
            vec![
                -2.0, -2.0, 0.0, 2.0, -2.0, 0.0, 2.0, 2.0, 0.0, -2.0, 2.0, 0.0,
            ],
            3,
        ),
    );
    geometry.set_index(&[0, 1, 2, 0, 2, 3]);
    geometry.set_instance_count(Some(count));
    geometry
}

fn read_only_storage(data: TypedArray, item_size: usize, ty: Type, count: usize) -> StorageArray {
    let kind = data.kind();
    let attribute = StorageBufferAttribute::new(data, item_size, kind);
    storage(&attribute, ty, count).to_read_only()
}

/// `createStorageBuffers( count, centers, covariances, colors,
/// sphericalHarmonics )`: centres and covariance halves padded to `vec4`,
/// the colour bytes packed little-endian into one `u32`.
fn create_storage_buffers(geometry: &BufferGeometry, count: usize, degree: usize) -> Buffers {
    let position = geometry.get_attribute("position").expect("position");
    let covariance = geometry.get_attribute("covariance").expect("covariance");
    let color = geometry.get_attribute("color").expect("color");
    let centers = position.array();
    let covariances = covariance.array();
    let colors = color.data();

    let mut center_data = vec![0f32; count * 4];
    let mut covariance_a = vec![0f32; count * 4];
    let mut covariance_b = vec![0f32; count * 4];
    let mut color_data = vec![0u32; count];
    for (i, packed) in color_data.iter_mut().enumerate() {
        let (i3, i4, i6) = (i * 3, i * 4, i * 6);
        center_data[i4..i4 + 3].copy_from_slice(&centers[i3..i3 + 3]);
        covariance_a[i4..i4 + 4].copy_from_slice(&covariances[i6..i6 + 4]);
        covariance_b[i4..i4 + 2].copy_from_slice(&covariances[i6 + 4..i6 + 6]);
        let byte = |k: usize| colors.get(i4 + k) as u32 & 0xff;
        *packed = byte(0) | byte(1) << 8 | byte(2) << 16 | byte(3) << 24;
    }

    let mut bands = Vec::new();
    for (d, &band_words) in SH_BAND_WORDS.iter().enumerate().take(degree + 1).skip(1) {
        let attribute = geometry
            .get_attribute(&format!("sphericalHarmonics{d}"))
            .expect("counted by spherical_harmonics_degree");
        let words: Vec<u32> = {
            let data = attribute.data();
            (0..data.len()).map(|i| data.get(i) as u32).collect()
        };
        bands.push(read_only_storage(
            TypedArray::U32(words),
            1,
            Type::U32,
            count * band_words,
        ));
    }

    let (contribution_read, contribution_write) = if degree > 0 {
        let attribute =
            StorageBufferAttribute::new(TypedArray::F32(vec![0.0; count * 4]), 4, ArrayKind::F32);
        let write = storage(&attribute, Type::Vec4, count);
        (Some(write.to_read_only()), Some(write))
    } else {
        (None, None)
    };

    Buffers {
        count,
        degree,
        center_read: read_only_storage(TypedArray::F32(center_data), 4, Type::Vec4, count),
        covariance_a_read: read_only_storage(TypedArray::F32(covariance_a), 4, Type::Vec4, count),
        covariance_b_read: read_only_storage(TypedArray::F32(covariance_b), 4, Type::Vec4, count),
        color_read: read_only_storage(TypedArray::U32(color_data), 1, Type::U32, count),
        bands,
        contribution_read,
        contribution_write,
    }
}

/// `unpackSphericalHarmonicsCoefficients( buffer, splatIndex, words,
/// componentCount )`: each coefficient `( byte - 128 ) / 128`, four to a
/// word, the word read once into a var. The vars are pushed to `statements`
/// in three's order.
fn unpack_coefficients(
    buffer: &StorageArray,
    splat_index: &NodeRef,
    words: usize,
    components: usize,
    statements: &mut Vec<NodeRef>,
) -> Vec<NodeRef> {
    let mut coefficients = Vec::with_capacity(components);
    let mut remaining = components;
    for word in 0..words {
        if remaining == 0 {
            break;
        }
        let packed = to_var(
            None,
            buffer.element(splat_index.clone().mul(words as u32).add(word as u32)),
        );
        statements.push(packed.clone());
        let in_word = remaining.min(4);
        for byte_index in 0..in_word {
            let byte = packed.shift_right((byte_index * 8) as u32).bit_and(0xffu32);
            coefficients.push(byte.to(Type::F32).sub(128.0).div(128.0));
        }
        remaining -= in_word;
    }
    coefficients
}

/// `applySphericalHarmonicsBand( … )`: the band's coefficients as named
/// `vec3`s, weighted and summed.
fn apply_band(
    buffer: &StorageArray,
    splat_index: &NodeRef,
    degree: usize,
    name: &'static [&'static str],
    weights: Vec<NodeRef>,
    statements: &mut Vec<NodeRef>,
) -> NodeRef {
    let coefficients = unpack_coefficients(
        buffer,
        splat_index,
        SH_BAND_WORDS[degree],
        SH_BAND_COMPONENTS[degree],
        statements,
    );
    let mut result: Option<NodeRef> = None;
    for (i, weight) in weights.into_iter().enumerate() {
        let vector = to_var(
            Some(name[i]),
            vec3_join(vec![
                coefficients[i * 3].clone(),
                coefficients[i * 3 + 1].clone(),
                coefficients[i * 3 + 2].clone(),
            ]),
        );
        statements.push(vector.clone());
        let term = vector.mul(weight);
        result = Some(match result {
            None => term,
            Some(sum) => sum.add(term),
        });
    }
    result.expect("a band has terms")
}

const SH1_NAMES: &[&str] = &["sh1_0", "sh1_1", "sh1_2"];
const SH2_NAMES: &[&str] = &["sh2_0", "sh2_1", "sh2_2", "sh2_3", "sh2_4"];
const SH3_NAMES: &[&str] = &[
    "sh3_0", "sh3_1", "sh3_2", "sh3_3", "sh3_4", "sh3_5", "sh3_6",
];

/// `applySphericalHarmonics( rgb, center, localCameraPosition, splatIndex,
/// buffers )`: the bands up to the splats' degree, added to `rgb`.
fn apply_spherical_harmonics(
    rgb: &NodeRef,
    center: &NodeRef,
    local_camera_position: &NodeRef,
    splat_index: &NodeRef,
    buffers: &Buffers,
    statements: &mut Vec<NodeRef>,
) {
    let view_direction = to_var(
        Some("sphericalHarmonicsViewDirection"),
        center
            .clone()
            .sub(local_camera_position.clone())
            .normalize(),
    );
    statements.push(view_direction.clone());
    let (x, y, z) = (view_direction.x(), view_direction.y(), view_direction.z());

    let band1 = apply_band(
        &buffers.bands[0],
        splat_index,
        1,
        SH1_NAMES,
        vec![y.mul(-0.4886025), z.mul(0.4886025), x.mul(-0.4886025)],
        statements,
    );
    statements.push(rgb.add_assign(band1));

    if buffers.degree >= 2 {
        let xx = to_var(Some("shXX"), x.mul(x.clone()));
        let yy = to_var(Some("shYY"), y.mul(y.clone()));
        let zz = to_var(Some("shZZ"), z.mul(z.clone()));
        statements.extend([xx.clone(), yy.clone(), zz.clone()]);
        let band2 = apply_band(
            &buffers.bands[1],
            splat_index,
            2,
            SH2_NAMES,
            vec![
                x.mul(y.clone()).mul(1.0925484),
                y.mul(z.clone()).mul(-1.0925484),
                zz.mul(2.0).sub(xx.clone()).sub(yy.clone()).mul(0.3153915),
                x.mul(z.clone()).mul(-1.0925484),
                xx.sub(yy.clone()).mul(0.5462742),
            ],
            statements,
        );
        statements.push(rgb.add_assign(band2));

        if buffers.degree >= 3 {
            let xy = to_var(Some("shXY"), x.mul(y.clone()));
            statements.push(xy.clone());
            let band3 = apply_band(
                &buffers.bands[2],
                splat_index,
                3,
                SH3_NAMES,
                vec![
                    y.mul(xx.mul(3.0).sub(yy.clone())).mul(-0.5900436),
                    xy.mul(z.clone()).mul(2.8906114),
                    y.mul(zz.mul(4.0).sub(xx.clone()).sub(yy.clone()))
                        .mul(-0.4570458),
                    z.mul(zz.mul(2.0).sub(xx.mul(3.0)).sub(yy.mul(3.0)))
                        .mul(0.3731763),
                    x.mul(zz.mul(4.0).sub(xx.clone()).sub(yy.clone()))
                        .mul(-0.4570458),
                    z.mul(xx.sub(yy.clone())).mul(1.4453057),
                    x.mul(xx.sub(yy.mul(3.0))).mul(-0.5900436),
                ],
                statements,
            );
            statements.push(rgb.add_assign(band3));
        }
    }
}

/// `createSphericalHarmonicsComputeNode( buffers, localCameraPosition )`:
/// one invocation per splat writes its harmonics' contribution.
fn spherical_harmonics_compute_node(
    buffers: &Buffers,
    local_camera_position: &NodeRef,
) -> Option<ComputeFlow> {
    if buffers.degree == 0 {
        return None;
    }
    let splat_index = instance_index();
    let center = to_var(
        Some("center"),
        buffers.center_read.element(splat_index.clone()).xyz(),
    );
    let rgb = to_var(Some("sphericalHarmonicsContribution"), vec3(0.0, 0.0, 0.0));
    let mut statements = vec![center.clone(), rgb.clone()];
    apply_spherical_harmonics(
        &rgb,
        &center,
        local_camera_position,
        &splat_index,
        buffers,
        &mut statements,
    );
    statements.push(
        buffers
            .contribution_write
            .as_ref()
            .expect("allocated for degree > 0")
            .element(splat_index)
            .assign(vec4_join(vec![rgb, float(0.0)])),
    );
    let mut flow = ComputeFlow::new(statements, buffers.count);
    flow.workgroup_size = [WORKGROUP_SIZE, 1, 1];
    flow.name = Some("GaussianSplatSphericalHarmonics".to_owned());
    Some(flow)
}

/// `cameraViewport` for a single camera: `vec4( 0, 0, screenSize.x,
/// screenSize.y ).toConst( 'cameraViewport' )`.
fn camera_viewport() -> NodeRef {
    let size = screen_size();
    to_const(
        Some("cameraViewport"),
        vec4_join(vec![float(0.0), float(0.0), size.x(), size.y()]),
    )
}

/// `createMaterialNodes( buffers, sort, localCameraPosition )` for the
/// WebGPU path (precomputed harmonics): the vertex node, which projects the
/// splat's covariance to a screen-space ellipse and places the quad's corner
/// on it, and the colour node, the Gaussian falloff discarded past two
/// standard deviations.
fn create_material_nodes(buffers: &Buffers, sort: &CountingSort) -> (NodeRef, NodeRef) {
    // One node for both reads, as three's module-level `cameraViewport` is:
    // two would declare the `let` twice.
    let viewport = camera_viewport();
    let splat_uv = varying_property("vSplatUv", Type::Vec2, false);
    let splat_color = varying_property("vSplatColor", Type::Vec4, false);

    let mut s: Vec<NodeRef> = Vec::new();
    let var = |name: &'static str, value: NodeRef, s: &mut Vec<NodeRef>| {
        let v = to_var(Some(name), value);
        s.push(v.clone());
        v
    };

    let splat_index = var(
        "splatIndex",
        sort.order_read.element(instance_index()),
        &mut s,
    );
    let center = var(
        "center",
        buffers.center_read.element(splat_index.clone()).xyz(),
        &mut s,
    );
    let cov_a = var(
        "covA",
        buffers.covariance_a_read.element(splat_index.clone()),
        &mut s,
    );
    let cov_b = var(
        "covB",
        buffers.covariance_b_read.element(splat_index.clone()),
        &mut s,
    );
    let color = var(
        "splatColor",
        unpack_unorm_4x8(buffers.color_read.element(splat_index.clone())),
        &mut s,
    );
    let rgb = var("splatRgb", color.rgb(), &mut s);
    if let Some(contribution) = &buffers.contribution_read {
        s.push(rgb.add_assign(contribution.element(splat_index).rgb()));
    }

    s.push(splat_uv.assign(position_geometry().xy()));

    let view_center4 = var(
        "viewCenter4",
        highp_model_view_matrix().mul(vec4_join(vec![center, float(1.0)])),
        &mut s,
    );
    let view_center = var("viewCenter", view_center4.xyz(), &mut s);
    let center_clip = var(
        "centerClip",
        camera_projection_matrix().mul(view_center4),
        &mut s,
    );

    let m = highp_model_view_matrix();
    let row = |c: fn(&NodeRef) -> NodeRef| {
        vec3_join(vec![c(&m.element(0)), c(&m.element(1)), c(&m.element(2))])
    };
    let r0 = var("r0", row(NodeRef::x), &mut s);
    let r1 = var("r1", row(NodeRef::y), &mut s);
    let r2 = var("r2", row(NodeRef::z), &mut s);

    let cov0 = var(
        "cov0",
        vec3_join(vec![cov_a.x(), cov_a.y(), cov_a.z()]),
        &mut s,
    );
    let cov1 = var(
        "cov1",
        vec3_join(vec![cov_a.y(), cov_a.w(), cov_b.x()]),
        &mut s,
    );
    let cov2 = var(
        "cov2",
        vec3_join(vec![cov_a.z(), cov_b.x(), cov_b.y()]),
        &mut s,
    );

    let vc = |r: &NodeRef| {
        vec3_join(vec![
            dot(r.clone(), cov0.clone()),
            dot(r.clone(), cov1.clone()),
            dot(r.clone(), cov2.clone()),
        ])
    };
    let vc0 = var("vc0", vc(&r0), &mut s);
    let vc1 = var("vc1", vc(&r1), &mut s);
    let vc2 = var("vc2", vc(&r2), &mut s);

    let c00 = var("c00", dot(vc0.clone(), r0.clone()), &mut s);
    let c01 = var("c01", dot(vc0.clone(), r1.clone()), &mut s);
    let c02 = var("c02", dot(vc0, r2.clone()), &mut s);
    let c11 = var("c11", dot(vc1.clone(), r1), &mut s);
    let c12 = var("c12", dot(vc1, r2.clone()), &mut s);
    let c22 = var("c22", dot(vc2, r2), &mut s);

    let z = var("z", view_center.z().min(-0.01), &mut s);
    let inv_z = var("invZ", float(1.0).div(z), &mut s);
    let inv_z2 = var("invZ2", inv_z.mul(inv_z.clone()), &mut s);
    let projection = camera_projection_matrix();
    let focal = var(
        "focal",
        viewport.zw().mul(0.5).mul(vec2_join(vec![
            projection.element(0).x(),
            projection.element(1).y(),
        ])),
        &mut s,
    );

    let j00 = var("j00", focal.x().negate().mul(inv_z.clone()), &mut s);
    let j11 = var("j11", focal.y().negate().mul(inv_z), &mut s);
    let j02 = var(
        "j02",
        focal.x().mul(view_center.x()).mul(inv_z2.clone()),
        &mut s,
    );
    let j12 = var("j12", focal.y().mul(view_center.y()).mul(inv_z2), &mut s);

    let a_base = var(
        "cov2dABase",
        j00.mul(j00.clone())
            .mul(c00)
            .add(j00.mul(j02.clone()).mul(c02.clone()).mul(2.0))
            .add(j02.mul(j02.clone()).mul(c22.clone())),
        &mut s,
    );
    let b = var(
        "cov2dB",
        j00.mul(j11.clone())
            .mul(c01)
            .add(j00.mul(j12.clone()).mul(c02))
            .add(j02.mul(j11.clone()).mul(c12.clone()))
            .add(j02.mul(j12.clone()).mul(c22.clone())),
        &mut s,
    );
    let c_base = var(
        "cov2dCBase",
        j11.mul(j11.clone())
            .mul(c11)
            .add(j11.mul(j12.clone()).mul(c12).mul(2.0))
            .add(j12.mul(j12.clone()).mul(c22)),
        &mut s,
    );
    let a = var("cov2dA", a_base.add(KERNEL_2D_SIZE), &mut s);
    let c = var("cov2dC", c_base.add(KERNEL_2D_SIZE), &mut s);
    let det_base = var(
        "detBase",
        a_base.mul(c_base.clone()).sub(b.mul(b.clone())),
        &mut s,
    );
    let det = var("det", a.mul(c.clone()).sub(b.mul(b.clone())), &mut s);
    let alpha_scale = var(
        "alphaScale",
        max(det_base.div(max(det, 0.000001)), 0.0).sqrt(),
        &mut s,
    );

    s.push(splat_color.assign(vec4_join(vec![
        rgb.clamp(0.0, 1.0),
        color.w().mul(alpha_scale),
    ])));

    let half_trace = var("halfTrace", a.add(c.clone()).mul(0.5), &mut s);
    let radius = var(
        "radius",
        max(
            a.sub(c.clone()).mul(0.5).pow2().add(b.mul(b.clone())),
            0.0000001,
        )
        .sqrt(),
        &mut s,
    );
    let lambda1 = var(
        "lambda1",
        max(half_trace.add(radius.clone()), 0.0000001),
        &mut s,
    );
    let lambda2 = var(
        "lambda2",
        max(half_trace.sub(radius.clone()), 0.0000001),
        &mut s,
    );
    let axis1 = var("axis1", vec2(1.0, 0.0), &mut s);

    let angle = to_var(Some("angle"), b.mul(2.0).atan2(a.sub(c)).mul(0.5));
    s.push(if_then(
        radius.greater_than(0.00001),
        vec![
            angle.clone(),
            axis1.assign(vec2_join(vec![angle.cos(), angle.sin()])),
        ],
    ));

    let axis2 = var(
        "axis2",
        vec2_join(vec![axis1.y().negate(), axis1.x()]),
        &mut s,
    );
    let scale1 = var(
        "scale1",
        lambda1.sqrt().min(MAX_SCREEN_SPACE_SPLAT_SIZE),
        &mut s,
    );
    let scale2 = var(
        "scale2",
        lambda2.sqrt().min(MAX_SCREEN_SPACE_SPLAT_SIZE),
        &mut s,
    );
    let corner = position_geometry();
    let offset_pixels = var(
        "offsetPixels",
        axis1
            .mul(corner.x())
            .mul(scale1)
            .add(axis2.mul(corner.y()).mul(scale2)),
        &mut s,
    );
    let offset_ndc = var(
        "offsetNdc",
        offset_pixels.mul(2.0).div(viewport.zw()),
        &mut s,
    );
    let clip = var(
        "clip",
        center_clip.add(vec4_join(vec![
            offset_ndc.mul(center_clip.w()),
            float(0.0),
            float(0.0),
        ])),
        &mut s,
    );
    let clip_limit = var("clipLimit", center_clip.w().mul(CLIP_XY), &mut s);

    let outside = view_center
        .z()
        .greater_than_equal(-0.01)
        .or(center_clip.z().less_than(center_clip.w().negate()))
        .or(center_clip.z().greater_than(center_clip.w()))
        .or(center_clip.x().less_than(clip_limit.negate()))
        .or(center_clip.x().greater_than(clip_limit.clone()))
        .or(center_clip.y().less_than(clip_limit.negate()))
        .or(center_clip.y().greater_than(clip_limit));
    s.push(if_then(
        outside,
        vec![clip.assign(vec4_join(vec![
            float(2.0),
            float(2.0),
            float(2.0),
            float(1.0),
        ]))],
    ));

    let vertex_node = block(s, clip);

    let r2 = to_var(Some("r2"), dot(splat_uv.clone(), splat_uv));
    let fragment_node = block(
        vec![r2.clone(), if_then(r2.greater_than(4.0), vec![discard()])],
        vec4_join(vec![
            splat_color.rgb(),
            exp(r2.mul(-0.5)).mul(splat_color.w()),
        ]),
    );

    (vertex_node, fragment_node)
}
