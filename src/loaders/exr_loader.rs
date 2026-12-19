//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//! The OpenEXR and TinyEXR notices three's file preserves are in
//! THIRD_PARTY_NOTICES.md.
//!
//! Port of the part of `three.js/examples/jsm/loaders/EXRLoader.js` that
//! the three.js examples' own files need: an OpenEXR scanline image, one
//! part, either ZIP-compressed (zlib over sixteen scanlines at a time, after
//! OpenEXR's byte predictor and its odd/even byte split; the matcap of
//! `webgpu_materials_matcap`, `textures/matcaps/040full.exr`) or
//! PIZ-compressed (thirty-two scanlines at a time through a Huffman stream
//! and a Haar wavelet, [`super::exr_piz`]; `textures/memorial.exr` of
//! `webgl_loader_texture_exr`, and `textures/piz_compressed.exr`), whose
//! `R`, `G`, `B` (and `A`, if there is one) channels are 32-bit `FLOAT`s or
//! 16-bit `HALF`s, read into an `RGBAFormat` `DataTexture` of
//! `HalfFloatType` (the loader's default) or `FloatType`.
//!
//! Everything else the upstream loader reads is refused with
//! [`Error::UnsupportedFormat`] naming what was met, so a file this port
//! cannot read never decodes to something three's would not: the other
//! compressions (RLE, ZIPS, PXR24, B44/A, DWAA/B), `UINT` channels,
//! luminance (`Y`) and luminance/chroma images, the `RG` and `Red` output
//! formats, tiled, multi-part and deep files. Three's own failures
//! (a file without OpenEXR's magic number, no R/G/B or Y channels) are
//! [`Error::Exr`] with three's message.
//!
//! The decode is pure CPU, so it is graded against three.js' own parser
//! rather than against pixels: `tools/exr_reference.mjs` runs `EXRLoader`
//! under node over every `.exr` in the three.js examples and
//! `tests/exr_loader.rs` asserts this loader returns the same bytes, half
//! floats through [`to_half_float`] (`DataUtils.toHalfFloat`'s truncating
//! rounding, which is what `decodeFloat32` calls) included.
//!
//! The zlib streams are inflated by `miniz_oxide`, which the tree already
//! carries for `unzipSync` (`src/loaders/unzip.rs`), where three uses
//! fflate's `unzlibSync`.

use std::path::Path;

use crate::error::Error;
use crate::extras::{from_half_float, to_half_float};
use crate::math::ColorSpace;
use crate::textures::{MinFilter, Texture, TextureFilter, TextureType};

/// One entry of the header's `channels` attribute (`parseChlist()`), less
/// the sampling and `pLinear` fields this port does not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExrChannel {
    /// The channel's name, e.g. `"R"`.
    pub name: String,
    /// `0` UINT, `1` HALF, `2` FLOAT.
    pub pixel_type: i32,
}

/// `EXRLoader.parse()`'s return value, less the fields that are constants
/// for what this port reads (`format: RGBAFormat`, `colorSpace:
/// LinearSRGBColorSpace`, `minFilter` / `magFilter: LinearFilter`,
/// `generateMipmaps: false`, `flipY: false`).
#[derive(Debug, Clone)]
pub struct ExrTexData {
    /// The data window's width, in texels.
    pub width: u32,
    /// The data window's height, in texels.
    pub height: u32,
    /// `header.compression`, three's name for it, e.g. `"ZIP_COMPRESSION"`.
    pub compression: String,
    /// `header.channels`, in the file's (alphabetical) order.
    pub channels: Vec<ExrChannel>,
    /// The texels, RGBA, bottom row first (three writes row `y` of the file
    /// to row `height - 1 - y` of its array, and keeps `flipY` false).
    pub data: ExrData,
}

/// The decoded texels, in whichever of the two types the loader was set to.
#[derive(Debug, Clone)]
pub enum ExrData {
    /// `HalfFloatType`: a `Uint16Array` of IEEE-754 binary16 bit patterns.
    HalfFloat(Vec<u16>),
    /// `FloatType`: a `Float32Array`.
    Float(Vec<f32>),
}

/// `new EXRLoader()`.
#[derive(Debug, Clone)]
pub struct ExrLoader {
    texture_type: TextureType,
}

