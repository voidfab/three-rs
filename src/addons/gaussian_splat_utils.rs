//! Port of `three.js/examples/jsm/utils/GaussianSplatUtils.js`: the shared
//! half of the splat loaders and `GaussianSplat` — the covariance of a scaled,
//! rotated Gaussian, the colour bytes of a degree-0 spherical harmonic, and the
//! geometry the loaders hand over (`position`, `covariance`, `color` and up to
//! three packed spherical-harmonics bands).
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Higher-order spherical harmonics travel as packed `Uint32Array` words, four
//! clamped-byte coefficients per word (`( value - 128 ) / 128`), so a band of
//! degree `d` is [`SH_BAND_WORDS`]`[ d ]` words per splat for
//! [`SH_BAND_COMPONENTS`]`[ d ]` coefficients, with the tail of the last word
//! left at the neutral `0x80`.

use crate::core::{ArrayKind, BufferAttribute, BufferGeometry, TypedArray};
use crate::math::{Matrix3, Matrix4, Quaternion, Vector3};

/// `SH_C0`: the degree-0 spherical-harmonic basis constant, `1 / ( 2 sqrt( pi ) )`.
pub const SH_C0: f64 = 0.282_094_791_773_878_1;

/// `SH_BAND_COMPONENTS`: coefficients per splat in bands 0 to 3 (three
/// colour channels times 3, 5 and 7 basis functions).
pub const SH_BAND_COMPONENTS: [usize; 4] = [0, 9, 15, 21];

/// `SH_BAND_WORDS`: packed `u32` words per splat in bands 0 to 3, four
/// clamped-byte coefficients per word.
pub const SH_BAND_WORDS: [usize; 4] = [0, 3, 4, 6];

/// `sigmoid( value )`.
pub fn sigmoid(value: f64) -> f64 {
    1.0 / (1.0 + (-value).exp())
}

/// A `Uint8ClampedArray` store: NaN is 0, anything else clamps to
/// `0..=255` and rounds half to even.
pub(crate) fn clamped_byte(value: f64) -> u8 {
    if value.is_nan() {
        0
    } else {
        value.clamp(0.0, 255.0).round_ties_even() as u8
    }
}

/// `writeColorBytes( target, offset, r, g, b, a )` into a
/// `Uint8ClampedArray`.
pub fn write_color_bytes(target: &mut [u8], offset: usize, r: f64, g: f64, b: f64, a: f64) {
    target[offset] = clamped_byte(r);
    target[offset + 1] = clamped_byte(g);
    target[offset + 2] = clamped_byte(b);
    target[offset + 3] = clamped_byte(a);
}

/// `sh0ToLinear( coefficient )`: `coefficient * SH_C0 + 0.5`.
pub fn sh0_to_linear(coefficient: f64) -> f64 {
    coefficient * SH_C0 + 0.5
}

/// `linearToSH0( color )`: the inverse of [`sh0_to_linear`].
pub fn linear_to_sh0(color: f64) -> f64 {
    (color - 0.5) / SH_C0
}

/// `writeColorBytesFromSH0( target, offset, r, g, b, a )`: three degree-0
/// coefficients and an opacity in `0..=1` as colour bytes.
pub fn write_color_bytes_from_sh0(
    target: &mut [u8],
    offset: usize,
    r: f64,
    g: f64,
    b: f64,
    a: f64,
) {
    write_color_bytes(
        target,
        offset,
        sh0_to_linear(r) * 255.0,
        sh0_to_linear(g) * 255.0,
        sh0_to_linear(b) * 255.0,
        a * 255.0,
    );
}

