//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Ports of `three.js/examples/jsm/csm/CSMFrustum.js` and `CSMShadowNode.js`
//! (Cascaded Shadow Maps for `WebGPURenderer`; three's page credits
//! StrandedKitty, <https://github.com/strandedkitty/three-csm>).
//!
//! A [`CsmShadowNode`] given to a `DirectionalLight`'s shadow
//! ([`LightShadow::csm`](super::LightShadow::csm), three's
//! `light.shadow.shadowNode = csm`) replaces the light's one shadow map with
//! [`cascades`](CsmShadowNode::cascades) of them. The view frustum out to
//! `min( camera.far, maxFar )` is split by the chosen scheme
//! ([`CsmMode`]); each slice gets a placeholder light ([`CsmLight`], three's
//! `LwLight`) carrying a copy of the light's shadow, whose orthographic camera
//! is sized to the slice once ([`CsmShadowNode::update_frustums`]) and moved
//! over it, snapped to its texels, before every frame
//! ([`CsmShadowNode::update_before`]). Every cascade renders its own map, as
//! an ordinary `ShadowNode` would, and a receiver reads the cascade whose
//! `[ break before, break ]` range holds its linear view depth.
//!
//! Unlike the `SunLight`'s cascades (`sun_shadow.rs`), the cascades are
//! separate maps, not tiles of an atlas, and they do not blend unless
//! [`fade`](CsmShadowNode::fade) is set.

use std::cell::RefCell;
use std::rc::Rc;

use crate::math::{CoordinateSystem, Matrix4, Vector2, Vector3};
use crate::nodes::tsl::{
    float, if_then, normal_world, position_view, shadow_normal_bias, shadow_position_world, to_var,
    uniform, vec3_join, vec4_join, view_z_to_orthographic_depth,
};
use crate::nodes::{NodeRef, Type, UniformGroup, UniformSource};

use super::light_shadow::{LightShadow, ShadowCamera};
use super::shadow_filter::{ShadowFilter, ShadowFilterMap};

/// The most cascades one [`CsmShadowNode`] can have in the port: the
/// renderer keeps each light's per-cascade uniforms in fixed arrays.
pub const MAX_CASCADES: usize = 8;

/// `CSMFrustum.vertices` — the near and far planes' corners, in the order
/// three draws them:
///
/// ```text
/// 3 --- 0
/// |     |
/// 2 --- 1
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CsmFrustumVertices {
    /// `vertices.near`.
    pub near: [Vector3; 4],
    /// `vertices.far`.
    pub far: [Vector3; 4],
}

/// `class CSMFrustum` — the frustum of a CSM instance, as the eight corners
/// of its near and far planes in some space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CsmFrustum {
    /// `this.zNear` — `-1` for WebGL's clip space, `0` for WebGPU's, `1` with
    /// a reversed depth buffer.
    pub z_near: f64,
    /// `this.zFar` — `1`, or `0` with a reversed depth buffer.
    pub z_far: f64,
    /// `this.vertices`.
    pub vertices: CsmFrustumVertices,
}

/// `CSMFrustum~Data` — the constructor's options.
#[derive(Clone, Copy, Debug, Default)]
pub struct CsmFrustumData {
    /// `data.webGL`.
    pub web_gl: bool,
    /// `data.reversedDepth`.
    pub reversed_depth: bool,
    /// `data.projectionMatrix`.
    pub projection_matrix: Option<Matrix4>,
    /// `data.maxFar` (10000 when `None`).
    pub max_far: Option<f64>,
}

impl Default for CsmFrustum {
    fn default() -> Self {
        Self::new(CsmFrustumData::default())
    }
}

