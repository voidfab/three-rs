//! `unzipSync` (`examples/jsm/libs/fflate.module.js`), the zip reader
//! `webgpu_textures_2d-array` unpacks its volume with (TRS4).
//!
//! The archives below are written record by record, the way the zip
//! specification lays them out, so each test says exactly which field it
//! exercises; the last test reads the page's own archive from the three.js
//! checkout.

use three_rs::loaders::{unzip_sync, UnzipError};

/// One entry of a hand-written archive.
struct Entry<'a> {
    name: &'a str,
    method: u16,
    /// The bytes as stored (already compressed for method 8).
    stored: Vec<u8>,
    size: usize,
    /// Extra-field bytes in the local header only: fflate (and this port)
    /// must take the data offset from the local header's own lengths.
    local_extra: usize,
}

fn archive(entries: &[Entry<'_>], comment: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for e in entries {
        let offset = out.len() as u32;
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&[20, 0, 0, 0]); // version, flags
        out.extend_from_slice(&e.method.to_le_bytes());
        out.extend_from_slice(&[0; 8]); // time, date, crc
        out.extend_from_slice(&(e.stored.len() as u32).to_le_bytes());
        out.extend_from_slice(&(e.size as u32).to_le_bytes());
        out.extend_from_slice(&(e.name.len() as u16).to_le_bytes());
        out.extend_from_slice(&(e.local_extra as u16).to_le_bytes());
        out.extend_from_slice(e.name.as_bytes());
        out.extend(std::iter::repeat_n(0xAAu8, e.local_extra));
        out.extend_from_slice(&e.stored);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&[20, 0, 20, 0, 0, 0]); // made by, needed, flags
        central.extend_from_slice(&e.method.to_le_bytes());
        central.extend_from_slice(&[0; 8]);
        central.extend_from_slice(&(e.stored.len() as u32).to_le_bytes());
        central.extend_from_slice(&(e.size as u32).to_le_bytes());
        central.extend_from_slice(&(e.name.len() as u16).to_le_bytes());
        central.extend_from_slice(&[0; 2]); // extra length (central)
        central.extend_from_slice(&[0; 2]); // comment length
        central.extend_from_slice(&[0; 8]); // disk, internal, external attrs
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(e.name.as_bytes());
    }
    let central_offset = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&(comment.len() as u16).to_le_bytes());
    out.extend_from_slice(comment);
    out
}

fn ramp(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i * 7 % 251) as u8).collect()
}

#[test]
fn stored_and_deflated_entries_come_back_by_name() {
    let plain = ramp(5000);
    let deflated = miniz_oxide::deflate::compress_to_vec(&plain, 6);
    assert!(deflated.len() < plain.len());
    let zip = archive(
        &[
            Entry {
                name: "stored.bin",
                method: 0,
                stored: b"three".to_vec(),
                size: 5,
                local_extra: 0,
            },
            Entry {
                name: "volume",
                method: 8,
                stored: deflated,
                size: plain.len(),
                local_extra: 9,
            },
        ],
        b"a trailing archive comment",
    );
    let files = unzip_sync(&zip).unwrap();
    assert_eq!(files.len(), 2);
    assert_eq!(files["stored.bin"], b"three");
    assert_eq!(files["volume"], plain);
}

#[test]
fn an_unknown_method_and_a_missing_directory_are_fflates_errors() {
    let zip = archive(
        &[Entry {
            name: "bzip",
            method: 12,
            stored: vec![1, 2, 3],
            size: 3,
            local_extra: 0,
        }],
        b"",
    );
    assert_eq!(
        unzip_sync(&zip),
        Err(UnzipError::UnknownCompression {
            name: "bzip".into(),
            method: 12
        })
    );
    assert_eq!(
        unzip_sync(b"not a zip archive at all, just text"),
        Err(UnzipError::NoEndOfCentralDirectory)
    );
}

/// The page's own archive: `head256x256x109`, 8-bit, 256 x 256 x 109.
#[test]
fn the_head_volume_of_webgpu_textures_2d_array_unzips() {
    let path = three_rs::testing::three_js_dir().join("examples/textures/3d/head256x256x109.zip");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let files = unzip_sync(&bytes).unwrap();
    let head = &files["head256x256x109"];
    assert_eq!(head.len(), 256 * 256 * 109);
    assert!(head.iter().any(|&v| v > 0), "the volume is not empty");
}
