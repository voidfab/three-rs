//! Port of `three.js/examples/jsm/loaders/materialx/MaterialXHextile.js` —
//! MaterialX's hex tiling, as TSL: [`mx_hextile_coord`] splits a texture
//! coordinate into the three hexagonal tiles around it, each rotated, scaled
//! and offset by a per-tile hash, and [`mx_hextile_compute_blend_weights`]
//! blends the three samples taken there by their luminance and their
//! barycentric weights, so a tiled texture loses its visible repeat.
//!
//! Ported from three.js r187 (5f610f5), MIT; see `LICENSE-three.js`.
//!
//! The node graph is three's, node for node: `element( v, i )` is
//! [`NodeRef::element`], and a JS number where three takes a node is a
//! `float` constant, as three's own conversion makes it.

use crate::nodes::tsl::{dpdx, dpdy, float, fract, mix, step, vec2, vec2_join, vec3, vec3_join};
use crate::nodes::NodeRef;

/// `Math.sqrt( 3 ) * 2`.
const HEXTILE_SQRT3_2: f64 = 3.464_101_615_137_754_4;
const HEXTILE_EPSILON: f64 = 1e-6;
/// `Math.PI / 180`.
const HEXTILE_PI_OVER_180: f64 = std::f64::consts::PI / 180.0;

fn to_radians(degrees: NodeRef) -> NodeRef {
    degrees.mul(HEXTILE_PI_OVER_180)
}

fn mx_hextile_hash(point: NodeRef) -> NodeRef {
    let x = point.element(0);
    let y = point.element(1);
    let p3_base = vec3_join(vec![x.clone(), y, x]);
    let p3_scaled = p3_base.mul(vec3(0.1031, 0.103, 0.0973));
    let p3_fract = fract(p3_scaled);
    let p3_yzx = vec3_join(vec![
        p3_fract.element(1),
        p3_fract.element(2),
        p3_fract.element(0),
    ]);
    let p3_offset = p3_yzx.add(33.33);
    let p3 = p3_fract.add(p3_fract.dot(p3_offset));
    let lhs = vec2_join(vec![p3.element(0), p3.element(0)])
        .add(vec2_join(vec![p3.element(1), p3.element(2)]));
    let rhs = vec2_join(vec![p3.element(2), p3.element(1)]);
    fract(lhs.mul(rhs))
}

fn mx_schlick_gain(x: NodeRef, r: NodeRef) -> NodeRef {
    let rr = r.clamp(0.001, 0.999);
    let a = float(1.0)
        .div(rr)
        .sub(2.0)
        .mul(float(1.0).sub(float(2.0).mul(x.clone())));
    let low = x.div(a.add(1.0));
    let high = a.sub(x.clone()).div(a.sub(1.0));
    mix(low, high, step(0.5, x))
}

fn normalize_blend_weights(weights: NodeRef) -> NodeRef {
    let wx = weights.element(0);
    let wy = weights.element(1);
    let wz = weights.element(2);
    let sum = wx.add(wy).add(wz);
    weights.div(sum)
}

fn mx_rotate_2d(point: NodeRef, sine: NodeRef, cosine: NodeRef) -> NodeRef {
    vec2_join(vec![
        cosine.mul(point.element(0)).sub(sine.mul(point.element(1))),
        sine.mul(point.element(0)).add(cosine.mul(point.element(1))),
    ])
}

fn to_tile_center(tile_id: NodeRef) -> NodeRef {
    let scaled = tile_id.div(HEXTILE_SQRT3_2);
    let sx = scaled.element(0);
    let sy = scaled.element(1);
    vec2_join(vec![
        sx.add(float(0.5).mul(sy.clone())),
        float(0.866_025_4).mul(sy),
    ])
}

/// `mxHextileComputeBlendWeights( luminanceWeights, tileWeights, falloff )`:
/// the three tiles' weights, sharpened by `pow( w, 7 )`, scaled by the
/// samples' luminance and, unless `falloff` is `0.5`, pushed through a
/// Schlick gain.
pub fn mx_hextile_compute_blend_weights(
    luminance_weights: NodeRef,
    tile_weights: NodeRef,
    falloff: impl Into<NodeRef>,
) -> NodeRef {
    let falloff = falloff.into();
    let weighted = luminance_weights.mul(tile_weights.pow(vec3(7.0, 7.0, 7.0)));
    let normalized = normalize_blend_weights(weighted);
    let gained = vec3_join(vec![
        mx_schlick_gain(normalized.element(0), falloff.clone()),
        mx_schlick_gain(normalized.element(1), falloff.clone()),
        mx_schlick_gain(normalized.element(2), falloff.clone()),
    ]);
    let gained_normalized = normalize_blend_weights(gained);
    let apply_falloff = step(HEXTILE_EPSILON, falloff.sub(0.5).abs());
    mix(normalized, gained_normalized, apply_falloff)
}

/// What `mxHextileCoord()` returns: the coordinate in each of the three
/// tiles, its screen-space derivatives there, and the tiles' barycentric
/// weights.
#[derive(Clone)]
pub struct HextileCoord {
    /// `coords[ i ]`, the `vec2` to sample tile `i` at.
    pub coords: [NodeRef; 3],
    /// `ddx[ i ]`, `dFdx( coord )` rotated and scaled as tile `i` is.
    pub ddx: [NodeRef; 3],
    /// `ddy[ i ]`, `dFdy( coord )` the same way.
    pub ddy: [NodeRef; 3],
    /// `weights`, a `vec3`.
    pub weights: NodeRef,
}