impl CsmFrustum {
    /// `new CSMFrustum( data )`.
    pub fn new(data: CsmFrustumData) -> Self {
        let mut frustum = Self {
            z_near: if data.web_gl { -1.0 } else { 0.0 },
            z_far: 1.0,
            vertices: CsmFrustumVertices::default(),
        };

        if let Some(projection_matrix) = data.projection_matrix {
            frustum.set_from_projection_matrix(&projection_matrix, data.max_far.unwrap_or(10000.0));
        }

        // In case of reversed depth buffer, zNear and zFar must be 1 and 0
        // respectively regardless of the coordinate system.
        if data.reversed_depth {
            frustum.z_near = 1.0;
            frustum.z_far = 0.0;
        }

        frustum
    }

    /// `setFromProjectionMatrix( projectionMatrix, maxFar )` — the corners of
    /// the view volume `projection_matrix` projects, in view space, the far
    /// ones pulled in to `max_far` (scaled towards the eye for a perspective
    /// projection, clamped in `z` for an orthographic one).
    pub fn set_from_projection_matrix(
        &mut self,
        projection_matrix: &Matrix4,
        max_far: f64,
    ) -> &CsmFrustumVertices {
        let z_near = self.z_near;
        let z_far = self.z_far;
        let is_orthographic = projection_matrix.elements[2 * 4 + 3] == 0.0;

        let mut inverse_projection_matrix = *projection_matrix;
        inverse_projection_matrix.invert();

        // 3 --- 0  vertices.near/far order
        // |     |
        // 2 --- 1
        // clip space spans from [-1, 1]

        let corners = [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)];

        for (v, (x, y)) in self.vertices.near.iter_mut().zip(corners) {
            *v = Vector3::new(x, y, z_near);
            v.apply_matrix4(&inverse_projection_matrix);
        }

        for (v, (x, y)) in self.vertices.far.iter_mut().zip(corners) {
            *v = Vector3::new(x, y, z_far);
            v.apply_matrix4(&inverse_projection_matrix);

            let abs_z = v.z.abs();
            if is_orthographic {
                v.z *= (max_far / abs_z).min(1.0);
            } else {
                v.multiply_scalar((max_far / abs_z).min(1.0));
            }
        }

        &self.vertices
    }

    /// `split( breaks, target )` — cuts this frustum at each break (a
    /// fraction of the far plane's depth) into `breaks.len()` frustums,
    /// growing or truncating `target` to that many.
    pub fn split(&self, breaks: &[f64], target: &mut Vec<CsmFrustum>) {
        while breaks.len() > target.len() {
            target.push(CsmFrustum::default());
        }

        target.truncate(breaks.len());

        let near = self.vertices.near[0].z;
        let far = self.vertices.far[0].z;

        for (i, cascade) in target.iter_mut().enumerate() {
            if i == 0 {
                cascade.vertices.near = self.vertices.near;
            } else {
                let alpha = (breaks[i - 1] * far - near) / (far - near);

                for j in 0..4 {
                    cascade.vertices.near[j].lerp_vectors(
                        &self.vertices.near[j],
                        &self.vertices.far[j],
                        alpha,
                    );
                }
            }

            if i == breaks.len() - 1 {
                cascade.vertices.far = self.vertices.far;
            } else {
                let alpha = (breaks[i] * far - near) / (far - near);

                for j in 0..4 {
                    cascade.vertices.far[j].lerp_vectors(
                        &self.vertices.near[j],
                        &self.vertices.far[j],
                        alpha,
                    );
                }
            }
        }
    }

    /// `toSpace( cameraMatrix, target )` — this frustum's corners through
    /// `camera_matrix`, into `target`.
    pub fn to_space(&self, camera_matrix: &Matrix4, target: &mut CsmFrustum) {
        for i in 0..4 {
            target.vertices.near[i] = self.vertices.near[i];
            target.vertices.near[i].apply_matrix4(camera_matrix);

            target.vertices.far[i] = self.vertices.far[i];
            target.vertices.far[i].apply_matrix4(camera_matrix);
        }
    }
}

/// `CSMShadowNode.mode` — how the view frustum is split.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CsmMode {
    /// `'uniform'` — equal depth slices.
    Uniform,
    /// `'logarithmic'` — slices growing geometrically with depth.
    Logarithmic,
    /// `'practical'` — the average of the two (λ = 0.5). The default.
    #[default]
    Practical,
    /// `'custom'` — [`CsmShadowNode::custom_splits_callback`] pushes the
    /// breaks.
    Custom,
}

