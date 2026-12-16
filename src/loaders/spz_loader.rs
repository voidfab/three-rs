//! Port of `three.js/examples/jsm/loaders/SPZLoader.js`: compressed Gaussian
//! splat `.spz` files (Niantic's format) as the geometry `GaussianSplat`
//! draws, through [`create_gaussian_splat_geometry`].
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Versions 1 to 3 are one gzip member (fflate's `gunzipSync` upstream; the
//! gzip header is read here and the DEFLATE stream inflated by `miniz_oxide`,
//! a bit-exact format, so the bytes out are the same). Version 4 is a plain
//! header, a table of contents and one Zstandard frame per stream
//! (`zstddec` upstream, `ruzstd` here, the decoder `KTX2Loader` already
//! uses). Every lookup table three precomputes is computed the same way and
//! stored in the same typed array, so the floats agree bit for bit:
//! `SCALE_LUT` is a `Float32Array`, `COLOR_LUT` a `Uint8ClampedArray` and the
//! quaternion table a `Float64Array`.

use std::path::Path;

use crate::addons::gaussian_splat_utils::{
    clamped_byte, create_gaussian_splat_geometry, create_packed_spherical_harmonics_band,
    pack_words, write_covariance, SH_BAND_COMPONENTS, SH_BAND_WORDS, SH_C0,
};
use crate::core::{BufferGeometry, TypedArray};
use crate::extras::data_utils::from_half_float;
use crate::Error;

const SPZ_MAGIC: u32 = 0x5053_474e;
const HEADER_SIZE_BYTES: usize = 16;
const FLAG_LOD: u8 = 0x80;
const FLAG_HAS_EXTENSIONS: u8 = 0x02;
const MAX_SUPPORTED_SH_DEGREE: usize = 3;
const SH_DEGREE_TO_VECTORS: [usize; 5] = [0, 3, 8, 15, 24];

/// `SPZ_COLOR_SCALE`.
fn spz_color_scale() -> f64 {
    SH_C0 / 0.15
}

/// `SCALE_LUT[ i ] = Math.exp( i / 16 - 10 )`, stored in a `Float32Array`.
fn scale_lut(i: u8) -> f64 {
    f64::from((f64::from(i) / 16.0 - 10.0).exp() as f32)
}

/// `COLOR_LUT[ i ] = ( ( i / 255 - 0.5 ) * SPZ_COLOR_SCALE + 0.5 ) * 255`,
/// stored in a `Uint8ClampedArray`.
fn color_lut(i: u8) -> u8 {
    clamped_byte(((f64::from(i) / 255.0 - 0.5) * spz_color_scale() + 0.5) * 255.0)
}

/// `QUAT_COMPONENT_LUT[ i ]`: a 10-bit sign-magnitude component, bit 9 the
/// sign and bits 0 to 8 the magnitude over `[ 0, 1 / sqrt( 2 ) ]`.
fn quat_component(i: u32) -> f64 {
    let value = std::f64::consts::FRAC_1_SQRT_2 * (f64::from(i & 511) / 511.0);
    if i & 512 != 0 {
        -value
    } else {
        value
    }
}

fn spz_error(reason: impl Into<String>) -> Error {
    Error::Splat {
        loader: "SPZLoader",
        reason: reason.into(),
    }
}

/// `new SPZLoader()`.
#[derive(Debug, Default, Clone, Copy)]
pub struct SpzLoader;

impl SpzLoader {
    /// `new SPZLoader()`.
    pub fn new() -> Self {
        Self
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load<P: AsRef<Path>>(&self, path: P) -> Result<BufferGeometry, Error> {
        let bytes = crate::io::read(path.as_ref())?;
        self.parse(&bytes)
    }

    /// `loader.parse( buffer )`: an SPZ v4 file (its magic and version in
    /// the clear) through Zstandard, anything else through gunzip and
    /// [`parse_raw_spz`](Self::parse_raw_spz).
    pub fn parse(&self, buffer: &[u8]) -> Result<BufferGeometry, Error> {
        if buffer.len() >= 8 && read_u32(buffer, 0) == SPZ_MAGIC {
            let version = read_u32(buffer, 4);
            if version != 4 {
                return Err(spz_error(format!(
                    "SPZ version {version} is not supported."
                )));
            }
            return self.parse_raw_spz_v4(buffer);
        }
        let decompressed = gunzip(buffer).map_err(spz_error)?;
        self.parse_raw_spz(&decompressed)
    }

    /// `parseRawSPZ( bytes )`: versions 1 to 3 after gunzip.
    pub fn parse_raw_spz(&self, bytes: &[u8]) -> Result<BufferGeometry, Error> {
        if bytes.len() < HEADER_SIZE_BYTES {
            return Err(spz_error("Invalid SPZ header."));
        }
        let magic = read_u32(bytes, 0);
        let version = read_u32(bytes, 4);
        let count = read_u32(bytes, 8) as usize;
        let stored_sh_degree = usize::from(bytes[12]);
        let fractional_bits = bytes[13];
        let flags = bytes[14];

        if magic != SPZ_MAGIC {
            return Err(spz_error("Invalid SPZ magic."));
        }
        if !(1..=3).contains(&version) {
            return Err(spz_error(format!(
                "SPZ version {version} is not supported."
            )));
        }
        if stored_sh_degree >= SH_DEGREE_TO_VECTORS.len() {
            return Err(spz_error(format!(
                "Unsupported SPZ spherical harmonics degree {stored_sh_degree}."
            )));
        }
        let sh_degree = stored_sh_degree.min(MAX_SUPPORTED_SH_DEGREE);

        let positions_size = count * 3 * if version == 1 { 2 } else { 3 };
        let rotations_size = count * if version == 3 { 4 } else { 3 };
        let sh_size = count * SH_DEGREE_TO_VECTORS[stored_sh_degree] * 3;
        let lod_size = if flags & FLAG_LOD != 0 { count * 6 } else { 0 };
        let expected = HEADER_SIZE_BYTES
            + positions_size
            + count
            + count * 3
            + count * 3
            + rotations_size
            + sh_size
            + lod_size;
        if bytes.len() != expected {
            return Err(spz_error("Invalid SPZ byte length."));
        }

        let mut offset = HEADER_SIZE_BYTES;
        let mut take = |size: usize| {
            let part = &bytes[offset..offset + size];
            offset += size;
            part
        };
        let positions = take(positions_size);
        let alphas = take(count);
        let colors = take(count * 3);
        let scales = take(count * 3);
        let rotations = take(rotations_size);
        let spherical_harmonics = take(sh_size);

        parse_spz_attributes(SpzStreams {
            positions,
            alphas,
            colors,
            scales,
            rotations,
            spherical_harmonics,
            count,
            version,
            fractional_bits,
            sh_degree,
            stored_sh_degree,
        })
    }

    /// `parseRawSPZV4( bytes, zstd )`: the header, then a table of contents
    /// of `numStreams` 16-byte entries (a `u64` compressed size each) at
    /// `tocByteOffset`, the streams packed after it in order, and an empty
    /// stream (no spherical harmonics) taking no entry.
    pub fn parse_raw_spz_v4(&self, bytes: &[u8]) -> Result<BufferGeometry, Error> {
        if bytes.len() < 20 {
            return Err(spz_error("Invalid SPZ header."));
        }
        let count = read_u32(bytes, 8) as usize;
        let stored_sh_degree = usize::from(bytes[12]);
        if stored_sh_degree >= SH_DEGREE_TO_VECTORS.len() {
            return Err(spz_error(format!(
                "Unsupported SPZ spherical harmonics degree {stored_sh_degree}."
            )));
        }
        let sh_degree = stored_sh_degree.min(MAX_SUPPORTED_SH_DEGREE);
        let fractional_bits = bytes[13];
        let flags = bytes[14];
        let num_streams = usize::from(bytes[15]);
        let toc_byte_offset = read_u32(bytes, 16) as usize;

        if flags & FLAG_HAS_EXTENSIONS != 0 {
            eprintln!(
                "THREE.SPZLoader: SPZ vendor extensions are not supported and will be skipped."
            );
        }

        let sh_size = count * SH_DEGREE_TO_VECTORS[stored_sh_degree] * 3;
        let stream_sizes = [count * 9, count, count * 3, count * 3, count * 4, sh_size];
        let mut toc = Vec::with_capacity(num_streams);
        let mut compressed_offset = toc_byte_offset + num_streams * 16;
        for i in 0..num_streams {
            let entry = toc_byte_offset + i * 16;
            let size = bytes
                .get(entry..entry + 8)
                .ok_or_else(|| spz_error("Invalid SPZ table of contents."))?;
            let size = u64::from_le_bytes(size.try_into().expect("eight bytes")) as usize;
            toc.push((compressed_offset, size));
            compressed_offset += size;
        }

        let mut streams: Vec<Vec<u8>> = Vec::with_capacity(stream_sizes.len());
        let mut next = toc.iter();
        for size in stream_sizes {
            if size == 0 {
                streams.push(Vec::new());
                continue;
            }
            let &(start, length) = next
                .next()
                .ok_or_else(|| spz_error("Invalid SPZ table of contents."))?;
            let compressed = bytes
                .get(start..start + length)
                .ok_or_else(|| spz_error("Invalid SPZ stream."))?;
            streams.push(zstd_decode(compressed, size)?);
        }

        parse_spz_attributes(SpzStreams {
            positions: &streams[0],
            alphas: &streams[1],
            colors: &streams[2],
            scales: &streams[3],
            rotations: &streams[4],
            spherical_harmonics: &streams[5],
            count,
            version: 4,
            fractional_bits,
            sh_degree,
            stored_sh_degree,
        })
    }
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

/// `zstd.decode( compressed, size )`: exactly `size` bytes out of one frame.
fn zstd_decode(compressed: &[u8], size: usize) -> Result<Vec<u8>, Error> {
    let mut decoder = ruzstd::decoding::StreamingDecoder::new(compressed)
        .map_err(|error| spz_error(format!("zstd: {error}")))?;
    let mut out = vec![0u8; size];
    ruzstd::io::Read::read_exact(&mut decoder, &mut out)
        .map_err(|error| spz_error(format!("zstd: {error:?}")))?;
    Ok(out)
}

/// fflate's `gunzipSync( data )` for one member: the RFC 1952 header (its
/// optional extra field, name, comment and header CRC skipped as fflate
/// skips them) and the raw DEFLATE stream. fflate reads the trailer only to
/// size its output, and checks neither the CRC nor the length.
pub(crate) fn gunzip(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 18 || data[0] != 31 || data[1] != 139 || data[2] != 8 {
        return Err("invalid gzip data".to_owned());
    }
    let flags = data[3];
    let mut start = 10;
    if flags & 4 != 0 {
        let extra = usize::from(data[10]) | (usize::from(data[11]) << 8);
        start += 2 + extra;
    }
    for bit in [8u8, 16] {
        if flags & bit != 0 {
            while start < data.len() && data[start] != 0 {
                start += 1;
            }
            start += 1;
        }
    }
    if flags & 2 != 0 {
        start += 2;
    }
    if start + 8 > data.len() {
        return Err("invalid gzip data".to_owned());
    }
    miniz_oxide::inflate::decompress_to_vec(&data[start..data.len() - 8])
        .map_err(|error| format!("invalid gzip data: {error:?}"))
}

struct SpzStreams<'a> {
    positions: &'a [u8],
    alphas: &'a [u8],
    colors: &'a [u8],
    scales: &'a [u8],
    rotations: &'a [u8],
    spherical_harmonics: &'a [u8],
    count: usize,
    version: u32,
    fractional_bits: u8,
    sh_degree: usize,
    stored_sh_degree: usize,
}

/// `parseSPZAttributes( … )`.
fn parse_spz_attributes(s: SpzStreams<'_>) -> Result<BufferGeometry, Error> {
    let count = s.count;
    let mut centers = vec![0f32; count * 3];
    let mut covariances = vec![0f32; count * 6];
    let mut color_bytes = vec![0u8; count * 4];

    read_centers(
        s.positions,
        &mut centers,
        count,
        s.version,
        s.fractional_bits,
    );

    let mut quaternion = [0f64; 4];
    for i in 0..count {
        let i3 = i * 3;
        let i4 = i * 4;
        let sx = scale_lut(s.scales[i3]);
        let sy = scale_lut(s.scales[i3 + 1]);
        let sz = scale_lut(s.scales[i3 + 2]);

        if s.version >= 3 {
            read_smallest_three_quaternion(read_u32(s.rotations, i4), &mut quaternion);
        } else {
            read_xyz_quaternion(s.rotations, i3, &mut quaternion);
        }

        write_covariance(
            &mut covariances,
            i * 6,
            sx,
            sy,
            sz,
            quaternion[0],
            quaternion[1],
            quaternion[2],
            quaternion[3],
        );

        color_bytes[i4] = color_lut(s.colors[i3]);
        color_bytes[i4 + 1] = color_lut(s.colors[i3 + 1]);
        color_bytes[i4 + 2] = color_lut(s.colors[i3 + 2]);
        color_bytes[i4 + 3] = s.alphas[i];
    }

    let bands = read_spherical_harmonics(
        s.spherical_harmonics,
        count,
        s.sh_degree,
        s.stored_sh_degree,
    );

    create_gaussian_splat_geometry(
        centers,
        covariances,
        TypedArray::U8Clamped(color_bytes),
        bands,
    )
    .map_err(|error| spz_error(error.to_string()))
}

/// `readSphericalHarmonics( bytes, 0, count, degree, sphericalHarmonics,
/// storedDegree )`: each splat's coefficients, band by band, into the packed
/// bands up to `degree`; what a higher stored degree adds is skipped.
fn read_spherical_harmonics(
    bytes: &[u8],
    count: usize,
    degree: usize,
    stored_degree: usize,
) -> [Option<Vec<u32>>; 3] {
    let mut bands: Vec<Vec<u8>> = (1..=degree)
        .map(|band| create_packed_spherical_harmonics_band(count, band))
        .collect();
    let source_stride = SH_DEGREE_TO_VECTORS[stored_degree] * 3;
    for i in 0..count {
        let mut band_offset = i * source_stride;
        for (index, band) in bands.iter_mut().enumerate() {
            let degree = index + 1;
            let stride = SH_BAND_WORDS[degree] * 4;
            let components = SH_BAND_COMPONENTS[degree];
            let target = i * stride;
            band[target..target + components]
                .copy_from_slice(&bytes[band_offset..band_offset + components]);
            band_offset += components;
        }
    }
    let mut out: [Option<Vec<u32>>; 3] = [None, None, None];
    for (index, band) in bands.iter().enumerate() {
        out[index] = Some(pack_words(band));
    }
    out
}

/// `readCenters( bytes, centers, 0, count, version, fractionalBits )`:
/// half floats in version 1, 24-bit fixed point after it.
fn read_centers(
    bytes: &[u8],
    centers: &mut [f32],
    count: usize,
    version: u32,
    fractional_bits: u8,
) {
    if version == 1 {
        for i in 0..count {
            let i3 = i * 3;
            let row = i3 * 2;
            for k in 0..3 {
                let half = u16::from(bytes[row + 2 * k]) | (u16::from(bytes[row + 2 * k + 1]) << 8);
                centers[i3 + k] = from_half_float(half);
            }
        }
        return;
    }
    // `1 / ( 1 << fractionalBits )`: JavaScript's shift is mod 32 on an int32.
    let fixed_scale = 1.0 / f64::from(1i32.wrapping_shl(u32::from(fractional_bits)));
    for i in 0..count {
        let i3 = i * 3;
        let row = i * 9;
        for k in 0..3 {
            centers[i3 + k] = (f64::from(read_int24(bytes, row + 3 * k)) * fixed_scale) as f32;
        }
    }
}

/// `readInt24( bytes, offset )`: little-endian, sign-extended.
fn read_int24(bytes: &[u8], offset: usize) -> i32 {
    ((i32::from(bytes[offset]) << 8)
        | (i32::from(bytes[offset + 1]) << 16)
        | (i32::from(bytes[offset + 2]) << 24))
        >> 8
}

/// `readXYZQuaternion( bytes, offset, target )`: three bytes over `[ -1, 1 ]`
/// and `w` the positive root.
fn read_xyz_quaternion(bytes: &[u8], offset: usize, target: &mut [f64; 4]) {
    let qx = f64::from(bytes[offset]) / 127.5 - 1.0;
    let qy = f64::from(bytes[offset + 1]) / 127.5 - 1.0;
    let qz = f64::from(bytes[offset + 2]) / 127.5 - 1.0;
    target[0] = qx;
    target[1] = qy;
    target[2] = qz;
    target[3] = (1.0 - qx * qx - qy * qy - qz * qz).max(0.0).sqrt();
}

/// `readSmallestThreeQuaternion( packed, target )`: the largest component's
/// index in the top two bits, the other three as 10-bit sign-magnitude
/// values from the lowest bits up, filling the remaining indices from the
/// highest down. Components three does not write keep the previous splat's
/// value until the largest one is written over them, as three's shared
/// `_quaternion` does.
fn read_smallest_three_quaternion(packed: u32, target: &mut [f64; 4]) {
    let largest = (packed >> 30) as usize;
    let a = quat_component(packed & 1023);
    let b = quat_component((packed >> 10) & 1023);
    let c = quat_component((packed >> 20) & 1023);
    match largest {
        0 => {
            target[1] = c;
            target[2] = b;
            target[3] = a;
        }
        1 => {
            target[0] = c;
            target[2] = b;
            target[3] = a;
        }
        2 => {
            target[0] = c;
            target[1] = b;
            target[3] = a;
        }
        _ => {
            target[0] = c;
            target[1] = b;
            target[2] = a;
        }
    }
    target[largest] = (1.0 - (a * a + b * b + c * c)).max(0.0).sqrt();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A version-2 file of two splats, written here: the gzip wrapper, the
    /// fixed-point centres, the colour and scale tables and the xyz
    /// quaternion all reach the geometry.
    fn v2_file() -> Vec<u8> {
        let count = 2u32;
        let mut raw = Vec::new();
        raw.extend_from_slice(&SPZ_MAGIC.to_le_bytes());
        raw.extend_from_slice(&2u32.to_le_bytes());
        raw.extend_from_slice(&count.to_le_bytes());
        raw.extend_from_slice(&[0, 4, 0, 0]);
        // centres: ( 1, -2, 0.5 ) and ( 0, 0, -1 ) at 4 fractional bits
        for v in [16i32, -32, 8, 0, 0, -16] {
            raw.extend_from_slice(&v.to_le_bytes()[..3]);
        }
        raw.extend_from_slice(&[255, 128]); // alphas
        raw.extend_from_slice(&[0, 128, 255, 10, 20, 30]); // colours
        raw.extend_from_slice(&[160, 160, 160, 144, 160, 176]); // scales
        raw.extend_from_slice(&[128, 128, 128, 255, 128, 128]); // rotations
        let mut gz = vec![31, 139, 8, 8, 0, 0, 0, 0, 0, 3];
        gz.extend_from_slice(b"t.spz\0");
        gz.extend_from_slice(&miniz_oxide::deflate::compress_to_vec(&raw, 6));
        gz.extend_from_slice(&0u32.to_le_bytes()); // fflate does not check the CRC
        gz.extend_from_slice(&(raw.len() as u32).to_le_bytes());
        gz
    }

    #[test]
    fn a_version_two_file_decodes_through_gunzip() {
        let geometry = SpzLoader::new().parse(&v2_file()).unwrap();
        let position = geometry.get_attribute("position").unwrap();
        assert_eq!(position.count(), 2);
        assert_eq!(*position.array(), vec![1.0, -2.0, 0.5, 0.0, 0.0, -1.0]);
        let covariance = geometry.get_attribute("covariance").unwrap();
        let c = covariance.array();
        // scale byte 160 is exp( 0 ) = 1 on every axis, so the covariance is
        // R R^T, the identity whatever the rotation, up to the rounding of the
        // normalized quaternion's matrix (the exact values are three's,
        // checked by tests/loaders_splat.rs against its loader)
        let identity = [1.0, 0.0, 0.0, 1.0, 0.0, 1.0];
        assert!(
            c[..6]
                .iter()
                .zip(identity)
                .all(|(v, e)| (v - e).abs() < 1e-6),
            "{:?}",
            &c[..6]
        );
        // ( 128, 128, 128 ) is a near-identity rotation; byte 255 on x is a
        // half turn about x, which leaves an axis-aligned covariance
        assert!(c[6..].iter().all(|v| v.is_finite()));
        let color = geometry.get_attribute("color").unwrap();
        assert!(color.normalized);
        assert_eq!(color.kind(), crate::core::ArrayKind::U8Clamped);
        assert_eq!(
            geometry.get_attribute("sphericalHarmonics1").map(|_| ()),
            None
        );
    }

    #[test]
    fn colour_and_scale_tables_match_three() {
        // `( ( 0 / 255 - 0.5 ) * SH_C0 / 0.15 + 0.5 ) * 255` clamps to 0
        assert_eq!(color_lut(0), 0);
        assert_eq!(color_lut(255), 255);
        assert_eq!(color_lut(128), 128);
        assert_eq!(scale_lut(160), 1.0);
        assert_eq!(scale_lut(0), f64::from((-10.0f64).exp() as f32));
        assert_eq!(quat_component(511), std::f64::consts::FRAC_1_SQRT_2);
        assert_eq!(quat_component(512 | 511), -std::f64::consts::FRAC_1_SQRT_2);
    }

    #[test]
    fn a_wrong_length_is_refused_with_threes_message() {
        let mut gz = v2_file();
        // drop a byte inside the deflate stream's payload by rebuilding raw
        let raw = gunzip(&gz).unwrap();
        let short = &raw[..raw.len() - 1];
        let err = SpzLoader::new().parse_raw_spz(short).unwrap_err();
        assert_eq!(err.to_string(), "THREE.SPZLoader: Invalid SPZ byte length.");
        gz[0] = 0;
        let err = SpzLoader::new().parse(&gz).unwrap_err();
        assert_eq!(err.to_string(), "THREE.SPZLoader: invalid gzip data");
    }
}