impl Default for ExrLoader {
    fn default() -> Self {
        Self::new()
    }
}

/// `INT32_SIZE` and `ULONG_SIZE`.
const INT32_SIZE: usize = 4;
const ULONG_SIZE: usize = 8;

/// `parseCompression()`'s table, in the file's code order.
const COMPRESSIONS: [&str; 10] = [
    "NO_COMPRESSION",
    "RLE_COMPRESSION",
    "ZIPS_COMPRESSION",
    "ZIP_COMPRESSION",
    "PIZ_COMPRESSION",
    "PXR24_COMPRESSION",
    "B44_COMPRESSION",
    "B44A_COMPRESSION",
    "DWAA_COMPRESSION",
    "DWAB_COMPRESSION",
];

impl ExrLoader {
    /// `new EXRLoader()` — `type = HalfFloatType`, `outputFormat =
    /// RGBAFormat`, `part = 0`.
    pub fn new() -> Self {
        Self {
            texture_type: TextureType::HalfFloat,
        }
    }

    /// `loader.setDataType( value )`: `HalfFloatType` or `FloatType`.
    /// Upstream logs `unsupported type` for anything else and returns no
    /// data; here the mistake is caught where it is made.
    pub fn set_data_type(&mut self, texture_type: TextureType) -> Result<&mut Self, Error> {
        if !matches!(texture_type, TextureType::HalfFloat | TextureType::Float) {
            return Err(Error::UnsupportedTextureType {
                what: "EXR",
                texture_type,
            });
        }
        self.texture_type = texture_type;
        Ok(self)
    }

    /// `loader.type` — `HalfFloatType` or `FloatType`.
    pub fn data_type(&self) -> TextureType {
        self.texture_type
    }

    /// `loader.load( url )` — the file, decoded, as the `DataTexture`
    /// `DataTextureLoader` builds from `parse()`'s result: `LinearFilter`
    /// both ways, no mip chain, `flipY = false`, `LinearSRGBColorSpace`.
    pub fn load<P: AsRef<Path>>(&self, path: P) -> Result<Texture, Error> {
        let bytes = crate::io::read(path.as_ref())?;
        let tex_data = self.parse(&bytes)?;
        let texture = match &tex_data.data {
            ExrData::HalfFloat(data) => {
                Texture::data_rgba16float(tex_data.width, tex_data.height, data)
            }
            ExrData::Float(data) => {
                Texture::data_rgba32float(tex_data.width, tex_data.height, data)
            }
        };
        texture.set_color_space(ColorSpace::LinearSrgb);
        texture.set_flip_y(false);
        texture.set_generate_mipmaps(false);
        texture.set_min_filter(MinFilter::Linear);
        texture.set_mag_filter(TextureFilter::Linear);
        Ok(texture)
    }