/// `customSplitsCallback( cascades, near, far, breaks )` — pushes
/// `cascades` breaks, each a fraction of `far`, the last one `1`.
pub type CsmSplitsCallback = Rc<dyn Fn(usize, f64, f64, &mut Vec<f64>)>;

/// `CSMShadowNode~Data` — the constructor's options, with three's defaults.
#[derive(Clone)]
pub struct CsmData {
    /// `data.cascades` (default 3).
    pub cascades: usize,
    /// `data.maxFar` (default 100000).
    pub max_far: f64,
    /// `data.mode` (default `'practical'`).
    pub mode: CsmMode,
    /// `data.lightMargin` (default 200).
    pub light_margin: f64,
    /// `data.customSplitsCallback`.
    pub custom_splits_callback: Option<CsmSplitsCallback>,
}

impl Default for CsmData {
    fn default() -> Self {
        Self {
            cascades: 3,
            max_far: 100000.0,
            mode: CsmMode::Practical,
            light_margin: 200.0,
            custom_splits_callback: None,
        }
    }
}

/// The fields of the scene's camera `CSMShadowNode` reads through
/// `this.camera`: `near` and `far`, `projectionMatrix` (at
/// [`CsmShadowNode::update_frustums`]) and `matrixWorld` (every frame).
///
/// Three keeps the camera object itself and reads it live; the port keeps
/// these numbers, and the renderer refreshes `near`, `far` and
/// `matrix_world` from the camera it renders with before each frame's
/// [`CsmShadowNode::update_before`]. The projection is refreshed only by
/// [`CsmShadowNode::set_camera`], which the page calls where three's page
/// calls `csm.updateFrustums()` (after a resize).
#[derive(Clone, Copy, Debug)]
pub struct CsmCamera {
    /// `camera.near`.
    pub near: f64,
    /// `camera.far`.
    pub far: f64,
    /// `camera.projectionMatrix`, under `WebGPUCoordinateSystem`.
    pub projection_matrix: Matrix4,
    /// `camera.matrixWorld`.
    pub matrix_world: Matrix4,
}

impl CsmCamera {
    /// The four fields of `camera`.
    pub fn of(camera: &dyn crate::cameras::RenderCamera) -> Self {
        Self {
            near: camera.near(),
            far: camera.far(),
            projection_matrix: camera.projection_matrix(),
            matrix_world: camera.matrix_world(),
        }
    }
}

/// `class LwLight extends Object3D` — one cascade's shadow caster: no light
/// of its own, an `Object3D` with a `target` (added to the light's parent
/// beside it) and a copy of the light's shadow.
#[derive(Clone)]
pub struct CsmLight {
    /// `lwLight.position`, in the light's parent's space.
    pub position: Vector3,
    /// `lwLight.target.position`, in the same space.
    pub target: Vector3,
    /// `lwLight.castShadow` (true).
    pub cast_shadow: bool,
    /// `lwLight.shadow` — `light.shadow.clone()` with `bias * ( i + 1 )`.
    pub shadow: LightShadow,
}