/// `writeCovariance( target, offset, sx, sy, sz, qx, qy, qz, qw )`: the upper
/// triangle of `M Mᵀ` for `M` the rotation (normalised first) times the
/// scale, as `[ c00, c01, c02, c11, c12, c22 ]`. Three computes it in doubles
/// through `Matrix4.compose()` and `Matrix3.multiply()` and stores it in a
/// `Float32Array`; so does this.
#[allow(clippy::too_many_arguments)]
pub fn write_covariance(
    target: &mut [f32],
    offset: usize,
    sx: f64,
    sy: f64,
    sz: f64,
    qx: f64,
    qy: f64,
    qz: f64,
    qw: f64,
) {
    let mut quaternion = Quaternion::new(qx, qy, qz, qw);
    quaternion.normalize();
    let mut rotation_scale = Matrix4::identity();
    rotation_scale.compose(&Vector3::ZERO, &quaternion, &Vector3::new(sx, sy, sz));

    let mut covariance = Matrix3::identity();
    covariance.set_from_matrix4(&rotation_scale);
    let mut transpose = covariance;
    transpose.transpose();
    covariance.multiply(&transpose);

    let e = &covariance.elements;
    target[offset] = e[0] as f32;
    target[offset + 1] = e[3] as f32;
    target[offset + 2] = e[6] as f32;
    target[offset + 3] = e[4] as f32;
    target[offset + 4] = e[7] as f32;
    target[offset + 5] = e[8] as f32;
}

/// `createPackedSphericalHarmonicsBand( count, degree )`: `count` splats'
/// worth of words for one band, every byte at the neutral 128. Three hands
/// back the words and a `Uint8ClampedArray` view of the same buffer; the
/// port hands back the bytes, little-endian, and [`pack_words`] makes the
/// words of them.
pub fn create_packed_spherical_harmonics_band(count: usize, degree: usize) -> Vec<u8> {
    vec![0x80; count * SH_BAND_WORDS[degree] * 4]
}

/// The `Uint32Array` over a band's bytes (the platform's byte order, which
/// is little-endian on every target three-rs builds for).
pub fn pack_words(bytes: &[u8]) -> Vec<u32> {
    bytes
        .chunks_exact(4)
        .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
        .collect()
}

/// Why [`create_gaussian_splat_geometry`] or
/// [`spherical_harmonics_degree`] refused a band: three's own messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SplatGeometryError {
    /// `sphericalHarmonics<d> must use packed uint32 words.`
    NotPacked(usize),
    /// `Invalid sphericalHarmonics<d> packed length.`
    PackedLength(usize),
    /// `Invalid sphericalHarmonics<d> itemSize.`
    ItemSize(usize),
    /// `Spherical harmonics attributes must be contiguous.`
    NotContiguous,
    /// `Spherical harmonics attribute counts must match position.`
    CountMismatch,
}

impl std::fmt::Display for SplatGeometryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotPacked(d) => write!(f, "sphericalHarmonics{d} must use packed uint32 words."),
            Self::PackedLength(d) => write!(f, "Invalid sphericalHarmonics{d} packed length."),
            Self::ItemSize(d) => write!(f, "Invalid sphericalHarmonics{d} itemSize."),
            Self::NotContiguous => {
                write!(f, "Spherical harmonics attributes must be contiguous.")
            }
            Self::CountMismatch => write!(
                f,
                "Spherical harmonics attribute counts must match position."
            ),
        }
    }
}

impl std::error::Error for SplatGeometryError {}

/// `getSphericalHarmonicsDegree( geometry )`: how many contiguous packed
/// bands from `sphericalHarmonics1` up the geometry has, each checked for
/// its item size, its `Uint32Array` and its count against `position`.
pub fn spherical_harmonics_degree(geometry: &BufferGeometry) -> Result<usize, SplatGeometryError> {
    let mut degree = 0;
    for (i, &words) in SH_BAND_WORDS.iter().enumerate().skip(1) {
        let Some(attribute) = geometry.get_attribute(&format!("sphericalHarmonics{i}")) else {
            break;
        };
        if attribute.item_size != words {
            return Err(SplatGeometryError::ItemSize(i));
        }
        if attribute.kind() != ArrayKind::U32 {
            return Err(SplatGeometryError::NotPacked(i));
        }
        degree = i;
    }
    for i in degree + 1..=3 {
        if geometry
            .get_attribute(&format!("sphericalHarmonics{i}"))
            .is_some()
        {
            return Err(SplatGeometryError::NotContiguous);
        }
    }
    if let Some(position) = geometry.get_attribute("position") {
        for i in 1..=degree {
            let band = geometry
                .get_attribute(&format!("sphericalHarmonics{i}"))
                .expect("counted above");
            if band.count() != position.count() {
                return Err(SplatGeometryError::CountMismatch);
            }
        }
    }
    Ok(degree)
}

