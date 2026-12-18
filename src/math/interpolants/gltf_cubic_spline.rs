//! Port of `GLTFCubicSplineInterpolant` and
//! `GLTFCubicSplineQuaternionInterpolant` from
//! `three.js/examples/jsm/loaders/GLTFLoader.js` (r187): glTF's
//! `CUBICSPLINE` sampler, a cubic Hermite spline whose tangents the file
//! stores beside every keyframe.
//!
//! A `CUBICSPLINE` keyframe carries three values per component, laid out as
//! `[ inTangent_1, splineVertex_1, outTangent_1, inTangent_2, splineVertex_2, … ]`,
//! so the track's value size is three times the property's and the
//! interpolant's `sampleSize` is a third of it.

use crate::math::interpolant::{Interpolant, InterpolantData, Interpolation};
use crate::math::Quaternion;

/// `GLTFCubicSplineInterpolant`, and with `normalize` set
/// `GLTFCubicSplineQuaternionInterpolant` (the result read as a quaternion and
/// normalized).
#[derive(Clone, Copy, Debug, Default)]
pub struct GltfCubicSplineInterpolation {
    /// `GLTFCubicSplineQuaternionInterpolant`: normalize the result.
    pub normalize: bool,
}

/// `GLTFCubicSplineInterpolant` / `GLTFCubicSplineQuaternionInterpolant`.
pub type GltfCubicSplineInterpolant = Interpolant<GltfCubicSplineInterpolation>;

/// `new GLTFCubicSplineInterpolant( parameterPositions, sampleValues, sampleSize, resultBuffer )`,
/// or the quaternion one when `quaternion` is set. `sample_size` is the
/// property's size (a third of the track's value size).
pub fn gltf_cubic_spline_interpolant(
    parameter_positions: Vec<f64>,
    sample_values: Vec<f64>,
    sample_size: usize,
    result_buffer: Option<Vec<f64>>,
    quaternion: bool,
) -> GltfCubicSplineInterpolant {
    Interpolant::new(
        parameter_positions,
        sample_values,
        sample_size,
        result_buffer,
        GltfCubicSplineInterpolation {
            normalize: quaternion,
        },
    )
}

impl Interpolation for GltfCubicSplineInterpolation {
    /// `copySampleValue_( index )`: the spline vertex, the middle third of
    /// the keyframe.
    fn copy_sample_value(&mut self, data: &mut InterpolantData, index: usize) {
        let value_size = data.value_size;
        let offset = index * value_size * 3 + value_size;

        for i in 0..value_size {
            data.result_buffer[i] = data.sample_values[offset + i];
        }
    }

    fn interpolate(&mut self, data: &mut InterpolantData, i1: usize, t0: f64, t: f64, t1: f64) {
        let stride = data.value_size;

        let stride2 = stride * 2;
        let stride3 = stride * 3;

        let td = t1 - t0;

        let p = (t - t0) / td;
        let pp = p * p;
        let ppp = pp * p;

        let offset1 = i1 * stride3;
        let offset0 = offset1 - stride3;

        let s2 = -2.0 * ppp + 3.0 * pp;
        let s3 = ppp - pp;
        let s0 = 1.0 - s2;
        let s1 = s3 - pp + p;

        let values = &data.sample_values;

        // Layout of keyframe output values for CUBICSPLINE animations:
        //   [ inTangent_1, splineVertex_1, outTangent_1, inTangent_2, splineVertex_2, ... ]
        for i in 0..stride {
            let p0 = values[offset0 + i + stride]; // splineVertex_k
            let m0 = values[offset0 + i + stride2] * td; // outTangent_k * (t_k+1 - t_k)
            let p1 = values[offset1 + i + stride]; // splineVertex_k+1
            let m1 = values[offset1 + i] * td; // inTangent_k+1 * (t_k+1 - t_k)

            data.result_buffer[i] = s0 * p0 + s1 * m0 + s2 * p1 + s3 * m1;
        }

        if self.normalize {
            // `_quaternion.fromArray( result ).normalize().toArray( result );`
            let mut q = Quaternion::default();
            q.from_array(&data.result_buffer, 0);
            q.normalize();
            data.result_buffer[..4].copy_from_slice(&q.to_array());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two keys, `p0 = 0, m0 = 1` at t = 0 and `p1 = 1, m1 = 0` at t = 2: the
    /// Hermite basis at the interval's middle, and the vertices at the keys
    /// and beyond them.
    #[test]
    fn hermite_between_keys_and_vertices_outside() {
        let mut interpolant = gltf_cubic_spline_interpolant(
            vec![0.0, 2.0],
            vec![9.0, 0.0, 1.0, 0.0, 1.0, 9.0],
            1,
            None,
            false,
        );
        // p = 0.5, td = 2: s0 = 0.5, s1 = 0.125, s2 = 0.5, s3 = -0.125.
        let expected = 0.5 * 0.0 + 0.125 * (1.0 * 2.0) + 0.5 * 1.0 + -0.125 * (0.0 * 2.0);
        assert!((interpolant.evaluate(1.0)[0] - expected).abs() < 1e-12);
        assert_eq!(interpolant.evaluate(-1.0)[0], 0.0);
        assert_eq!(interpolant.evaluate(3.0)[0], 1.0);
    }

    #[test]
    fn the_quaternion_one_normalizes() {
        let key = |w: f64| [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, w, 0.0, 0.0, 0.0, 0.0];
        let mut values = key(2.0).to_vec();
        values.extend(key(2.0));
        let mut interpolant = gltf_cubic_spline_interpolant(vec![0.0, 1.0], values, 4, None, true);
        assert_eq!(interpolant.evaluate(0.5), &[0.0, 0.0, 0.0, 1.0]);
    }
}