/// `class CSMShadowNode extends ShadowBaseNode` — Cascaded Shadow Maps for a
/// `DirectionalLight`. See the module documentation.
///
/// Shared ([`CsmShadowNodeRef`]) between the page, which changes its
/// settings, and the light's shadow, which the renderer reads it through.
pub struct CsmShadowNode {
    /// `this.camera` — `None` until the node's first setup, the first frame
    /// that renders a receiver of the light (`_init()`).
    pub camera: Option<CsmCamera>,
    /// `this.cascades`.
    pub cascades: usize,
    /// `this.maxFar`.
    pub max_far: f64,
    /// `this.mode`.
    pub mode: CsmMode,
    /// `this.lightMargin` — how far towards the light each cascade's camera
    /// is pulled back from its box, so casters outside the view still cast
    /// into it.
    pub light_margin: f64,
    /// `this.customSplitsCallback`.
    pub custom_splits_callback: Option<CsmSplitsCallback>,
    /// `this.fade` — blend each cascade into the next over a margin instead
    /// of cutting at the break. Read when the receivers' shaders are built
    /// and by [`update_frustums`](Self::update_frustums).
    pub fade: bool,
    /// `this.breaks` — the far edge of each cascade, as a fraction of `min(
    /// camera.far, maxFar )`.
    pub breaks: Vec<f64>,
    /// `this._cascades` — each cascade's `( break before, break )`.
    pub cascade_ranges: Vec<Vector2>,
    /// `this.mainFrustum`.
    pub main_frustum: Option<CsmFrustum>,
    /// `this.frustums` — one per cascade, in view space.
    pub frustums: Vec<CsmFrustum>,
    /// `this.lights` — one placeholder per cascade.
    pub lights: Vec<CsmLight>,
}

/// A [`CsmShadowNode`] as a page and a light's shadow both hold it.
pub type CsmShadowNodeRef = Rc<RefCell<CsmShadowNode>>;

impl CsmShadowNode {
    /// `new CSMShadowNode( light, data )`. The light is the one whose shadow
    /// the node is then given to ([`LightShadow::csm`](super::LightShadow::csm)).
    #[allow(clippy::new_ret_no_self)] // a shared handle, as three's object is
    pub fn new(data: CsmData) -> CsmShadowNodeRef {
        Rc::new(RefCell::new(Self {
            camera: None,
            cascades: data.cascades,
            max_far: data.max_far,
            mode: data.mode,
            light_margin: data.light_margin,
            custom_splits_callback: data.custom_splits_callback,
            fade: false,
            breaks: Vec::new(),
            cascade_ranges: Vec::new(),
            main_frustum: None,
            frustums: Vec::new(),
            lights: Vec::new(),
        }))
    }

    /// `_init( { camera, renderer } )`: the main frustum (WebGPU's clip
    /// space, no reversed depth), one placeholder light per cascade with a
    /// copy of `light_shadow` whose bias grows with the cascade number, and
    /// [`update_frustums`](Self::update_frustums).
    pub fn init(&mut self, light_shadow: &LightShadow, camera: CsmCamera) {
        assert!(
            self.cascades <= MAX_CASCADES,
            "three-rs: CSMShadowNode supports at most {MAX_CASCADES} cascades, got {}",
            self.cascades
        );
        self.camera = Some(camera);

        self.main_frustum = Some(CsmFrustum::new(CsmFrustumData {
            web_gl: false,
            reversed_depth: false,
            ..CsmFrustumData::default()
        }));

        for i in 0..self.cascades {
            let mut shadow = light_shadow.copied();
            shadow.bias *= (i + 1) as f64;
            // `ShadowNode.setupShadow()`'s `shadow.camera.coordinateSystem =
            // camera.coordinateSystem`.
            if let ShadowCamera::Orthographic(c) = &mut shadow.camera {
                c.coordinate_system = CoordinateSystem::WebGpu;
            }

            self.lights.push(CsmLight {
                position: Vector3::ZERO,
                target: Vector3::ZERO,
                cast_shadow: true,
                shadow,
            });

            self.cascade_ranges.push(Vector2::new(0.0, 0.0));
        }

        self.update_frustums();
    }

    /// Sets `this.camera`'s numbers from `camera` and runs
    /// [`update_frustums`](Self::update_frustums): what three's page does
    /// with `csm.updateFrustums()` after it changes the camera.
    pub fn set_camera(&mut self, camera: &dyn crate::cameras::RenderCamera) {
        self.camera = Some(CsmCamera::of(camera));
        if self.main_frustum.is_some() {
            self.update_frustums();
        }
    }

    fn camera(&self) -> &CsmCamera {
        self.camera
            .as_ref()
            .expect("three-rs: CSMShadowNode has no camera before its first setup")
    }