/// `createGaussianSplatGeometry( centers, covariances, colors,
/// sphericalHarmonics )`: `position` (3 floats), `covariance` (6 floats),
/// `color` (4 normalised bytes, a `Uint8ClampedArray` as the loaders make it)
/// and each packed band given, as `sphericalHarmonics1` to `3`. Three then
/// computes the bounding box and sphere; the port's geometry computes them
/// when first asked.
pub fn create_gaussian_splat_geometry(
    centers: Vec<f32>,
    covariances: Vec<f32>,
    colors: TypedArray,
    spherical_harmonics: [Option<Vec<u32>>; 3],
) -> Result<BufferGeometry, SplatGeometryError> {
    let count = centers.len() / 3;
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(centers, 3));
    geometry.set_attribute("covariance", BufferAttribute::new(covariances, 6));
    geometry.set_attribute("color", BufferAttribute::from_typed(colors, 4, true));
    for (i, values) in spherical_harmonics.into_iter().enumerate() {
        let degree = i + 1;
        if let Some(values) = values {
            let words = SH_BAND_WORDS[degree];
            if values.len() != count * words {
                return Err(SplatGeometryError::PackedLength(degree));
            }
            geometry.set_attribute(
                &format!("sphericalHarmonics{degree}"),
                BufferAttribute::from_typed(TypedArray::U32(values), words, false),
            );
        }
    }
    spherical_harmonics_degree(&geometry)?;
    Ok(geometry)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A unit quaternion and unit scale make the identity covariance; a
    /// scale alone squares onto the diagonal.
    #[test]
    fn covariance_is_rotation_scale_times_its_transpose() {
        let mut c = [0.0f32; 6];
        write_covariance(&mut c, 0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 1.0);
        assert_eq!(c, [1.0, 0.0, 0.0, 1.0, 0.0, 1.0]);
        write_covariance(&mut c, 0, 2.0, 3.0, 0.5, 0.0, 0.0, 0.0, 2.0);
        assert_eq!(c, [4.0, 0.0, 0.0, 9.0, 0.0, 0.25]);
        // A quarter turn about z swaps the x and y variances.
        let h = std::f64::consts::FRAC_1_SQRT_2;
        write_covariance(&mut c, 0, 2.0, 3.0, 1.0, 0.0, 0.0, h, h);
        assert!(
            (c[0] - 9.0).abs() < 1e-5 && (c[3] - 4.0).abs() < 1e-5,
            "{c:?}"
        );
        assert!(c[1].abs() < 1e-5 && (c[5] - 1.0).abs() < 1e-6, "{c:?}");
    }

    /// `Uint8ClampedArray` stores: clamp, round half to even, NaN to 0.
    #[test]
    fn colour_bytes_clamp_and_round_half_to_even() {
        let mut t = [0u8; 4];
        write_color_bytes(&mut t, 0, 2.5, 3.5, -4.0, f64::NAN);
        assert_eq!(t, [2, 4, 0, 0]);
        write_color_bytes_from_sh0(&mut t, 0, 0.0, linear_to_sh0(1.0), 100.0, 0.5);
        assert_eq!(t, [128, 255, 255, 128]);
    }

    #[test]
    fn bands_must_be_packed_contiguous_and_counted() {
        let centers = vec![0.0; 6];
        let covariances = vec![0.0; 12];
        let colors = || TypedArray::U8Clamped(vec![0; 8]);
        let ok = create_gaussian_splat_geometry(
            centers.clone(),
            covariances.clone(),
            colors(),
            [Some(vec![0x8080_8080; 6]), Some(vec![0; 8]), None],
        )
        .unwrap();
        assert_eq!(spherical_harmonics_degree(&ok), Ok(2));
        assert_eq!(
            create_gaussian_splat_geometry(
                centers.clone(),
                covariances.clone(),
                colors(),
                [Some(vec![0; 5]), None, None],
            )
            .unwrap_err(),
            SplatGeometryError::PackedLength(1)
        );
        assert_eq!(
            create_gaussian_splat_geometry(
                centers,
                covariances,
                colors(),
                [None, Some(vec![0; 8]), None],
            )
            .unwrap_err(),
            SplatGeometryError::NotContiguous
        );
    }
}
