//! Ported from fflate 0.8.2 (MIT); see `THIRD_PARTY_NOTICES.md`.
//!
//! Port of `unzipSync` from `three.js/examples/jsm/libs/fflate.module.js` —
//! the zip reader `webgpu_textures_2d-array` unpacks its volume with
//! (`unzipSync( new Uint8Array( data ) )[ 'head256x256x109' ]`).
//!
//! fflate's reader walks the archive from its end: the end-of-central-
//! directory record gives the entry count and where the central directory
//! starts, each central record gives an entry's name, compression method,
//! sizes and local-header offset, and the local header's own name and extra
//! lengths give where the data starts. Method 0 is stored, method 8 is raw
//! DEFLATE, and anything else is fflate's `unknown compression type` error.
//! The inflate is `miniz_oxide`'s (MIT / Zlib / Apache-2.0, already in the
//! tree through `png`'s and `flate2`'s dependencies), not a port of fflate's
//! own inflater: DEFLATE is one bit-exact format, so the bytes out are the
//! same.
//!
//! Not ported: fflate's ZIP64 records (an archive over 4 GiB or 65535
//! entries; none of three's examples is one) and its `filter` option. A
//! ZIP64 archive is refused, not misread.

use std::collections::BTreeMap;
use std::fmt;

/// Why [`unzip_sync`] refused an archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnzipError {
    /// No end-of-central-directory record in the archive's last 65557 bytes:
    /// fflate's `invalid zip data`.
    NoEndOfCentralDirectory,
    /// A record runs past the end of the archive, or its signature is wrong.
    Truncated(&'static str),
    /// The archive uses ZIP64 records, which this port does not read.
    Zip64,
    /// fflate's `unknown compression type <n>`: neither stored (0) nor
    /// DEFLATE (8).
    UnknownCompression {
        /// The entry's name.
        name: String,
        /// Its compression method.
        method: u16,
    },
    /// The DEFLATE stream of an entry did not inflate, or inflated to a size
    /// other than its central record's.
    Inflate {
        /// The entry's name.
        name: String,
        /// What went wrong.
        why: String,
    },
}

impl fmt::Display for UnzipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UnzipError::NoEndOfCentralDirectory => write!(f, "invalid zip data"),
            UnzipError::Truncated(what) => write!(f, "invalid zip data: {what}"),
            UnzipError::Zip64 => write!(f, "ZIP64 archives are not supported"),
            UnzipError::UnknownCompression { name, method } => {
                write!(f, "unknown compression type {method} ({name})")
            }
            UnzipError::Inflate { name, why } => write!(f, "{name}: {why}"),
        }
    }
}

impl std::error::Error for UnzipError {}

const EOCD: u32 = 0x0605_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const LOCAL: u32 = 0x0403_4b50;

fn u16_at(data: &[u8], at: usize, what: &'static str) -> Result<u16, UnzipError> {
    data.get(at..at + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .ok_or(UnzipError::Truncated(what))
}

fn u32_at(data: &[u8], at: usize, what: &'static str) -> Result<u32, UnzipError> {
    data.get(at..at + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or(UnzipError::Truncated(what))
}

/// `unzipSync( data )` — every entry of a zip archive, by name, inflated.
///
/// fflate returns an object keyed by file name; a `BTreeMap` keeps the same
/// lookup (`zip[ 'head256x256x109' ]` is `zip["head256x256x109"]`). Names are
/// decoded as UTF-8 (fflate's `strFromU8` with the UTF-8 flag, latin-1
/// without it; the two agree on ASCII names, which is all three's archives
/// carry), lossily if they are not.
pub fn unzip_sync(data: &[u8]) -> Result<BTreeMap<String, Vec<u8>>, UnzipError> {
    // `var e = data.length - 22; for (; b4(data, e) != 0x6054B50; --e) { if (!e
    // || data.length - e > 65558) err(13); }`: the record is 22 bytes plus a
    // comment of at most 65535.
    if data.len() < 22 {
        return Err(UnzipError::NoEndOfCentralDirectory);
    }
    let mut end = data.len() - 22;
    loop {
        if u32_at(data, end, "end of central directory")? == EOCD {
            break;
        }
        if end == 0 || data.len() - end > 65558 {
            return Err(UnzipError::NoEndOfCentralDirectory);
        }
        end -= 1;
    }
    let count = u16_at(data, end + 8, "entry count")?;
    let central_offset = u32_at(data, end + 16, "central directory offset")?;
    if count == 0xffff || central_offset == 0xffff_ffff {
        return Err(UnzipError::Zip64);
    }

    let mut files = BTreeMap::new();
    let mut at = central_offset as usize;
    for _ in 0..count {
        if u32_at(data, at, "central record")? != CENTRAL {
            return Err(UnzipError::Truncated("central record signature"));
        }
        let method = u16_at(data, at + 10, "compression method")?;
        let compressed = u32_at(data, at + 20, "compressed size")? as usize;
        let size = u32_at(data, at + 24, "uncompressed size")? as usize;
        let name_len = u16_at(data, at + 28, "name length")? as usize;
        let extra_len = u16_at(data, at + 30, "extra length")? as usize;
        let comment_len = u16_at(data, at + 32, "comment length")? as usize;
        let local = u32_at(data, at + 42, "local header offset")? as usize;
        if compressed == 0xffff_ffff || size == 0xffff_ffff || local == 0xffff_ffff {
            return Err(UnzipError::Zip64);
        }
        let name_bytes = data
            .get(at + 46..at + 46 + name_len)
            .ok_or(UnzipError::Truncated("entry name"))?;
        let name = String::from_utf8_lossy(name_bytes).into_owned();
        at += 46 + name_len + extra_len + comment_len;

        // The local header repeats the name and carries its own extra field,
        // whose length may differ from the central one's.
        if u32_at(data, local, "local header")? != LOCAL {
            return Err(UnzipError::Truncated("local header signature"));
        }
        let local_name = u16_at(data, local + 26, "local name length")? as usize;
        let local_extra = u16_at(data, local + 28, "local extra length")? as usize;
        let start = local + 30 + local_name + local_extra;
        let stream = data
            .get(start..start + compressed)
            .ok_or(UnzipError::Truncated("entry data"))?;

        let bytes = match method {
            0 => stream.to_vec(),
            8 => miniz_oxide::inflate::decompress_to_vec(stream).map_err(|e| {
                UnzipError::Inflate {
                    name: name.clone(),
                    why: format!("{e:?}"),
                }
            })?,
            method => return Err(UnzipError::UnknownCompression { name, method }),
        };
        if bytes.len() != size {
            return Err(UnzipError::Inflate {
                name,
                why: format!("{} bytes, the central record says {size}", bytes.len()),
            });
        }
        files.insert(name, bytes);
    }
    Ok(files)
}
