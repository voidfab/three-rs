//! Grades [`three_rs::addons::grounded_skybox`] against three.js'
//! `examples/jsm/objects/GroundedSkybox.js` itself.
//!
//! `tools/grounded_skybox_reference.mjs` builds three's `GroundedSkybox`
//! under node for a small skybox (its whole position array) and for
//! `webgpu_materials_envmaps_groundprojected`'s height 15 and radius 100 at
//! the default resolution 128 (counts, the position sum and every 37th
//! value), records the constructor's three refusals, and writes it all to
//! `tests/fixtures/grounded_skybox.json`. This file builds the same skyboxes
//! through the port and asserts every number matches.
//!
//! The fixture is committed, so the comparison runs everywhere. Where there is
//! also a three.js checkout and node, the script is run again into a scratch
//! file and the port is held to that too.
//!
//! `getGroundProjectedNormal`, the per-fragment form, is graded by the page
//! (`webgpu_materials_envmaps_groundprojected` in `tests/e2e/main.rs`).

use std::path::{Path, PathBuf};
use std::process::Command;

use three_rs::addons::grounded_skybox::{grounded_skybox, grounded_skybox_geometry, NotPositive};
use three_rs::core::BufferGeometry;
use three_rs::Texture;

/// How close a vertex value has to be. Both sides compute the sphere and the
/// floor squash in f64 and store `f32`; the slack is a last-bit difference in
/// `sin` / `cos` between V8 and Rust's libm that rounds to a neighbouring
/// `f32` (at radius 100, an `f32` ulp is about 8e-6).
const VALUE_TOLERANCE: f64 = 2e-5;

/// How close a sum over a whole array has to be: tens of thousands of values,
/// each within [`VALUE_TOLERANCE`], most of them exactly equal.
const SUM_TOLERANCE: f64 = 1e-2;

const SCRIPT: &str = "tools/grounded_skybox_reference.mjs";
const FIXTURE: &str = "tests/fixtures/grounded_skybox.json";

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
        .join("examples/jsm/objects/GroundedSkybox.js")
        .exists()
    {
        return skip(&format!(
            "no checkout at {} (set THREE_JS_DIR)",
            three.display()
        ));
    }

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("grounded_skybox.json");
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

fn positions(geometry: &BufferGeometry) -> Vec<f64> {
    geometry
        .get_attribute("position")
        .expect("the skybox has a position attribute")
        .array()
        .iter()
        .map(|&v| f64::from(v))
        .collect()
}

fn index_count(geometry: &BufferGeometry) -> usize {
    match geometry.index.as_ref().expect("SphereGeometry is indexed") {
        three_rs::core::Index::U16(v) => v.len(),
        three_rs::core::Index::U32(v) => v.len(),
    }
}

fn floats(value: &serde_json::Value, origin: &str, what: &str) -> Vec<f64> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("{origin}: `{what}` is not an array"))
        .iter()
        .map(|v| v.as_f64().expect("a number"))
        .collect()
}

fn assert_close(name: &str, origin: &str, what: &str, want: &[f64], got: &[f64]) {
    assert_eq!(
        want.len(),
        got.len(),
        "{name}: {what} length against {origin}"
    );
    for (i, (w, g)) in want.iter().zip(got).enumerate() {
        assert!(
            (w - g).abs() <= VALUE_TOLERANCE,
            "{name}: {what}[{i}] is {g}, {origin} says {w}"
        );
    }
}

fn assert_matches(origin: &str, reference: &serde_json::Value) {
    let stride = reference["stride"].as_u64().expect("stride") as usize;
    for name in ["small", "page"] {
        let want = &reference["scenarios"][name];
        let height = want["height"].as_f64().unwrap();
        let radius = want["radius"].as_f64().unwrap();
        let resolution = want["resolution"].as_u64().unwrap() as usize;

        let geometry = grounded_skybox_geometry(height, radius, resolution)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let position = positions(&geometry);

        assert_eq!(
            position.len() / 3,
            want["count"].as_u64().unwrap() as usize,
            "{name}: vertex count against {origin}"
        );
        assert_eq!(
            index_count(&geometry),
            want["indexCount"].as_u64().unwrap() as usize,
            "{name}: index count against {origin}"
        );

        let sum: f64 = position.iter().sum();
        let want_sum = want["positionSum"].as_f64().unwrap();
        assert!(
            (sum - want_sum).abs() <= SUM_TOLERANCE,
            "{name}: position sum is {sum}, {origin} says {want_sum}"
        );

        if want.get("position").is_some() {
            let expected = floats(&want["position"], origin, "position");
            assert_close(name, origin, "position", &expected, &position);
        } else {
            let expected = floats(&want["positionSamples"], origin, "positionSamples");
            let actual: Vec<f64> = position.iter().step_by(stride).copied().collect();
            assert_close(name, origin, "position samples", &expected, &actual);
        }

        // The mesh: `new MeshBasicMaterial( { map, depthWrite: false } )`.
        let mesh = grounded_skybox(&Texture::new(1, 1, None), height, radius, resolution)
            .expect("the page's numbers are positive");
        let object = mesh.borrow();
        let material = object
            .mesh()
            .and_then(|mesh| mesh.material.as_ref())
            .expect("the skybox has a material");
        assert_eq!(
            material.depth_write,
            want["depthWrite"].as_bool().unwrap(),
            "{name}: depthWrite against {origin}"
        );
        assert!(material.map.is_some(), "{name}: the map is the material's");
    }

    for refusal in reference["refusals"].as_array().expect("refusals") {
        let height = refusal["height"].as_f64().unwrap();
        let radius = refusal["radius"].as_f64().unwrap();
        let resolution = refusal["resolution"].as_f64().unwrap();
        let message = refusal["error"].as_str().expect("three refused");
        let got = grounded_skybox_geometry(height, radius, resolution.max(0.0) as usize);
        assert_eq!(
            got.err(),
            Some(NotPositive),
            "({height}, {radius}, {resolution})"
        );
        assert_eq!(NotPositive.to_string(), message, "the refusal's message");
    }
}

#[test]
fn grounded_skybox_matches_the_committed_fixture() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(root.join(FIXTURE)).expect("the committed fixture");
    assert_matches(FIXTURE, &parse(&text, FIXTURE));
}

#[test]
fn grounded_skybox_matches_three_run_live() {
    if let Some(reference) = live_reference() {
        assert_matches("three.js under node", &reference);
    }
}