    /// `EXRLoader.parse( buffer )`, for the files described in the module
    /// docs.
    pub fn parse(&self, buffer: &[u8]) -> Result<ExrTexData, Error> {
        let mut reader = Reader { buffer, offset: 0 };

        // `parseHeader()`.
        if reader.u32_at(0)? != 20000630 {
            return Err(exr_error(
                "Provided file doesn't appear to be in OpenEXR format.",
            ));
        }
        let spec = reader.u8_at(5)?;
        for (bit, what) in [(2, "tiled"), (8, "deep"), (16, "multi-part")] {
            if spec & bit != 0 {
                return Err(unsupported("EXR layout", what));
            }
        }
        reader.offset = 8;
        let header = parse_part_header(&mut reader)?;

        let compression = header
            .compression
            .ok_or_else(|| exr_error("the header has no compression attribute"))?;
        let data_window = header
            .data_window
            .ok_or_else(|| exr_error("the header has no dataWindow attribute"))?;
        let channels = header
            .channels
            .ok_or_else(|| exr_error("the header has no channels attribute"))?;

        // `setupDecoder()`.
        let block_height = match compression.as_str() {
            "ZIP_COMPRESSION" => 16,
            "PIZ_COMPRESSION" => 32,
            other => return Err(unsupported("EXR compression", other)),
        };
        let width = data_window.2 - data_window.0 + 1;
        let height = data_window.3 - data_window.1 + 1;
        if width <= 0 || height <= 0 {
            return Err(exr_error("the data window is empty"));
        }
        let (width, height) = (width as usize, height as usize);

        // `EXRDecoder.type = channel.pixelType` for each of the channels
        // three knows — the last one listed wins.
        let mut known = std::collections::HashSet::new();
        let mut pixel_type = None;
        for channel in &channels {
            if matches!(
                channel.name.as_str(),
                "BY" | "RY" | "Y" | "R" | "G" | "B" | "A"
            ) {
                known.insert(channel.name.as_str());
                pixel_type = Some(channel.pixel_type);
            }
        }
        let rgb = ["R", "G", "B"].iter().all(|c| known.contains(c));
        if known.contains("Y") && known.contains("RY") && known.contains("BY") {
            return Err(unsupported("EXR channels", "luminance/chroma (Y, RY, BY)"));
        }
        if !rgb {
            if known.contains("Y") {
                return Err(unsupported("EXR channels", "luminance (Y)"));
            }
            return Err(exr_error("file contains unsupported data channels."));
        }
        // `fillAlpha = ! channels.A`.
        let fill_alpha = !known.contains("A");
        // `EXRDecoder.type`: every channel is read as this one's type (the
        // getter is chosen once), though each takes its own bytes.
        let pixel_type = match pixel_type {
            Some(t @ (1 | 2)) => t,
            other => {
                return Err(exr_error(&format!(
                    "unsupported pixelType {} for {compression}.",
                    other.unwrap_or(0)
                )))
            }
        };
        let sample_bytes = pixel_type as usize * 2;

        // `channelByteOffsets` and `totalBytes`: every channel listed takes
        // `pixelType * 2` bytes of a scanline's texel, whether it is decoded
        // or not (so a `UINT` channel, type 0, takes none — upstream's own
        // arithmetic).
        let mut byte_offsets: [Option<usize>; 4] = [None; 4];
        let mut total_bytes = 0usize;
        for channel in &channels {
            if let Some(slot) = rgba_slot(&channel.name) {
                byte_offsets[slot] = Some(total_bytes);
            }
            total_bytes += (channel.pixel_type.max(0) as usize) * 2;
        }

        // The scanline offset table, `Math.ceil( height / blockHeight )`
        // `ULONG`s, read past.
        let block_count = height.div_ceil(block_height);
        reader.offset = reader
            .offset
            .checked_add(block_count * ULONG_SIZE)
            .ok_or_else(|| exr_error("truncated offset table"))?;

        let output_channels = 4;
        let size = width * height * output_channels;
        let out_line_width = width * output_channels;
        let half = self.texture_type == TextureType::HalfFloat;
        let mut halves = if half {
            vec![if fill_alpha { 0x3C00u16 } else { 0 }; size]
        } else {
            Vec::new()
        };
        let mut floats = if half {
            Vec::new()
        } else {
            vec![if fill_alpha { 1f32 } else { 0.0 }; size]
        };

        // `parseScanline()`: `for ( idx = 0; idx < height / blockHeight;
        // idx ++ )` runs `ceil( height / blockHeight )` times.
        let bytes_per_line = width * total_bytes;
        for _ in 0..block_count {
            let line = reader.i32()? - data_window.1;
            let size = reader.u32()? as usize;
            let line = usize::try_from(line)
                .map_err(|_| exr_error("a block starts above the data window"))?;
            let lines = if line + block_height > height {
                height.saturating_sub(line)
            } else {
                block_height
            };

            let start = reader.offset;
            let end = start
                .checked_add(size)
                .filter(|&end| end <= buffer.len())
                .ok_or_else(|| exr_error("a block runs past the end of the file"))?;
            let compressed = &buffer[start..end];
            // `isCompressed = size < lines * bytesPerLine`: a block that
            // would not shrink is stored raw.
            let block: std::borrow::Cow<[u8]> = if size < lines * bytes_per_line {
                std::borrow::Cow::Owned(if block_height == 32 {
                    // `uncompressPIZ()` reads its Huffman bits through the
                    // file's own array, from the block's start on.
                    super::exr_piz::uncompress_piz(
                        &buffer[start..],
                        width,
                        lines,
                        channels.len(),
                        pixel_type as usize,
                    )?
                } else {
                    uncompress_zip(compressed)?
                })
            } else {
                std::borrow::Cow::Borrowed(compressed)
            };
            reader.offset = end;

            for line_y in 0..lines {
                let true_y = line + line_y;
                if true_y >= height {
                    return Err(exr_error("a block's lines run past the data window"));
                }
                let line_offset = line_y * bytes_per_line;
                let out_line_offset = (height - 1 - true_y) * out_line_width;
                for (slot, byte_offset) in byte_offsets.iter().enumerate() {
                    let Some(byte_offset) = byte_offset else {
                        continue;
                    };
                    let mut at = line_offset + byte_offset * width;
                    for x in 0..width {
                        let bytes = block
                            .get(at..at + sample_bytes)
                            .ok_or_else(|| exr_error("a block is shorter than its scanlines"))?;
                        at += sample_bytes;
                        let out = out_line_offset + x * output_channels + slot;
                        match (pixel_type, half) {
                            // `decodeFloat32`: `DataUtils.toHalfFloat(
                            // parseFloat32() )`.
                            (2, true) => {
                                let value =
                                    f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                                halves[out] = to_half_float(f64::from(value));
                            }
                            // `parseFloat32`.
                            (2, false) => {
                                floats[out] =
                                    f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                            }
                            // `parseUint16`: the half's bits as they are.
                            (_, true) => halves[out] = u16::from_le_bytes([bytes[0], bytes[1]]),
                            // `parseFloat16`: `DataUtils.fromHalfFloat(
                            // parseUint16() )`.
                            (_, false) => {
                                floats[out] =
                                    from_half_float(u16::from_le_bytes([bytes[0], bytes[1]]));
                            }
                        }
                    }
                }
            }
        }

        Ok(ExrTexData {
            width: width as u32,
            height: height as u32,
            compression,
            channels,
            data: if half {
                ExrData::HalfFloat(halves)
            } else {
                ExrData::Float(floats)
            },
        })
    }
}

