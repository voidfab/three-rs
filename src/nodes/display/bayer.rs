//! Port of `bayerDither` from `three.js/examples/jsm/tsl/math/Bayer.js`.
//!
//! It is a `tsl/math` addon, not a `tsl/display` one, but its only use is as
//! a display effect (`webgpu_postprocessing_retro` dithers before it
//! posterizes), so it lives with them.
//!
//! `bayer16( uv )`, the same file's 16×16 Bayer-matrix texture lookup, is
//! here too: `VolumeNodeMaterial.offsetNode` dithers the ray-march start with
//! it (`webgpu_volume_caustics`). Ported from three.js r187 (5f610f5), MIT;
//! see LICENSE-three.js. `bayer16.png` is the PNG three embeds as a data URL.

use crate::nodes::tsl::{float, int, mod_float, screen_size, screen_uv, texture_load, vec3_join};
use crate::nodes::{NodeRef, Type};
use crate::textures::Texture;

/// The PNG `Bayer.js` embeds as `bayer16Base64`: 256×256 8-bit RGB, the
/// 16×16 Bayer matrix (levels 0 to 255, grey) tiled sixteen times each way.
const BAYER16_PNG: &[u8] = include_bytes!("bayer16.png");

/// `bayer16Texture`: three's module-level texture, made on the first call.
///
/// Three loads it through `ImageBitmapLoader` with `imageOrientation:
/// 'flipY'` and then sets `texture.flipY = false`, so the bitmap is turned
/// upside down when it is decoded and uploaded as it is: the GPU's row `r`
/// is the PNG's row `255 - r`. The port flips the rows on the CPU. The rest
/// is `new Texture()`'s defaults (`rgba8unorm`, no colour space); the
/// lookup is a `textureLoad`, so the filters never apply.
fn bayer16_texture() -> Texture {
    thread_local! {
        static TEXTURE: std::cell::OnceCell<Texture> = const { std::cell::OnceCell::new() };
    }
    TEXTURE.with(|cell| {
        cell.get_or_init(|| {
            let image = crate::loaders::texture_loader::decode_png(
                std::path::Path::new("bayer16.png"),
                BAYER16_PNG,
            )
            .expect("three-rs: the embedded bayer16 PNG decodes");
            let row = image.width as usize * 4;
            let flipped: Vec<u8> = image
                .data
                .chunks_exact(row)
                .rev()
                .flatten()
                .copied()
                .collect();
            let texture = Texture::new(image.width, image.height, Some(flipped));
            texture.set_flip_y(false);
            texture
        })
        .clone()
    })
}

/// `bayer16( uv )` — `textureLoad( bayer16Texture, ivec2( uv ).mod( int( 16 )
/// ) )`: the Bayer matrix's texel under `uv` (a pixel coordinate), as a
/// `vec4` whose three colour channels are the level over 255 and whose alpha
/// is 1. `bayer16( screenCoordinate )` is a per-pixel threshold in `[ 0, 1 )`
/// for ordered dithering.
pub fn bayer16(uv: impl Into<NodeRef>) -> NodeRef {
    let coord = uv.into().to(Type::IVec2).modulo(int(16));
    texture_load(&bayer16_texture(), coord)
}

/// `bayerDither( color, steps = 32 )` — `color.rgb` plus a structured offset
/// in `[ -0.5, 0.5 ) / steps` from a 4×4 pattern over the screen's pixels,
/// to be quantised by [`posterize`](crate::nodes::tsl::posterize) with the
/// same `steps`:
///
/// `( mod( floor( x + 1 ) · floor( y + 1 ) · 17, 16 ) / 16 - 0.5 ) / steps`,
/// with `x` and `y` the pixel's coordinates `mod 4`.
///
/// Three's comment calls the pattern a "simplified Bayer matrix
/// approximation"; it is ported as written. A `vec3`.
pub fn bayer_dither(color: impl Into<NodeRef>, steps: impl Into<NodeRef>) -> NodeRef {
    let (color, steps) = (color.into(), steps.into());

    let screen_pos = screen_uv().mul(screen_size());
    let x = mod_float(screen_pos.x().floor(), float(4.0));
    let y = mod_float(screen_pos.y().floor(), float(4.0));

    // Simplified Bayer matrix approximation
    let bayer = mod_float(
        x.add(1.0).floor().mul(y.add(1.0).floor()).mul(17.0),
        float(16.0),
    )
    .div(16.0)
    .sub(0.5);

    // Apply dither offset before quantization
    let dither_offset = bayer.div(steps);

    vec3_join(vec![
        color.x().add(dither_offset.clone()),
        color.y().add(dither_offset.clone()),
        color.z().add(dither_offset),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The texture three uploads: 256×256 RGBA, every 16×16 tile the same
    /// Bayer matrix holding each level 0..=255 once, grey with alpha 255,
    /// and the PNG's rows reversed (`imageOrientation: 'flipY'` with
    /// `flipY = false`): the PNG's first row, `0 128 32 160 …`, is the
    /// GPU's row 255, so tile row 15.
    #[test]
    fn bayer16_texture_is_the_flipped_tiled_matrix() {
        let texture = bayer16_texture();
        let inner = texture.borrow();
        assert_eq!((inner.width, inner.height), (256, 256));
        assert!(!inner.flip_y);
        let data = inner.data.as_ref().expect("bayer16 carries its texels");
        assert_eq!(data.len(), 256 * 256 * 4);
        let level = |x: usize, y: usize| {
            let i = (y * 256 + x) * 4;
            assert_eq!(data[i], data[i + 1]);
            assert_eq!(data[i], data[i + 2]);
            assert_eq!(data[i + 3], 255);
            data[i]
        };

        let mut seen = [false; 256];
        for y in 0..16 {
            for x in 0..16 {
                seen[usize::from(level(x, y))] = true;
            }
        }
        assert!(seen.iter().all(|&s| s), "one tile holds every level");

        for (x, y) in [(3, 5), (15, 0), (7, 12)] {
            assert_eq!(level(x, y), level(x + 16 * 7, y + 16 * 11));
        }

        let first_png_row: Vec<u8> = (0..4).map(|x| level(x, 255)).collect();
        assert_eq!(first_png_row, [0, 128, 32, 160]);
        assert_eq!(level(0, 15), 0);
    }

    /// `bayer16( uv )` is one `textureLoad` of the shared texture: two calls
    /// read the same texture, not two copies.
    #[test]
    fn bayer16_shares_one_texture() {
        assert_eq!(bayer16_texture().id(), bayer16_texture().id());
        assert_eq!(bayer16(crate::nodes::tsl::vec2(1.0, 2.0)).ty(), Type::Vec4);
    }
}
