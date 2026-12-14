//! Ports of `three.js/examples/jsm/lights/SunLightShadow.js` (the cascade fit)
//! and `SunShadowNode.js` (the cascaded receiver). three.js, MIT (see
//! `LICENSE-three.js`).
//!
//! A [`SunLight`](crate::addons::lights::SunLight) casts Cascaded Shadow Maps:
//! the view frustum from `camera.near` to `min( shadow.camera.far,
//! camera.far )` is cut into [`CASCADE_COUNT`] slices by the practical split
//! scheme, each slice is fitted with an orthographic camera looking down the
//! sun's direction, and every cascade renders into its own tile of one depth
//! atlas, `mapSize` per tile and [`FRAME_EXTENTS`] tiles. A receiver picks its
//! cascade by its view depth and blends into the next one over the last
//! [`CASCADE_FADE`] of the slice.

use crate::cameras::OrthographicCamera;
use crate::materials::phong::shadow_coord_test;
use crate::math::{CoordinateSystem, Matrix4, Vector2, Vector3, Vector4};
use crate::nodes::tsl::{
    float, if_then, mix, normal_world, position_view, shadow_intensity, shadow_normal_bias,
    shadow_position_world, smoothstep, to_var, uniform, vec4_join,
};
use crate::nodes::{NodeRef, Type, UniformGroup, UniformSource};

use super::shadow_filter::{ShadowFilter, ShadowFilterMap};

/// `_cascadeCount` — "must match the cascade count in the sun shadow shader
/// chunks".
pub const CASCADE_COUNT: usize = 2;

/// `_cascadeFade` — the fraction of each cascade's depth range that blends
/// into the next cascade.
pub const CASCADE_FADE: f64 = 0.1;

/// `this._frameExtents.set( 2, 1 )`: the cascades sit side by side in the
/// atlas.
pub const FRAME_EXTENTS: Vector2 = Vector2 { x: 2.0, y: 1.0 };

/// The view camera a cascade fit reads: `viewCamera.near`, `.far`,
/// `.projectionMatrixInverse`, `.matrixWorld` and `.isPerspectiveCamera`.
/// The port has only WebGPU's coordinate system and no reversed depth, so the
/// near plane is NDC `z = 0`.
#[derive(Clone, Copy, Debug)]
pub struct SunViewCamera {
    /// `viewCamera.near`.
    pub near: f64,
    /// `viewCamera.far`.
    pub far: f64,
    /// `viewCamera.projectionMatrixInverse`.
    pub projection_matrix_inverse: Matrix4,
    /// `viewCamera.matrixWorld`.
    pub matrix_world: Matrix4,
    /// `viewCamera.isPerspectiveCamera`.
    pub is_perspective: bool,
}

/// `SunLightShadow`'s own state beside `LightShadow`'s: a camera, a shadow
/// matrix and an atlas viewport per cascade, the split depths, and the
/// `( begin, end, fade start )` view depths the receivers read.
#[derive(Clone)]
pub struct SunCascades {
    /// `this._cameras`.
    pub cameras: Vec<OrthographicCamera>,
    /// `this._matrices` — each cascade's shadow matrix, its atlas tile baked
    /// in (`LightShadow._updateMatrix()` with a viewport).
    pub matrices: [Matrix4; CASCADE_COUNT],
    /// `this._cascadeSplits`.
    pub cascade_splits: [f64; CASCADE_COUNT + 1],
    /// `this._cascadeData` — per cascade `( begin, end, fade start, 0 )`
    /// view depths, consumed by the receivers.
    pub cascade_data: [Vector4; CASCADE_COUNT],
    /// `this._viewports` — each cascade's tile of the atlas, in tiles.
    pub viewports: [Vector4; CASCADE_COUNT],
}

impl Default for SunCascades {
    fn default() -> Self {
        Self::new()
    }
}

