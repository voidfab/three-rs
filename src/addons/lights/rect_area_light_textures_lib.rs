//! Port of `three.js/examples/jsm/lights/RectAreaLightTexturesLib.js`.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! The LTC BRDF tables of "Real-Time Polygonal-Light Shading with Linearly
//! Transformed Cosines" (Eric Heitz, Jonathan Dupuy, Stephen Hill and David
//! Neubelt), as three ships them from `selfshadow/ltc_code`'s
//! `fit/results/ltc.js`: `LTC_MAT_1` and `LTC_MAT_2`, 64 x 64 RGBA texels
//! each. They are kept here as the little-endian `Float32Array`s three builds
//! from those arrays (`ltc_mat_1.f32`, `ltc_mat_2.f32`, 65536 bytes each, the
//! JS literals rounded to `f32` as `new Float32Array( LTC_MAT_1 )` rounds
//! them). The tables are under `selfshadow/ltc_code`'s BSD-style licence,
//! carried in THIRD_PARTY_NOTICES.md.

use crate::extras::data_utils::to_half_float;
use crate::lights::RectAreaLtc;
use crate::textures::{MinFilter, Texture, TextureFilter};

const LTC_MAT_1: &[u8] = include_bytes!("ltc_mat_1.f32");
const LTC_MAT_2: &[u8] = include_bytes!("ltc_mat_2.f32");

/// `RectAreaLightTexturesLib` after `init()`: the four textures three builds.
#[derive(Clone, Debug)]
pub struct RectAreaLightTexturesLib {
    /// `LTC_HALF_1` — `LTC_MAT_1` through `DataUtils.toHalfFloat()`.
    pub ltc_half_1: Texture,
    /// `LTC_HALF_2`.
    pub ltc_half_2: Texture,
    /// `LTC_FLOAT_1`.
    pub ltc_float_1: Texture,
    /// `LTC_FLOAT_2`.
    pub ltc_float_2: Texture,
}

/// The `f32`s of one table, in the `Float32Array`'s order.
fn floats(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect()
}

/// `new DataTexture( data, 64, 64, RGBAFormat, type, UVMapping,
/// ClampToEdgeWrapping, ClampToEdgeWrapping, LinearFilter, NearestFilter, 1
/// )`: magnified linearly, minified to the nearest texel, no mipmaps.
fn ltc_texture(texture: Texture) -> Texture {
    texture.set_mag_filter(TextureFilter::Linear);
    texture.set_min_filter(MinFilter::Nearest);
    texture.set_needs_update();
    texture
}

impl RectAreaLightTexturesLib {
    /// `RectAreaLightTexturesLib.init()`.
    pub fn init() -> Self {
        let float_1 = floats(LTC_MAT_1);
        let float_2 = floats(LTC_MAT_2);
        let half = |data: &[f32]| -> Vec<u16> {
            data.iter().map(|&x| to_half_float(f64::from(x))).collect()
        };
        Self {
            ltc_half_1: ltc_texture(Texture::data_rgba16float(64, 64, &half(&float_1))),
            ltc_half_2: ltc_texture(Texture::data_rgba16float(64, 64, &half(&float_2))),
            ltc_float_1: ltc_texture(Texture::data_rgba32float(64, 64, &float_1)),
            ltc_float_2: ltc_texture(Texture::data_rgba32float(64, 64, &float_2)),
        }
    }

    /// The pair `RectAreaLightNode.setLTC( lib )` hands its lights: the float
    /// textures (see [`RectAreaLtc`]).
    pub fn ltc(&self) -> RectAreaLtc {
        RectAreaLtc {
            ltc_1: self.ltc_float_1.clone(),
            ltc_2: self.ltc_float_2.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tables are three's arrays to the bit: 16384 floats each, and the
    /// first texels of each as the JS literals read (`LTC_MAT_1` opens `1, 0,
    /// 0, 2e-05`, `LTC_MAT_2` opens `1, 0, 0, 0, 1, 7.91421e-31`).
    #[test]
    fn the_tables_are_threes() {
        let one = floats(LTC_MAT_1);
        let two = floats(LTC_MAT_2);
        assert_eq!((one.len(), two.len()), (16384, 16384));
        assert_eq!(&one[..4], &[1.0, 0.0, 0.0, 2e-05_f32]);
        assert_eq!(&two[..6], &[1.0, 0.0, 0.0, 0.0, 1.0, 7.91421e-31_f32]);
    }
}