    /// `_initCascades()`.
    fn init_cascades(&mut self) {
        let projection_matrix = self.camera().projection_matrix;
        let max_far = self.max_far;
        let main = self
            .main_frustum
            .as_mut()
            .expect("three-rs: CSMShadowNode has no main frustum before its first setup");
        main.set_from_projection_matrix(&projection_matrix, max_far);
        main.split(&self.breaks, &mut self.frustums);
    }

    /// `_getBreaks()`.
    fn get_breaks(&mut self) {
        let camera = *self.camera();
        let far = camera.far.min(self.max_far);
        let amount = self.cascades;

        self.breaks.clear();

        match self.mode {
            CsmMode::Uniform => uniform_split(amount, camera.near, far, &mut self.breaks),
            CsmMode::Logarithmic => logarithmic_split(amount, camera.near, far, &mut self.breaks),
            CsmMode::Practical => practical_split(amount, camera.near, far, 0.5, &mut self.breaks),
            CsmMode::Custom => {
                let Some(callback) = self.custom_splits_callback.clone() else {
                    // `console.error()`, then three calls the undefined
                    // callback, which throws.
                    panic!("CSM: Custom split scheme callback not defined.");
                };
                callback(amount, camera.near, far, &mut self.breaks);
            }
        }
    }

    /// `_setLightBreaks()`.
    fn set_light_breaks(&mut self) {
        for i in 0..self.cascades {
            let amount = self.breaks[i];
            let prev = if i == 0 { 0.0 } else { self.breaks[i - 1] };

            self.cascade_ranges[i] = Vector2::new(prev, amount);
        }
    }

    /// `_updateShadowBounds()`: each cascade's camera a square as wide as
    /// its frustum's longest diagonal (widened by the fade margin with
    /// `fade`).
    fn update_shadow_bounds(&mut self) {
        let camera = *self.camera();

        for (i, frustum) in self.frustums.iter().enumerate() {
            // Get the two points that represent that furthest points on the
            // frustum assuming that's either the diagonal across the far
            // plane or the diagonal across the whole frustum itself.
            let near_verts = &frustum.vertices.near;
            let far_verts = &frustum.vertices.far;
            let point1 = far_verts[0];

            let point2 = if point1.distance_to(&far_verts[2]) > point1.distance_to(&near_verts[2]) {
                far_verts[2]
            } else {
                near_verts[2]
            };

            let mut squared_bb_width = point1.distance_to(&point2);

            if self.fade {
                // expand the shadow extents by the fade margin if fade is
                // enabled.
                let far = camera.far.max(self.max_far);
                let linear_depth = frustum.vertices.far[0].z / (far - camera.near);
                let margin = 0.25 * linear_depth.powf(2.0) * (far - camera.near);

                squared_bb_width += margin;
            }

            let ShadowCamera::Orthographic(shadow_cam) = &mut self.lights[i].shadow.camera else {
                panic!("three-rs: a CSM light's shadow camera is orthographic");
            };
            shadow_cam.left = -squared_bb_width / 2.0;
            shadow_cam.right = squared_bb_width / 2.0;
            shadow_cam.top = squared_bb_width / 2.0;
            shadow_cam.bottom = -squared_bb_width / 2.0;
            shadow_cam.update_projection_matrix();
        }
    }

    /// `updateFrustums()` — "applications must call this method every time
    /// they change camera or CSM settings".
    pub fn update_frustums(&mut self) {
        self.get_breaks();
        self.init_cascades();
        self.update_shadow_bounds();
        self.set_light_breaks();
    }