impl SunCascades {
    /// `new SunLightShadow()`'s cascade half: a default `OrthographicCamera`
    /// (`-1, 1, 1, -1, 0.1, 2000`), an identity matrix and zero vectors per
    /// cascade.
    pub fn new() -> Self {
        Self {
            cameras: (0..CASCADE_COUNT)
                .map(|_| OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 2000.0))
                .collect(),
            matrices: [Matrix4::identity(); CASCADE_COUNT],
            cascade_splits: [0.0; CASCADE_COUNT + 1],
            cascade_data: [Vector4::new(0.0, 0.0, 0.0, 0.0); CASCADE_COUNT],
            viewports: [Vector4::new(0.0, 0.0, 0.0, 0.0); CASCADE_COUNT],
        }
    }

    /// `SunLightShadow.updateMatrices( light, viewCamera )`.
    ///
    /// `shadow_near` / `shadow_far` are `shadow.camera.near` / `.far` (the
    /// caster ceiling's offset and the maximum shadow distance), `map_size`
    /// and `radius` the shadow's, `light_world_position` the light's
    /// `matrixWorld` translation (the sun shines from it towards the origin).
    pub fn update_matrices(
        &mut self,
        shadow_near: f64,
        shadow_far: f64,
        map_size: Vector2,
        radius: f64,
        light_world_position: Vector3,
        view_camera: &SunViewCamera,
    ) {
        // inset the cascade viewports so shadow filtering cannot read across
        // atlas tiles
        let inset_x = 0.25f64.min((radius.ceil() + 1.0) / map_size.x);
        let inset_y = 0.25f64.min((radius.ceil() + 1.0) / map_size.y);

        for (i, viewport) in self.viewports.iter_mut().enumerate() {
            *viewport = Vector4::new(
                i as f64 + inset_x,
                inset_y,
                1.0 - 2.0 * inset_x,
                1.0 - 2.0 * inset_y,
            );
        }

        let resolution_x = map_size.x * (1.0 - 2.0 * inset_x);
        let resolution_y = map_size.y * (1.0 - 2.0 * inset_y);
        let resolution = resolution_x.min(resolution_y);

        let camera_near = view_camera.near;
        let camera_far = (camera_near + 1e-6).max(shadow_far.min(view_camera.far));

        // practical split scheme: the average of uniform and logarithmic splits
        let splits = &mut self.cascade_splits;
        splits[0] = camera_near;
        for (i, split) in splits.iter_mut().enumerate().take(CASCADE_COUNT).skip(1) {
            let amount = i as f64 / CASCADE_COUNT as f64;
            let uniform = camera_near + (camera_far - camera_near) * amount;
            let logarithmic = if camera_near > 0.0 {
                camera_near * (camera_far / camera_near).powf(amount)
            } else {
                uniform
            };
            *split = (uniform + logarithmic) * 0.5;
        }
        splits[CASCADE_COUNT] = camera_far;

        let mut light_direction = light_world_position;
        light_direction.negate().normalize();

        let mut up = Vector3::new(0.0, 1.0, 0.0);
        if up.dot(&light_direction).abs() > 0.99 {
            up = Vector3::new(0.0, 0.0, 1.0);
        }

        let mut light_orientation = Matrix4::identity();
        light_orientation.look_at(&Vector3::ZERO, &light_direction, &up);

        let mut view_to_light = light_orientation;
        view_to_light
            .transpose()
            .multiply(&view_camera.matrix_world);

        // view frustum corners in light space; the rotation preserves
        // distances, so the cascades can be fitted and snapped directly in
        // this space
        let z_near = 0.0;
        let inverse_projection = view_camera.projection_matrix_inverse;

        let mut near_corners = [Vector3::ZERO; 4];
        let mut far_corners = [Vector3::ZERO; 4];
        let mut global_max_z = f64::NEG_INFINITY;

        for i in 0..4 {
            let x = if i == 0 || i == 1 { 1.0 } else { -1.0 };
            let y = if i == 0 || i == 3 { 1.0 } else { -1.0 };

            let mut near_corner = Vector3::new(x, y, z_near);
            near_corner.apply_matrix4(&inverse_projection);

            let mut far_corner = if view_camera.is_perspective {
                let mut c = near_corner;
                c.multiply_scalar(camera_far / camera_near);
                c
            } else {
                Vector3::new(near_corner.x, near_corner.y, -camera_far)
            };

            near_corner.apply_matrix4(&view_to_light);
            far_corner.apply_matrix4(&view_to_light);

            global_max_z = global_max_z.max(near_corner.z).max(far_corner.z);

            near_corners[i] = near_corner;
            far_corners[i] = far_corner;
        }

        // raise the ceiling one shadow range towards the light so casters
        // outside the view frustum still cast into it
        global_max_z += camera_far;

        for i in 0..CASCADE_COUNT {
            // each cascade covers the fade band of the previous one so both
            // can be sampled while blending
            let cascade_near = if i == 0 {
                self.cascade_splits[0]
            } else {
                self.cascade_data[i - 1].z
            };
            let cascade_far = self.cascade_splits[i + 1];
            let fade_start = cascade_far - CASCADE_FADE * (cascade_far - self.cascade_splits[i]);

            self.cascade_data[i] = Vector4::new(
                if i == 0 { -1e10 } else { cascade_near },
                cascade_far,
                fade_start,
                0.0,
            );

            // bounding sphere of the cascade slice for a rotation-stable
            // projection
            let near_alpha = (cascade_near - camera_near) / (camera_far - camera_near);
            let far_alpha = (cascade_far - camera_near) / (camera_far - camera_near);

            let mut cascade_corners = [Vector3::ZERO; 8];
            let mut center = Vector3::ZERO;
            for j in 0..4 {
                cascade_corners[j * 2].lerp_vectors(&near_corners[j], &far_corners[j], near_alpha);
                cascade_corners[j * 2 + 1].lerp_vectors(
                    &near_corners[j],
                    &far_corners[j],
                    far_alpha,
                );
                center.add(&cascade_corners[j * 2]);
                center.add(&cascade_corners[j * 2 + 1]);
            }
            center.multiply_scalar(1.0 / 8.0);

            let mut radius_sq: f64 = 0.0;
            let mut min_z = f64::INFINITY;
            for corner in &cascade_corners {
                radius_sq = radius_sq.max(corner.distance_to_squared(&center));
                min_z = min_z.min(corner.z);
            }

            let mut cascade_radius = radius_sq.sqrt();

            // snap to the texel grid to avoid shimmering when the view camera
            // moves
            if resolution > 1.0 {
                // pad by half a texel so snapping cannot clip a frustum corner
                cascade_radius /= 1.0 - 1.0 / resolution;

                let texel_size_x = 2.0 * cascade_radius / resolution_x;
                let texel_size_y = 2.0 * cascade_radius / resolution_y;

                center.x = (center.x / texel_size_x).round_ties_js() * texel_size_x;
                center.y = (center.y / texel_size_y).round_ties_js() * texel_size_y;
            }

            // place the near plane at the caster ceiling
            center.z = global_max_z + shadow_near;
            center.apply_matrix4(&light_orientation);

            let camera = &mut self.cameras[i];
            camera.object.position = center;
            camera
                .object
                .quaternion
                .set_from_rotation_matrix(&light_orientation);
            camera.object.sync_rotation_from_quaternion();
            camera.left = -cascade_radius;
            camera.right = cascade_radius;
            camera.top = cascade_radius;
            camera.bottom = -cascade_radius;
            camera.near = shadow_near;
            camera.far = global_max_z - min_z + 2.0 * shadow_near;
            camera.coordinate_system = CoordinateSystem::WebGpu;
            camera.update_projection_matrix();
            camera.update_matrix_world();

            self.matrices[i] = shadow_matrix(
                &camera.projection_matrix,
                &camera.matrix_world_inverse,
                Some(self.viewports[i]),
            );
        }
    }
}