/// `decodeChannels = { R: 0, G: 1, B: 2, A: 3 }`.
fn rgba_slot(name: &str) -> Option<usize> {
    match name {
        "R" => Some(0),
        "G" => Some(1),
        "B" => Some(2),
        "A" => Some(3),
        _ => None,
    }
}

/// `uncompressZIP()`: `unzlibSync`, then `predictor()` (each byte is the
/// running sum of the deltas, biased by 128), then `interleaveScalar()` (the
/// first half of the bytes are the even positions, the second half the odd).
fn uncompress_zip(compressed: &[u8]) -> Result<Vec<u8>, Error> {
    let mut raw = miniz_oxide::inflate::decompress_to_vec_zlib(compressed)
        .map_err(|e| exr_error(&format!("a ZIP block does not inflate: {e:?}")))?;
    for t in 1..raw.len() {
        raw[t] = raw[t - 1].wrapping_add(raw[t]).wrapping_sub(128);
    }
    let mut out = vec![0u8; raw.len()];
    let half = raw.len().div_ceil(2);
    for (s, slot) in out.iter_mut().enumerate() {
        *slot = if s % 2 == 0 {
            raw[s / 2]
        } else {
            raw[half + s / 2]
        };
    }
    Ok(out)
}

/// The header attributes this port reads.
#[derive(Default)]
struct PartHeader {
    compression: Option<String>,
    /// `( xMin, yMin, xMax, yMax )`.
    data_window: Option<(i32, i32, i32, i32)>,
    channels: Option<Vec<ExrChannel>>,
}

