//! Grades [`three_rs::addons::texture_helper`] against three.js'
//! `examples/jsm/helpers/TextureHelperGPU.js` itself.
//!
//! `tools/texture_helper_reference.mjs` runs three's helper under node for six
//! textures — a 3-layer array texture, a 3-slice 3D texture, the array with
//! `flipY`, a 109-layer array (`webgpu_rendertarget_2d-array_3d`'s), a plain
//! 2D texture and a cube texture — and records the merged geometry in full,
//! its draw groups, and the material's `side`, `transparent`, name and alpha
//! in `tests/fixtures/texture_helper.json`. This file builds the same
//! textures, runs the port's helper and holds every float to three's `f32`s.
//!
//! The fixture is committed, so the comparison runs everywhere. Where there is
//! also a three.js checkout and node, the script is run again into a scratch
//! file and the port is held to that too.

use std::path::{Path, PathBuf};
use std::process::Command;

use three_rs::addons::texture_helper::TextureHelper;
use three_rs::core::Index;
use three_rs::materials::Side;
use three_rs::textures::{CubeTexture, Data3DTexture, Texture};

const SCRIPT: &str = "tools/texture_helper_reference.mjs";
const FIXTURE: &str = "tests/fixtures/texture_helper.json";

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

fn live_reference() -> Option<serde_json::Value> {
    let three = three_rs::testing::three_js_dir();
    if !three
        .join("examples/jsm/helpers/TextureHelperGPU.js")
        .exists()
    {
        return skip(&format!(
            "no checkout at {} (set THREE_JS_DIR)",
            three.display()
        ));
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("texture_helper.json");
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

fn numbers(value: &serde_json::Value, what: &str) -> Vec<f64> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("`{what}` is not an array"))
        .iter()
        .map(|v| v.as_f64().expect("a number"))
        .collect()
}

/// A 4 x 2 array texture of `depth` layers, as the script's `array()`.
fn array(depth: u32, flip_y: bool) -> Texture {
    let texture = Texture::data_array_r8(4, 2, depth, &vec![0; (4 * 2 * depth) as usize]);
    texture.set_flip_y(flip_y);
    texture
}

/// The script's six scenarios: the helper and its `( width, height, depth )`.
fn scenarios() -> Vec<(&'static str, TextureHelper)> {
    let box_depth = 109.0 / 20.0;
    let plain = Texture::new(4, 2, Some(vec![0; 4 * 2 * 4]));
    // `new DataTexture()`: `flipY = false`.
    plain.set_flip_y(false);
    vec![
        (
            "array",
            TextureHelper::new(&array(3, false), 10.0, 10.0, box_depth),
        ),
        (
            "volume",
            TextureHelper::new(
                &Data3DTexture::new(vec![0; 4 * 2 * 3], 4, 2, 3, wgpu::TextureFormat::R8Unorm),
                10.0,
                10.0,
                box_depth,
            ),
        ),
        (
            "array_flip",
            TextureHelper::new(&array(3, true), 10.0, 10.0, box_depth),
        ),
        (
            "deep",
            TextureHelper::new(&array(109, false), 10.0, 10.0, box_depth),
        ),
        ("plain", TextureHelper::new(&plain, 2.0, 3.0, 1.0)),
        (
            "cube",
            TextureHelper::new(&CubeTexture::new(Vec::new()), 2.0, 3.0, 4.0),
        ),
    ]
}

fn assert_matches(origin: &str, reference: &serde_json::Value) {
    let scenarios = scenarios();
    let names: Vec<&str> = reference
        .as_object()
        .unwrap_or_else(|| panic!("{origin} is not an object"))
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        names.len(),
        scenarios.len(),
        "{origin}: scenarios {names:?}"
    );

    for (name, helper) in &scenarios {
        let want = &reference[*name];
        let object = helper.node.borrow();
        assert_eq!(object.object_type, want["type"].as_str().unwrap(), "{name}");
        let mesh = object.mesh().expect("the helper is a mesh");
        let material = mesh.material.as_ref().expect("the helper's material");
        assert_eq!(material.name, want["name"].as_str().unwrap(), "{name}");
        // `DoubleSide` is 2.
        assert_eq!(want["side"].as_u64(), Some(2), "{origin} {name}");
        assert_eq!(material.side, Side::Double, "{name}");
        assert_eq!(
            material.transparent,
            want["transparent"].as_bool().unwrap(),
            "{name}"
        );
        assert_eq!(
            helper.texture.alpha(),
            want["alpha"].as_f64().unwrap(),
            "{origin} {name}: alpha"
        );

        let geometry = &mesh.geometry;
        let attributes = want["attributes"].as_object().unwrap();
        let ours: Vec<&str> = geometry.attributes().map(|(n, _)| n).collect();
        let mut theirs: Vec<&str> = attributes.keys().map(String::as_str).collect();
        theirs.sort_unstable();
        let mut sorted = ours.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, theirs, "{origin} {name}: attribute names");
        for (key, attribute) in attributes {
            let got = geometry.get_attribute(key).unwrap();
            assert_eq!(
                got.item_size as u64,
                attribute["itemSize"].as_u64().unwrap(),
                "{name}.{key}"
            );
            let got: Vec<f64> = got.array().iter().map(|&v| f64::from(v)).collect();
            let want = numbers(&attribute["array"], key);
            assert_eq!(got.len(), want.len(), "{origin} {name}.{key}: length");
            for (i, (g, w)) in got.iter().zip(&want).enumerate() {
                assert!(
                    (g - w).abs() <= 1e-6,
                    "{origin} {name}.{key}[{i}]: {g} != three's {w}"
                );
            }
        }

        let index: Vec<u64> = match geometry.index.as_ref() {
            Some(Index::U16(v)) => v.iter().map(|&i| u64::from(i)).collect(),
            Some(Index::U32(v)) => v.iter().map(|&i| u64::from(i)).collect(),
            None => Vec::new(),
        };
        let want_index: Vec<u64> = want["index"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap())
            .collect();
        assert_eq!(index, want_index, "{origin} {name}: index");

        let groups: Vec<(u64, u64, u64)> = geometry
            .groups
            .iter()
            .map(|g| (g.start as u64, g.count as u64, g.material_index as u64))
            .collect();
        let want_groups: Vec<(u64, u64, u64)> = want["groups"]
            .as_array()
            .unwrap()
            .iter()
            .map(|g| {
                (
                    g["start"].as_u64().unwrap(),
                    g["count"].as_u64().unwrap(),
                    g["materialIndex"].as_u64().unwrap(),
                )
            })
            .collect();
        assert_eq!(groups, want_groups, "{origin} {name}: groups");
    }
}

#[test]
fn texture_helpers_match_the_committed_fixture() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(root.join(FIXTURE)).expect("the committed fixture");
    assert_matches(FIXTURE, &parse(&text, FIXTURE));
}

#[test]
fn texture_helpers_match_three_js_run_now() {
    if let Some(reference) = live_reference() {
        assert_matches("three.js run now", &reference);
    }
}