/// `Math.round()` on the half-way case: JS rounds `x.5` towards `+∞`
/// (`Math.round( -2.5 ) === -2`), where Rust's `round()` rounds away from
/// zero.
trait RoundTiesJs {
    fn round_ties_js(self) -> f64;
}

impl RoundTiesJs for f64 {
    fn round_ties_js(self) -> f64 {
        (self + 0.5).floor()
    }
}

/// `LightShadow._updateMatrix( shadowCamera, shadowMatrix, frustum, viewport )`
/// under `WebGPUCoordinateSystem`: the bias matrix, scaled and offset into the
/// viewport's tile of the [`FRAME_EXTENTS`] atlas when there is one, times
/// `projectionMatrix * matrixWorldInverse`. The Z row is the identity: the
/// projection already gives `[ 0, 1 ]`.
pub(crate) fn shadow_matrix(
    projection: &Matrix4,
    view: &Matrix4,
    viewport: Option<Vector4>,
) -> Matrix4 {
    let mut proj_screen_matrix = Matrix4::identity();
    proj_screen_matrix.multiply_matrices(projection, view);

    let (scale_x, scale_y, offset_x, offset_y) = match viewport {
        Some(v) => (
            v.z / FRAME_EXTENTS.x,
            v.w / FRAME_EXTENTS.y,
            v.x / FRAME_EXTENTS.x,
            v.y / FRAME_EXTENTS.y,
        ),
        None => (1.0, 1.0, 0.0, 0.0),
    };

    let mut matrix = Matrix4::identity();
    matrix.set(
        0.5 * scale_x,
        0.0,
        0.0,
        0.5 * scale_x + offset_x,
        0.0,
        0.5 * scale_y,
        0.0,
        0.5 * scale_y + offset_y,
        0.0,
        0.0,
        1.0,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
    );
    matrix.multiply(&proj_screen_matrix);
    matrix
}