    /// `updateBefore()`: each cascade's frustum is taken into the light's
    /// orientation, boxed, and its placeholder light put at the box's
    /// centre, pulled [`light_margin`](Self::light_margin) back towards the
    /// light and snapped to the cascade's texels, aiming along the light.
    ///
    /// `light_position` and `light_target` are `light.position` and
    /// `light.target.position`, the placeholders' positions are in the
    /// same space (three adds them to the light's parent).
    pub fn update_before(&mut self, light_position: &Vector3, light_target: &Vector3) {
        let camera_matrix_world = self.camera().matrix_world;
        let up = Vector3::new(0.0, 1.0, 0.0);

        let mut light_direction = Vector3::ZERO;
        light_direction.sub_vectors(light_target, light_position);
        light_direction.normalize();

        // for each frustum we need to find its min-max box aligned with the
        // light orientation the position in _lightOrientationMatrix does not
        // matter, as we transform there and back
        let mut light_orientation_matrix = Matrix4::identity();
        light_orientation_matrix.look_at(light_position, light_target, &up);
        let mut light_orientation_matrix_inverse = light_orientation_matrix;
        light_orientation_matrix_inverse.invert();

        let mut light_space_frustum = CsmFrustum::default();

        for (i, frustum) in self.frustums.iter().enumerate() {
            let lw_light = &mut self.lights[i];
            let shadow = &lw_light.shadow;
            let ShadowCamera::Orthographic(shadow_cam) = &shadow.camera else {
                panic!("three-rs: a CSM light's shadow camera is orthographic");
            };
            let texel_width = (shadow_cam.right - shadow_cam.left) / shadow.map_size.x;
            let texel_height = (shadow_cam.top - shadow_cam.bottom) / shadow.map_size.y;

            let mut camera_to_light_matrix = Matrix4::identity();
            camera_to_light_matrix
                .multiply_matrices(&light_orientation_matrix_inverse, &camera_matrix_world);
            frustum.to_space(&camera_to_light_matrix, &mut light_space_frustum);

            let near_verts = &light_space_frustum.vertices.near;
            let far_verts = &light_space_frustum.vertices.far;

            // `_bbox.makeEmpty()`, eight `expandByPoint()`s, `getCenter()`.
            let mut min_v = Vector3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
            let mut max_v = Vector3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
            for j in 0..4 {
                for p in [near_verts[j], far_verts[j]] {
                    min_v.min(&p);
                    max_v.max(&p);
                }
            }

            let mut center = Vector3::ZERO;
            center.add_vectors(&min_v, &max_v);
            center.multiply_scalar(0.5);
            center.z = max_v.z + self.light_margin;
            center.x = (center.x / texel_width).floor() * texel_width;
            center.y = (center.y / texel_height).floor() * texel_height;
            center.apply_matrix4(&light_orientation_matrix);

            lw_light.position = center;
            lw_light.target = center;
            lw_light.target.add(&light_direction);
        }
    }
}

/// `uniformSplit( amount, near, far, target )`.
fn uniform_split(amount: usize, near: f64, far: f64, target: &mut Vec<f64>) {
    for i in 1..amount {
        target.push((near + (far - near) * i as f64 / amount as f64) / far);
    }

    target.push(1.0);
}

/// `logarithmicSplit( amount, near, far, target )`.
fn logarithmic_split(amount: usize, near: f64, far: f64, target: &mut Vec<f64>) {
    for i in 1..amount {
        target.push((near * (far / near).powf(i as f64 / amount as f64)) / far);
    }

    target.push(1.0);
}

/// `practicalSplit( amount, near, far, lambda, target )` — `MathUtils.lerp()`
/// of the uniform and logarithmic breaks.
fn practical_split(amount: usize, near: f64, far: f64, lambda: f64, target: &mut Vec<f64>) {
    let mut uniform_array = Vec::new();
    let mut log_array = Vec::new();
    logarithmic_split(amount, near, far, &mut log_array);
    uniform_split(amount, near, far, &mut uniform_array);

    for i in 1..amount {
        target.push(crate::math::math_utils::lerp(
            uniform_array[i - 1],
            log_array[i - 1],
            lambda,
        ));
    }

    target.push(1.0);
}

