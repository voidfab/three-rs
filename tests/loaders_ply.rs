//! Grades [`three_rs::loaders::PlyLoader`] against three.js'
//! `examples/jsm/loaders/PLYLoader.js` itself.
//!
//! `tools/ply_reference.mjs` runs three's loader under node over every PLY
//! file the three.js checkout ships (`examples/models/ply/`: ASCII, binary
//! little- and big-endian, `Lucy100k.ply` among them) and over small
//! synthetic files that reach the branches those do not (quads, per-face
//! texture coordinates and colours, `ushort` and `float` colours, a property
//! name mapping, a custom attribute, a truncated body, a binary big-endian
//! file with mixed types), and writes each
//! geometry's attributes (array type, item size, `normalized`, count, sum,
//! samples), index and bounding sphere to `tests/fixtures/ply_loader.json`.
//! This file parses the same inputs through the port and asserts every
//! number matches.
//!
//! The synthetic files' bytes are in the fixture, so that half runs everywhere;
//! the checkout's files are three's assets, not the repository's, so that
//! half runs where a checkout is named (`THREE_JS_DIR`). Where there is also
//! node, the script is run again into a scratch file and the port is held to
//! that too.

use std::path::{Path, PathBuf};
use std::process::Command;

use three_rs::core::{ArrayKind, BufferGeometry, Index};
use three_rs::loaders::PlyLoader;

/// A sum over a whole array: hundreds of thousands of `f32`s summed in f64 in
/// the same order on both sides, so equal but for a parse that lands one
/// `f32` ulp off; the slack covers that.
const SUM_TOLERANCE: f64 = 1e-3;

const SCRIPT: &str = "tools/ply_reference.mjs";
const FIXTURE: &str = "tests/fixtures/ply_loader.json";

fn parse(text: &str, origin: &str) -> serde_json::Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{origin} is not JSON: {e}"))
}

fn skip(reason: &str) -> Option<serde_json::Value> {
    if std::env::var_os("CI").is_some() {
        panic!("the three.js re-run cannot run: {reason}");
    }
    eprintln!("not re-running three.js: {reason}");
    None
}

fn ply_dir() -> PathBuf {
    three_rs::testing::three_js_dir().join("examples/models/ply")
}

fn live_reference() -> Option<serde_json::Value> {
    let three = three_rs::testing::three_js_dir();
    if !three.join("examples/jsm/loaders/PLYLoader.js").exists() {
        return skip(&format!(
            "no checkout at {} (set THREE_JS_DIR)",
            three.display()
        ));
    }

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("ply_loader.json");
    let output = match Command::new("node")
        .arg(root.join(SCRIPT))
        .arg(&three)
        .arg(&out)
        .output()
    {
        Ok(output) => output,
        Err(error) => return skip(&format!("cannot run node ({error})")),
    };
    assert!(
        output.status.success(),
        "the reference script failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = std::fs::read_to_string(&out).expect("the reference script's output");
    Some(parse(&text, "the reference script's output"))
}

/// The JS constructor name of the array the port holds. A `Float64Array` in
/// three is a `Float32Array` here (`PlyLoader`'s module docs).
fn array_name(kind: ArrayKind) -> &'static str {
    match kind {
        ArrayKind::F32 => "Float32Array",
        ArrayKind::I8 => "Int8Array",
        ArrayKind::U8 => "Uint8Array",
        ArrayKind::U8Clamped => "Uint8ClampedArray",
        ArrayKind::I16 => "Int16Array",
        ArrayKind::U16 => "Uint16Array",
        ArrayKind::I32 => "Int32Array",
        ArrayKind::U32 => "Uint32Array",
        ArrayKind::F16 => "Float16 (Uint16Array)",
    }
}

fn samples(values: &[f64], head: usize, stride: usize) -> Vec<(usize, f64)> {
    values
        .iter()
        .enumerate()
        .filter(|(i, _)| *i < head || (i - head).is_multiple_of(stride))
        .map(|(i, &v)| (i, v))
        .collect()
}