/// `uniform( 'mat4' ).onRenderUpdate( () => shadow.getMatrix( i ) )`.
pub(crate) fn cascade_matrix(index: usize, cascade: usize) -> NodeRef {
    uniform(
        UniformSource::SunCascadeMatrix(index, cascade),
        Type::Mat4,
        UniformGroup::Render,
        None,
    )
}

/// `uniform( 'vec4' ).onRenderUpdate( () => shadow._cascadeData[ i ] )`.
pub(crate) fn cascade_data(index: usize, cascade: usize) -> NodeRef {
    uniform(
        UniformSource::SunCascadeData(index, cascade),
        Type::Vec4,
        UniformGroup::Render,
        None,
    )
}

/// `SunShadowNode._setupCascades( builder, filterFn )` wrapped as
/// `setupShadow()` wraps it (`Fn( … )().toVar()`), for the light at `index`.
///
/// `shadowPositionWorld` must already have been assigned (the caller pushes
/// `setupShadowPosition()`'s statement). The shadow position, the view depth
/// and the running `shadowValue` are vars declared ahead of the cascade
/// branches, "so nodes shared with the rest of the shader, like the world
/// normal, are not trapped in a branch scope"; the cascades are walked back
/// to front so each fade band blends with the shadow behind it. The filter
/// reads the atlas: its `mapSize` is the whole atlas, which the renderer puts
/// in the light's `ShadowMapSize` uniform.
pub(crate) fn sun_shadow_factor(
    index: usize,
    map: &ShadowFilterMap,
    filter: &ShadowFilter,
    cascades: usize,
    out: &mut Vec<NodeRef>,
) -> NodeRef {
    let shadow_position = to_var(
        None,
        vec4_join(vec![
            shadow_position_world().add(normal_world().mul(shadow_normal_bias(index))),
            float(1.0),
        ]),
    );
    let view_depth = to_var(None, position_view().z().negate());
    let shadow_value = to_var(Some("shadowValue"), float(1.0));
    out.push(shadow_position.clone());
    out.push(view_depth.clone());
    out.push(shadow_value.clone());

    for i in (0..cascades).rev() {
        let matrix = cascade_matrix(index, i);
        let cascade = cascade_data(index, i);

        let cascade_shadow =
            shadow_coord_test(index, map, filter, matrix.mul(shadow_position.clone()));
        let blended = mix(
            cascade_shadow,
            shadow_value.clone(),
            smoothstep(cascade.clone().z(), cascade.clone().y(), view_depth.clone()),
        );
        out.push(if_then(
            view_depth
                .clone()
                .greater_than_equal(cascade.clone().x())
                .and(view_depth.clone().less_than(cascade.y())),
            vec![shadow_value.assign(blended)],
        ));
    }

    let result = to_var(None, mix(float(1.0), shadow_value, shadow_intensity(index)));
    out.push(result.clone());
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Math.round` rounds a half towards `+∞`, so `-2.5` goes to `-2` and
    /// `2.5` to `3`; Rust's `round()` would give `-3` for the first.
    #[test]
    fn rounding_follows_math_round() {
        assert_eq!((-2.5f64).round_ties_js(), -2.0);
        assert_eq!(2.5f64.round_ties_js(), 3.0);
        assert_eq!((-2.6f64).round_ties_js(), -3.0);
        assert_eq!(0.49f64.round_ties_js(), 0.0);
    }

    /// The tile offset is baked bottom-up: cascade one's tile starts half way
    /// across the atlas.
    #[test]
    fn shadow_matrix_bakes_the_tile() {
        let identity = Matrix4::identity();
        let m = shadow_matrix(&identity, &identity, Some(Vector4::new(1.0, 0.0, 1.0, 1.0)));
        let mut p = Vector3::new(-1.0, -1.0, 0.25);
        p.apply_matrix4(&m);
        assert_eq!((p.x, p.y, p.z), (0.5, 0.0, 0.25));
        let mut q = Vector3::new(1.0, 1.0, 0.0);
        q.apply_matrix4(&m);
        assert_eq!((q.x, q.y), (1.0, 1.0));
    }
}