/// `mxHextileCoord( coord, rotation, rotationRange, scale, scaleRange,
/// offset, offsetRange )`. `rotation`, `scale` and `offset` are the 0–1
/// amounts of randomness; the ranges are `vec2`s (degrees for the rotation).
pub fn mx_hextile_coord(
    coord: NodeRef,
    rotation: impl Into<NodeRef>,
    rotation_range: NodeRef,
    scale: impl Into<NodeRef>,
    scale_range: NodeRef,
    offset: impl Into<NodeRef>,
    offset_range: NodeRef,
) -> HextileCoord {
    let (rotation, scale, offset) = (rotation.into(), scale.into(), offset.into());

    let st = coord.mul(HEXTILE_SQRT3_2);
    let st_skewed = vec2_join(vec![
        st.element(0).add(float(-0.577_350_27).mul(st.element(1))),
        float(1.154_700_54).mul(st.element(1)),
    ]);
    let st_frac = fract(st_skewed.clone());
    let tx = st_frac.element(0);
    let ty = st_frac.element(1);
    let tz = float(1.0).sub(tx.clone()).sub(ty.clone());
    let s = step(0.0, float(0.0).sub(tz.clone()));
    let s2 = float(2.0).mul(s.clone()).sub(1.0);
    let w1 = float(0.0).sub(tz).mul(s2.clone());
    let w2 = s.sub(ty.mul(s2.clone()));
    let w3 = s.sub(tx.mul(s2));
    let base_id = st_skewed.floor();
    let one_minus_s = float(1.0).sub(s.clone());
    let id1 = base_id.add(vec2_join(vec![s.clone(), s.clone()]));
    let id2 = base_id.add(vec2_join(vec![s.clone(), one_minus_s.clone()]));
    let id3 = base_id.add(vec2_join(vec![one_minus_s, s]));

    let ctr1 = to_tile_center(id1.clone());
    let ctr2 = to_tile_center(id2.clone());
    let ctr3 = to_tile_center(id3.clone());

    let seed_offset = vec2(0.12345, 0.12345);
    let rand1 = mx_hextile_hash(id1.add(seed_offset.clone()));
    let rand2 = mx_hextile_hash(id2.add(seed_offset.clone()));
    let rand3 = mx_hextile_hash(id3.add(seed_offset));

    let rr = vec2_join(vec![
        to_radians(rotation_range.element(0)),
        to_radians(rotation_range.element(1)),
    ]);
    let rr_min = rr.element(0);
    let rr_max = rr.element(1);
    let rand_x = vec3_join(vec![rand1.element(0), rand2.element(0), rand3.element(0)]);
    let splat3 = |v: &NodeRef| vec3_join(vec![v.clone(), v.clone(), v.clone()]);
    let splat2 = |v: &NodeRef| vec2_join(vec![v.clone(), v.clone()]);
    let rotations = mix(splat3(&rr_min), splat3(&rr_max), rand_x.mul(rotation));
    let rand_y = vec3_join(vec![rand1.element(1), rand2.element(1), rand3.element(1)]);
    let scale_min = scale_range.element(0);
    let scale_max = scale_range.element(1);
    let random_scale = mix(splat3(&scale_min), splat3(&scale_max), rand_y);
    let scales = mix(vec3(1.0, 1.0, 1.0), random_scale, scale);
    let offset_min = offset_range.element(0);
    let offset_max = offset_range.element(1);
    let offset1 = mix(
        splat2(&offset_min),
        splat2(&offset_max),
        rand1.mul(offset.clone()),
    );
    let offset2 = mix(
        splat2(&offset_min),
        splat2(&offset_max),
        rand2.mul(offset.clone()),
    );
    let offset3 = mix(splat2(&offset_min), splat2(&offset_max), rand3.mul(offset));

    let sample_coord = |center: NodeRef,
                        random_offset: NodeRef,
                        rotation_value: NodeRef,
                        sample_scale: NodeRef| {
        let delta = coord.sub(center.clone());
        let rotated = mx_rotate_2d(delta, rotation_value.sin(), rotation_value.cos());
        let safe_scale = sample_scale.max(HEXTILE_EPSILON);
        rotated
            .div(splat2(&safe_scale))
            .add(center)
            .add(random_offset)
    };

    let sample_derivative =
        |derivative: NodeRef, rotation_value: NodeRef, sample_scale: NodeRef| {
            let rotated = mx_rotate_2d(derivative, rotation_value.sin(), rotation_value.cos());
            let safe_scale = sample_scale.max(HEXTILE_EPSILON);
            rotated.div(splat2(&safe_scale))
        };

    let ddx = dpdx(coord.clone());
    let ddy = dpdy(coord.clone());

    let r = |i: usize| rotations.element(i);
    let k = |i: usize| scales.element(i);

    HextileCoord {
        coords: [
            sample_coord(ctr1, offset1, r(0), k(0)),
            sample_coord(ctr2, offset2, r(1), k(1)),
            sample_coord(ctr3, offset3, r(2), k(2)),
        ],
        ddx: [
            sample_derivative(ddx.clone(), r(0), k(0)),
            sample_derivative(ddx.clone(), r(1), k(1)),
            sample_derivative(ddx, r(2), k(2)),
        ],
        ddy: [
            sample_derivative(ddy.clone(), r(0), k(0)),
            sample_derivative(ddy.clone(), r(1), k(1)),
            sample_derivative(ddy, r(2), k(2)),
        ],
        weights: vec3_join(vec![w1, w2, w3]),
    }
}