/// `uniform( 'mat4' )` of cascade `cascade`'s `ShadowNode`: its
/// `shadow.matrix` (`lightShadowMatrix( lwLight )`).
pub(crate) fn csm_shadow_matrix(index: usize, cascade: usize) -> NodeRef {
    uniform(
        UniformSource::CsmShadowMatrix(index, cascade),
        Type::Mat4,
        UniformGroup::Render,
        None,
    )
}

/// `reference( 'bias', 'float', shadow )` of cascade `cascade`'s shadow.
fn csm_shadow_bias(index: usize, cascade: usize) -> NodeRef {
    uniform(
        UniformSource::CsmShadowBias(index, cascade),
        Type::F32,
        UniformGroup::Render,
        None,
    )
}

/// `reference( '_cascades', 'vec2', this ).element( i )`.
fn csm_cascade(index: usize, cascade: usize) -> NodeRef {
    uniform(
        UniformSource::CsmCascade(index, cascade),
        Type::Vec2,
        UniformGroup::Render,
        None,
    )
}

/// `uniform( 'float' ).onRenderUpdate( () => Math.min( this.maxFar,
/// this.camera.far ) )` — `shadowFar`.
fn csm_shadow_far(index: usize) -> NodeRef {
    uniform(
        UniformSource::CsmShadowFar(index),
        Type::F32,
        UniformGroup::Render,
        None,
    )
}

/// `reference( 'camera.near', 'float', this )`.
fn csm_camera_near(index: usize) -> NodeRef {
    uniform(
        UniformSource::CsmCameraNear(index),
        Type::F32,
        UniformGroup::Render,
        None,
    )
}

/// One cascade's `ShadowNode.setupShadow()` for a planar map:
/// `lightShadowMatrix * ( shadowPositionWorld + normalWorld * normalBias )`
/// — `biased` is the parenthesis, shared by every cascade — its coordinate
/// with the cascade's own bias, the filter behind the frustum test, then
/// `mix( 1, shadow, shadowIntensity )`.
fn cascade_shadow(
    index: usize,
    cascade: usize,
    map: &ShadowFilterMap,
    filter: &ShadowFilter,
    biased: &NodeRef,
) -> NodeRef {
    let position = csm_shadow_matrix(index, cascade).mul(biased.clone());
    let divided = position.clone().xyz().div(position.w());
    let coord = vec3_join(vec![
        divided.clone().x(),
        float(1.0).sub(divided.clone().y()),
        divided.z().add(csm_shadow_bias(index, cascade)),
    ]);
    let shadow = crate::materials::phong::shadow_filter_test(index, map, filter, coord);
    crate::nodes::tsl::mix(
        float(1.0),
        shadow,
        crate::nodes::tsl::shadow_intensity(index),
    )
}

