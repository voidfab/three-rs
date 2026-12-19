//! `EXRLoader` against three.js' own `EXRLoader`, byte for byte.
//!
//! `tools/exr_reference.mjs` runs three's loader under node — its fflate
//! `unzlibSync`, its predictor and interleave, its `DataUtils.toHalfFloat` —
//! over one `.exr` file for one data type, and writes what `parse()`
//! returns: compression, channels, size, format, type, colour space,
//! filters, `flipY`, and the texels' bytes. Each case here parses the same
//! file with [`ExrLoader`] set to the same type and asserts every one of
//! those fields is equal and the texels identical. There is no tolerance:
//! a texel that is not bit-exact is a failure, and its index is in the
//! message.
//!
//! The inputs are every `.exr` in the three.js examples (three at r187:
//! `textures/matcaps/040full.exr`, `textures/memorial.exr`,
//! `textures/piz_compressed.exr`), each as `HalfFloatType` (the loader's
//! default, what `webgpu_materials_matcap` loads) and `FloatType`. The port
//! reads ZIP-compressed `FLOAT` scanline files, the matcap's kind, and
//! PIZ-compressed `HALF` ones, memorial.exr's (`webgl_loader_texture_exr`)
//! and piz_compressed.exr's; a file in any other compression must be refused with
//! [`Error::UnsupportedFormat`] naming that compression — never decoded to
//! something else. At least one file must be compared byte for byte, so the
//! test cannot pass by refusing everything.
//!
//! Skipped, with a note, when there is no three.js checkout or no node.

use std::path::{Path, PathBuf};
use std::process::Command;

use three_rs::loaders::{ExrData, ExrLoader};
use three_rs::textures::TextureType;
use three_rs::Error;

/// The compressions [`ExrLoader`] reads.
const PORTED: [&str; 2] = ["ZIP_COMPRESSION", "PIZ_COMPRESSION"];

