//! Port of `three.js/examples/jsm/loaders/SPLATLoader.js`: the fixed-width
//! `.splat` format, one 32-byte row per splat, as the geometry
//! `GaussianSplat` draws.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! A row is the centre (three `f32`), the scale (three `f32`), the colour
//! (four bytes, alpha last) and the rotation as four bytes in `w, x, y, z`
//! order, each `( byte - 128 ) / 128`.

use std::path::Path;

use crate::addons::gaussian_splat_utils::{create_gaussian_splat_geometry, write_covariance};
use crate::core::{BufferGeometry, TypedArray};
use crate::Error;

const ROW_SIZE_BYTES: usize = 32;

/// `new SPLATLoader()`.
#[derive(Debug, Default, Clone, Copy)]
pub struct SplatLoader;

impl SplatLoader {
    /// `new SPLATLoader()`.
    pub fn new() -> Self {
        Self
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load<P: AsRef<Path>>(&self, path: P) -> Result<BufferGeometry, Error> {
        let bytes = crate::io::read(path.as_ref())?;
        self.parse(&bytes)
    }

    /// `loader.parse( buffer )`.
    pub fn parse(&self, buffer: &[u8]) -> Result<BufferGeometry, Error> {
        if !buffer.len().is_multiple_of(ROW_SIZE_BYTES) {
            return Err(Error::Splat {
                loader: "SPLATLoader",
                reason: "Invalid .splat byte length.".to_owned(),
            });
        }
        let count = buffer.len() / ROW_SIZE_BYTES;
        let mut centers = vec![0f32; count * 3];
        let mut covariances = vec![0f32; count * 6];
        let mut colors = vec![0u8; count * 4];
        let f32_at = |offset: usize| {
            f32::from_le_bytes([
                buffer[offset],
                buffer[offset + 1],
                buffer[offset + 2],
                buffer[offset + 3],
            ])
        };
        for (i, row) in buffer.chunks_exact(ROW_SIZE_BYTES).enumerate() {
            let base = i * ROW_SIZE_BYTES;
            let i3 = i * 3;
            let i4 = i * 4;
            centers[i3] = f32_at(base);
            centers[i3 + 1] = f32_at(base + 4);
            centers[i3 + 2] = f32_at(base + 8);
            let sx = f64::from(f32_at(base + 12));
            let sy = f64::from(f32_at(base + 16));
            let sz = f64::from(f32_at(base + 20));
            colors[i4..i4 + 4].copy_from_slice(&row[24..28]);
            // Standard .splat stores quaternion bytes as w, x, y, z.
            let q = |b: u8| (f64::from(b) - 128.0) / 128.0;
            let (qw, qx, qy, qz) = (q(row[28]), q(row[29]), q(row[30]), q(row[31]));
            write_covariance(&mut covariances, i * 6, sx, sy, sz, qx, qy, qz, qw);
        }
        create_gaussian_splat_geometry(
            centers,
            covariances,
            TypedArray::U8(colors),
            [None, None, None],
        )
        .map_err(|error| Error::Splat {
            loader: "SPLATLoader",
            reason: error.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_row_is_one_splat() {
        let mut row = Vec::new();
        for v in [1.0f32, 2.0, 3.0, 2.0, 1.0, 0.5] {
            row.extend_from_slice(&v.to_le_bytes());
        }
        row.extend_from_slice(&[10, 20, 30, 40, 255, 128, 128, 128]);
        let geometry = SplatLoader::new().parse(&row).unwrap();
        assert_eq!(
            *geometry.get_attribute("position").unwrap().array(),
            vec![1.0, 2.0, 3.0]
        );
        let c = geometry.get_attribute("covariance").unwrap();
        assert_eq!(*c.array(), vec![4.0, 0.0, 0.0, 1.0, 0.0, 0.25]);
        let color = geometry.get_attribute("color").unwrap();
        assert_eq!(color.kind(), crate::core::ArrayKind::U8);
        assert!(color.normalized);
        let err = SplatLoader::new().parse(&row[..31]).unwrap_err();
        assert_eq!(
            err.to_string(),
            "THREE.SPLATLoader: Invalid .splat byte length."
        );
    }
}