/// `CSMShadowNode._setupStandard()` (or `_setupFade()` with `fade`) for the
/// light at `index`, whose cascades read `maps`.
///
/// `shadowPositionWorld` must already have been assigned (the caller pushes
/// `setupShadowPosition()`'s statement). Three builds each cascade's
/// `ShadowNode` inside its branch; the port declares the biased world
/// position and the linear depth as vars ahead of the branches, so nodes
/// shared with the rest of the shader (the world normal, the view position)
/// are not trapped in a branch scope, and keeps the running value as a
/// `float` (three's `vec4( 1 )` holds the same number in every channel).
pub(crate) fn csm_shadow_factor(
    index: usize,
    maps: &[ShadowFilterMap],
    filter: &ShadowFilter,
    fade: bool,
    out: &mut Vec<NodeRef>,
) -> NodeRef {
    let biased = to_var(
        None,
        vec4_join(vec![
            shadow_position_world().add(normal_world().mul(shadow_normal_bias(index))),
            float(1.0),
        ]),
    );
    out.push(biased.clone());

    let linear_depth = to_var(
        Some("linearDepth"),
        view_z_to_orthographic_depth(
            position_view().z(),
            csm_camera_near(index),
            csm_shadow_far(index),
        ),
    );
    out.push(linear_depth.clone());

    let ret = to_var(Some("shadowValue"), float(1.0));
    out.push(ret.clone());

    let last_cascade = maps.len().saturating_sub(1);

    for (i, map) in maps.iter().enumerate() {
        let cascade = csm_cascade(index, i);
        let shadow = cascade_shadow(index, i, map, filter, &biased);

        if !fade {
            out.push(if_then(
                linear_depth
                    .clone()
                    .greater_than_equal(cascade.clone().x())
                    .and(linear_depth.clone().less_than_equal(cascade.y())),
                vec![ret.assign(shadow)],
            ));
            continue;
        }

        // `_setupFade()`: each cascade reaches half a margin past its
        // breaks (the last one not past its far end) and fades out over it.
        let cascade_center = cascade.clone().x().add(cascade.clone().y()).div(2.0);
        let closest_edge = linear_depth
            .clone()
            .less_than(cascade_center.clone())
            .select(cascade.clone().x(), cascade.clone().y());
        let margin = to_var(None, float(0.25).mul(closest_edge.pow(float(2.0))));
        out.push(margin.clone());
        let csm_x = to_var(None, cascade.clone().x().sub(margin.clone().div(2.0)));
        out.push(csm_x.clone());
        let csm_y = if i == last_cascade {
            to_var(None, cascade.y())
        } else {
            to_var(None, cascade.y().add(margin.clone().div(2.0)))
        };
        out.push(csm_y.clone());

        let in_range = linear_depth
            .clone()
            .greater_than_equal(csm_x.clone())
            .and(linear_depth.clone().less_than_equal(csm_y.clone()));

        let dist = to_var(
            None,
            linear_depth
                .clone()
                .sub(csm_x)
                .min(csm_y.sub(linear_depth.clone())),
        );
        let mut ratio = dist.clone().div(margin).clamp(float(0.0), float(1.0));
        if i == 0 {
            // don't fade at nearest edge
            ratio = linear_depth
                .clone()
                .greater_than(cascade_center)
                .select(ratio, float(1.0));
        }

        out.push(if_then(
            in_range,
            vec![
                dist,
                ret.assign(ret.clone().sub(float(1.0).sub(shadow).mul(ratio))),
            ],
        ));
    }

    ret
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The practical split is the midpoint of the uniform and logarithmic
    /// ones, and every scheme ends on 1.
    #[test]
    fn the_split_schemes() {
        let mut uniform = Vec::new();
        uniform_split(4, 1.0, 101.0, &mut uniform);
        assert_eq!(uniform, vec![26.0 / 101.0, 51.0 / 101.0, 76.0 / 101.0, 1.0]);

        let mut logarithmic = Vec::new();
        logarithmic_split(2, 1.0, 100.0, &mut logarithmic);
        assert_eq!(logarithmic, vec![0.1, 1.0]);

        let mut practical = Vec::new();
        practical_split(2, 1.0, 100.0, 0.5, &mut practical);
        assert_eq!(practical, vec![(50.5 / 100.0 + 0.1) / 2.0, 1.0]);
    }

    /// `split()` with one break copies the frustum; with more, the corners
    /// are interpolated along the edges by depth.
    #[test]
    fn split_interpolates_by_depth() {
        let mut camera = crate::cameras::PerspectiveCamera::new(90.0, 1.0, 1.0, 100.0);
        camera.update_projection_matrix();
        let mut main = CsmFrustum::default();
        main.set_from_projection_matrix(&camera.projection_matrix, 100.0);
        assert!((main.vertices.near[0].z + 1.0).abs() < 1e-12);
        assert!((main.vertices.far[0].z + 100.0).abs() < 1e-9);

        let mut target = Vec::new();
        main.split(&[1.0], &mut target);
        assert_eq!(target, vec![main]);

        main.split(&[0.5, 1.0], &mut target);
        assert_eq!(target.len(), 2);
        assert!((target[0].vertices.far[0].z + 50.0).abs() < 1e-9);
        assert_eq!(target[1].vertices.near, target[0].vertices.far);
        assert_eq!(target[1].vertices.far, main.vertices.far);
    }
}