/// Where a case's oracle output goes; removed once the case is compared.
fn scratch(label: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("exr_loader")
        .join(label.replace(['/', ' '], "_"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Whether node and the checkout are there at all; the reason if not.
fn skip_reason() -> Option<String> {
    let three = three_rs::testing::three_js_dir();
    if !three.join("examples/jsm/loaders/EXRLoader.js").exists() {
        return Some(format!(
            "no three.js checkout at {} (set THREE_JS_DIR)",
            three.display()
        ));
    }
    if !three.join("build/three.module.js").exists() {
        return Some(format!("no build/three.module.js in {}", three.display()));
    }
    match Command::new("node").arg("--version").output() {
        Ok(output) if output.status.success() => None,
        Ok(_) | Err(_) => Some("cannot run node".to_string()),
    }
}

/// Every `.exr` under `examples/`, sorted.
fn exr_files() -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "exr") {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    walk(
        &three_rs::testing::three_js_dir().join("examples"),
        &mut out,
    );
    out.sort();
    out
}

/// Runs the reference over one file into `out`.
fn reference(file: &Path, kind: &str, out: &Path) {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/exr_reference.mjs");
    let output = Command::new("node")
        .arg(&script)
        .arg(three_rs::testing::three_js_dir())
        .arg(file)
        .arg(out)
        .arg(kind)
        .output()
        .expect("node ran a moment ago");
    assert!(
        output.status.success(),
        "{} ({kind}): the reference failed:\n{}",
        file.display(),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// One file in one type against the reference in `dir`. Returns the
/// failures, and whether the file was compared byte for byte.
fn case(file: &Path, kind: &str, dir: &Path) -> (Vec<String>, bool) {
    let label = format!(
        "{} ({kind})",
        file.strip_prefix(three_rs::testing::three_js_dir())
            .unwrap_or(file)
            .display()
    );
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("texture.json")).unwrap()).unwrap();
    let compression = json["compression"].as_str().unwrap_or("").to_string();

    let mut loader = ExrLoader::new();
    loader
        .set_data_type(match kind {
            "half" => TextureType::HalfFloat,
            _ => TextureType::Float,
        })
        .unwrap();
    let parsed = loader.parse(&std::fs::read(file).unwrap());

    let mut failures = Vec::new();
    if let Some(error) = json["error"].as_str() {
        // Three refuses it too: so must the port.
        if parsed.is_ok() {
            failures.push(format!(
                "{label}: three refuses it ({error}), the port parsed it"
            ));
        }
        return (failures, false);
    }
    if !PORTED.contains(&compression.as_str()) {
        match parsed {
            Err(Error::UnsupportedFormat { what, value }) if value == compression => {
                assert_eq!(what, "EXR compression");
            }
            other => failures.push(format!(
                "{label}: {compression} is not ported, so it must be refused naming it; got {other:?}"
            )),
        }
        return (failures, false);
    }
    let got = match parsed {
        Ok(got) => got,
        Err(error) => {
            failures.push(format!("{label}: three reads it, the port says {error}"));
            return (failures, false);
        }
    };

    let mut field = |name: &str, want: serde_json::Value, have: serde_json::Value| {
        if want != have {
            failures.push(format!("{label}: {name} is {have}, three has {want}"));
        }
    };
    field(
        "compression",
        json["compression"].clone(),
        got.compression.clone().into(),
    );
    field(
        "channels",
        json["channels"].clone(),
        serde_json::Value::Array(
            got.channels
                .iter()
                .map(|c| serde_json::json!({ "name": c.name, "pixelType": c.pixel_type }))
                .collect(),
        ),
    );
    field("width", json["width"].clone(), got.width.into());
    field("height", json["height"].clone(), got.height.into());
    // `RGBAFormat`, `LinearSRGBColorSpace`, `LinearFilter` twice, no mips,
    // `flipY` false: constants of every file the port reads.
    field("format", json["format"].clone(), 1023.into());
    field(
        "type",
        json["type"].clone(),
        match got.data {
            ExrData::HalfFloat(_) => 1016,
            ExrData::Float(_) => 1015,
        }
        .into(),
    );
    field(
        "colorSpace",
        json["colorSpace"].clone(),
        "srgb-linear".into(),
    );
    field("minFilter", json["minFilter"].clone(), 1006.into());
    field("magFilter", json["magFilter"].clone(), 1006.into());
    field(
        "generateMipmaps",
        json["generateMipmaps"].clone(),
        false.into(),
    );
    field("flipY", json["flipY"].clone(), false.into());

    let want = std::fs::read(dir.join("data.bin")).unwrap();
    let have: Vec<u8> = match &got.data {
        ExrData::HalfFloat(data) => data.iter().flat_map(|v| v.to_le_bytes()).collect(),
        ExrData::Float(data) => data.iter().flat_map(|v| v.to_le_bytes()).collect(),
    };
    if want.len() != have.len() {
        failures.push(format!(
            "{label}: {} bytes of texels, three has {}",
            have.len(),
            want.len()
        ));
    } else if let Some(first) = want.iter().zip(&have).position(|(a, b)| a != b) {
        let differing = want.iter().zip(&have).filter(|(a, b)| a != b).count();
        failures.push(format!(
            "{label}: {differing} of {} bytes differ, the first at byte {first} (texel {})",
            want.len(),
            first / if kind == "half" { 8 } else { 16 }
        ));
    }
    (failures, true)
}

#[test]
fn every_exr_in_the_examples_matches_threes_loader() {
    if let Some(reason) = skip_reason() {
        eprintln!("skipping: {reason}");
        return;
    }
    let files = exr_files();
    assert!(!files.is_empty(), "no .exr in the three.js examples");

    let mut failures = Vec::new();
    let mut compared = Vec::new();
    for file in &files {
        for kind in ["half", "float"] {
            let name = file.file_stem().unwrap().to_string_lossy().into_owned();
            let dir = scratch(&format!("{name}-{kind}"));
            reference(file, kind, &dir);
            let (case_failures, byte_for_byte) = case(file, kind, &dir);
            println!(
                "{} ({kind}): {}",
                file.display(),
                if !case_failures.is_empty() {
                    "FAILED"
                } else if byte_for_byte {
                    "identical"
                } else {
                    "refused, as it must be"
                }
            );
            if byte_for_byte && case_failures.is_empty() {
                compared.push(format!("{name} ({kind})"));
            }
            failures.extend(case_failures);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    for file in ["040full", "memorial", "piz_compressed"] {
        for kind in ["half", "float"] {
            assert!(
                compared.contains(&format!("{file} ({kind})")),
                "{file} ({kind}) was not compared byte for byte (compared: {compared:?})"
            );
        }
    }
}