/// `parsePartHeader()`: name, type, size, value, until an empty name. The
/// attributes this port has no use for are skipped by their size, as
/// three's `parseValue()` skips the types it does not know.
fn parse_part_header(reader: &mut Reader) -> Result<PartHeader, Error> {
    let mut header = PartHeader::default();
    loop {
        let name = reader.cstring()?;
        if name.is_empty() {
            break;
        }
        let kind = reader.cstring()?;
        let size = reader.u32()? as usize;
        let start = reader.offset;
        match (name.as_str(), kind.as_str()) {
            ("compression", "compression") => {
                let code = reader.u8_at(start)? as usize;
                header.compression = Some(
                    COMPRESSIONS
                        .get(code)
                        .ok_or_else(|| exr_error(&format!("unknown compression code {code}")))?
                        .to_string(),
                );
            }
            ("dataWindow", "box2i") => {
                let mut r = Reader {
                    buffer: reader.buffer,
                    offset: start,
                };
                header.data_window = Some((r.i32()?, r.i32()?, r.i32()?, r.i32()?));
            }
            ("channels", "chlist") => {
                // `parseChlist()`: entries until one byte before the end.
                let mut r = Reader {
                    buffer: reader.buffer,
                    offset: start,
                };
                let mut channels = Vec::new();
                while r.offset < start + size - 1 {
                    let name = r.cstring()?;
                    let pixel_type = r.i32()?;
                    // pLinear, three reserved bytes, xSampling, ySampling.
                    r.offset += 1 + 3 + 2 * INT32_SIZE;
                    channels.push(ExrChannel { name, pixel_type });
                }
                header.channels = Some(channels);
            }
            _ => {}
        }
        reader.offset = start
            .checked_add(size)
            .filter(|&end| end <= reader.buffer.len())
            .ok_or_else(|| exr_error("an attribute runs past the end of the file"))?;
    }
    Ok(header)
}

/// A little-endian cursor over the file, `offset.value` in three's code.
struct Reader<'a> {
    buffer: &'a [u8],
    offset: usize,
}

impl Reader<'_> {
    fn bytes<const N: usize>(&self, at: usize) -> Result<[u8; N], Error> {
        self.buffer
            .get(at..at + N)
            .and_then(|b| b.try_into().ok())
            .ok_or_else(|| exr_error("the file ends early"))
    }

    fn u8_at(&self, at: usize) -> Result<u8, Error> {
        Ok(self.bytes::<1>(at)?[0])
    }

    fn u32_at(&self, at: usize) -> Result<u32, Error> {
        Ok(u32::from_le_bytes(self.bytes(at)?))
    }

    fn u32(&mut self) -> Result<u32, Error> {
        let value = self.u32_at(self.offset)?;
        self.offset += INT32_SIZE;
        Ok(value)
    }

    fn i32(&mut self) -> Result<i32, Error> {
        let value = i32::from_le_bytes(self.bytes(self.offset)?);
        self.offset += INT32_SIZE;
        Ok(value)
    }

    /// `parseNullTerminatedString()`.
    fn cstring(&mut self) -> Result<String, Error> {
        let rest = self.buffer.get(self.offset..).unwrap_or(&[]);
        let end = rest
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| exr_error("a header string has no terminator"))?;
        let value = String::from_utf8_lossy(&rest[..end]).into_owned();
        self.offset += end + 1;
        Ok(value)
    }
}

fn exr_error(reason: &str) -> Error {
    Error::Exr {
        reason: reason.to_string(),
    }
}

fn unsupported(what: &'static str, value: &str) -> Error {
    Error::UnsupportedFormat {
        what,
        value: value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `predictor()` then `interleaveScalar()` on a hand-made block, against
    /// three's loops written out by hand (odd length, so the second half is
    /// one shorter).
    #[test]
    fn zip_block_reverts_the_predictor_and_interleaves() {
        let raw = [10u8, 130, 126, 128, 255];
        let compressed = miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6);
        // predictor: 10, 10+130-128=12, 12+126-128=10, 10+128-128=10, 10+255-128=137.
        // interleave: halves [10, 12, 10] and [10, 137] -> 10, 10, 12, 137, 10.
        assert_eq!(
            uncompress_zip(&compressed).unwrap(),
            vec![10, 10, 12, 137, 10]
        );
    }

    #[test]
    fn a_file_without_the_magic_number_is_threes_error() {
        let error = ExrLoader::new().parse(&[0u8; 16]).unwrap_err();
        assert_eq!(
            error.to_string(),
            "THREE.EXRLoader: Provided file doesn't appear to be in OpenEXR format."
        );
    }

    #[test]
    fn only_half_and_float_types_are_legal() {
        let mut loader = ExrLoader::new();
        assert!(loader.set_data_type(TextureType::UnsignedByte).is_err());
        assert!(loader.set_data_type(TextureType::Float).is_ok());
        assert_eq!(loader.data_type(), TextureType::Float);
    }
}