fn reference_samples(value: &serde_json::Value) -> Vec<(usize, f64)> {
    value
        .as_array()
        .expect("samples")
        .iter()
        .map(|pair| {
            (
                pair[0].as_u64().unwrap() as usize,
                pair[1].as_f64().unwrap(),
            )
        })
        .collect()
}

/// `want` and `got` as `f32`s when the array is a float one (a JSON number
/// read back can land a last bit off the `f32` three wrote), exactly
/// otherwise.
fn same_value(want: f64, got: f64, float: bool) -> bool {
    if float {
        want as f32 == got as f32
    } else {
        want == got
    }
}

fn assert_values(
    name: &str,
    what: &str,
    want: &serde_json::Value,
    values: &[f64],
    float: bool,
    head: usize,
    stride: usize,
) {
    let sum: f64 = values.iter().sum();
    let want_sum = want["sum"].as_f64().unwrap();
    assert!(
        (sum - want_sum).abs() <= SUM_TOLERANCE * want_sum.abs().max(1.0),
        "{name}: {what} sum is {sum}, three says {want_sum}"
    );
    let expected = reference_samples(&want["samples"]);
    let actual = samples(values, head, stride);
    assert_eq!(expected.len(), actual.len(), "{name}: {what} sample count");
    for ((wi, w), (gi, g)) in expected.iter().zip(&actual) {
        assert_eq!(wi, gi);
        assert!(
            same_value(*w, *g, float),
            "{name}: {what}[{gi}] is {g}, three says {w}"
        );
    }
}

fn assert_geometry(
    name: &str,
    want: &serde_json::Value,
    geometry: &BufferGeometry,
    head: usize,
    stride: usize,
) {
    let attributes: Vec<(&str, &three_rs::core::BufferAttribute)> = geometry.attributes().collect();
    let want_attributes = want["attributes"].as_array().expect("attributes");
    let names: Vec<&str> = attributes.iter().map(|(n, _)| *n).collect();
    let want_names: Vec<&str> = want_attributes
        .iter()
        .map(|a| a["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, want_names, "{name}: attribute names and order");

    for ((attribute_name, attribute), want) in attributes.iter().zip(want_attributes) {
        let what = attribute_name.to_string();
        let data = attribute.data();
        let kind = data.kind();
        let want_array = want["array"].as_str().unwrap();
        let float = kind == ArrayKind::F32;
        if want_array == "Float64Array" {
            assert!(
                float,
                "{name}: {what} is a {} for three's Float64Array",
                array_name(kind)
            );
        } else {
            assert_eq!(array_name(kind), want_array, "{name}: {what} array type");
        }
        assert_eq!(
            attribute.item_size,
            want["itemSize"].as_u64().unwrap() as usize,
            "{name}: {what} itemSize"
        );
        assert_eq!(
            attribute.normalized,
            want["normalized"].as_bool().unwrap(),
            "{name}: {what} normalized"
        );
        assert_eq!(
            attribute.count(),
            want["count"].as_u64().unwrap() as usize,
            "{name}: {what} count"
        );
        let values: Vec<f64> = (0..data.len()).map(|i| data.get(i)).collect();
        assert_values(name, &what, want, &values, float, head, stride);
    }

    match (&geometry.index, want["index"].is_null()) {
        (None, true) => {}
        (Some(index), false) => {
            let want = &want["index"];
            let (array, values): (&str, Vec<f64>) = match index {
                Index::U16(v) => ("Uint16Array", v.iter().map(|&i| f64::from(i)).collect()),
                Index::U32(v) => ("Uint32Array", v.iter().map(|&i| f64::from(i)).collect()),
            };
            assert_eq!(
                array,
                want["array"].as_str().unwrap(),
                "{name}: index array type"
            );
            assert_eq!(
                values.len(),
                want["count"].as_u64().unwrap() as usize,
                "{name}: index count"
            );
            assert_values(name, "index", want, &values, false, head, stride);
        }
        (got, _) => panic!("{name}: index is {got:?}, three says {}", want["index"]),
    }

    let sphere = geometry
        .compute_bounding_sphere()
        .unwrap_or_else(|| panic!("{name}: no bounding sphere"));
    let want_sphere = &want["boundingSphere"];
    let center = [sphere.center.x, sphere.center.y, sphere.center.z];
    for (i, c) in center.iter().enumerate() {
        let w = want_sphere["center"][i].as_f64().unwrap();
        assert!(
            (c - w).abs() <= 1e-6 * w.abs().max(1.0),
            "{name}: sphere centre[{i}] is {c}, three says {w}"
        );
    }
    let radius = want_sphere["radius"].as_f64().unwrap();
    assert!(
        (sphere.radius - radius).abs() <= 1e-6 * radius.max(1.0),
        "{name}: sphere radius is {}, three says {radius}",
        sphere.radius
    );
}

fn loader_for(spec: &serde_json::Value) -> PlyLoader {
    let mut loader = PlyLoader::new();
    if let Some(mapping) = spec["propertyNameMapping"].as_object() {
        loader.set_property_name_mapping(
            mapping
                .iter()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_string())),
        );
    }
    if let Some(mapping) = spec["customPropertyMapping"].as_object() {
        loader.set_custom_property_name_mapping(mapping.iter().map(|(k, v)| {
            (
                k.clone(),
                v.as_array()
                    .unwrap()
                    .iter()
                    .map(|n| n.as_str().unwrap().to_string())
                    .collect::<Vec<_>>(),
            )
        }));
    }
    loader
}

fn from_hex(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex"))
        .collect()
}

fn assert_synthetic(origin: &str, reference: &serde_json::Value) {
    let head = reference["head"].as_u64().unwrap() as usize;
    let stride = reference["stride"].as_u64().unwrap() as usize;
    let synthetic = reference["synthetic"].as_object().expect("synthetic");
    assert!(!synthetic.is_empty(), "{origin} has no synthetic files");
    for (name, spec) in synthetic {
        // A text file is stored as its text; a binary one as hex.
        let bytes = match spec["text"].as_str() {
            Some(text) => text.as_bytes().to_vec(),
            None => from_hex(spec["hex"].as_str().expect("text or hex")),
        };
        let geometry = loader_for(spec)
            .parse(&bytes)
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_geometry(
            &format!("{origin}: {name}"),
            &spec["geometry"],
            &geometry,
            head,
            stride,
        );
    }
}

fn assert_files(origin: &str, reference: &serde_json::Value) -> usize {
    let head = reference["head"].as_u64().unwrap() as usize;
    let stride = reference["stride"].as_u64().unwrap() as usize;
    let files = reference["files"].as_object().expect("files");
    for (rel, want) in files {
        let geometry = PlyLoader::new()
            .load(ply_dir().join(rel))
            .unwrap_or_else(|e| panic!("{rel}: {e:?}"));
        assert_geometry(&format!("{origin}: {rel}"), want, &geometry, head, stride);
    }
    files.len()
}

fn committed() -> serde_json::Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(root.join(FIXTURE)).expect("the committed fixture");
    parse(&text, FIXTURE)
}

#[test]
fn ply_synthetic_files_match_the_committed_fixture() {
    assert_synthetic(FIXTURE, &committed());
}

#[test]
fn ply_checkout_files_match_the_committed_fixture() {
    if !ply_dir().join("binary/Lucy100k.ply").exists() {
        if std::env::var_os("CI").is_some() {
            panic!(
                "no three.js checkout's PLY files at {}",
                ply_dir().display()
            );
        }
        eprintln!(
            "no three.js checkout's PLY files at {}",
            ply_dir().display()
        );
        return;
    }
    let n = assert_files(FIXTURE, &committed());
    assert!(n >= 1, "the fixture records no checkout files");
}

#[test]
fn ply_matches_three_run_live() {
    if let Some(reference) = live_reference() {
        assert_synthetic("three.js under node", &reference);
        assert_files("three.js under node", &reference);
    }
}
