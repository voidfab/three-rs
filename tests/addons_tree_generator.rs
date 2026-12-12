//! Grades [`three_rs::addons::generators::TreeGenerator`] and
//! [`three_rs::math::math_utils::seeded_random`] against three.js'
//! `examples/jsm/generators/TreeGenerator.js` and `MathUtils.seededRandom`
//! themselves.
//!
//! `tools/tree_generator_reference.mjs` runs the JS under node for three.js'
//! defaults and for the ten trees `webgpu_custom_fog_scattering` grows, and
//! writes each tree's counts, index type, array sums and samples to
//! `tests/fixtures/tree_generator.json`, with the page's `seededRandom`
//! sequence. This file builds the same trees through the port and asserts
//! every number matches.
//!
//! The fixture is committed, so the comparison runs everywhere. Where there is
//! also a three.js checkout and node, the script is run again into a scratch
//! file and the port is held to that too.

use std::path::{Path, PathBuf};
use std::process::Command;

use three_rs::addons::generators::TreeGenerator;
use three_rs::core::{BufferGeometry, Index};
use three_rs::math::math_utils::seeded_random;

/// How close a vertex value has to be. Both sides do the branch walk in f64
/// in the same order and store `f32`; the slack is a last-bit difference in
/// `pow` / `sin` / `cos` between V8 and Rust's libm that rounds to a
/// neighbouring `f32`.
const VALUE_TOLERANCE: f64 = 1e-6;

/// How close a sum over a whole array has to be: a few thousand values, each
/// within [`VALUE_TOLERANCE`].
const SUM_TOLERANCE: f64 = 1e-3;

const SCRIPT: &str = "tools/tree_generator_reference.mjs";
const FIXTURE: &str = "tests/fixtures/tree_generator.json";

const HEAD: usize = 60;
const STRIDE: usize = 37;

/// `webgpu_custom_fog_scattering`'s generator, verbatim.
fn page_generator() -> TreeGenerator {
    let mut generator = TreeGenerator::new(None);
    generator
        .set_taper(0.94)
        .set_taper_curve(0.85)
        .set_levels(5)
        .set_branch_angle(vec![62.0, 46.0, 38.0, 32.0])
        .set_angle_variance(24.0)
        .set_length_ratio(0.62)
        .set_length_variance(0.3)
        .set_branch_length_falloff(0.45)
        .set_min_length(0.04)
        .set_droop(0.08)
        .set_up_pull(0.18)
        .set_gnarl(vec![0.045, 0.13, 0.2, 0.26, 0.3])
        .set_section_length(0.26)
        .set_radial_segments(7)
        .set_radius_exponent(2.0)
        .set_min_radius(0.0007)
        .set_root_flare(0.5)
        .set_flare_frac(0.12)
        .set_child_start(0.22);
    generator
}

fn trees() -> Vec<(String, BufferGeometry)> {
    let mut out = vec![(
        "defaults".to_string(),
        TreeGenerator::new(None).build_geometry(),
    )];
    let mut generator = page_generator();
    for v in 0..10u32 {
        let v_f = f64::from(v);
        let geometry = generator
            .set_seed(v + 1)
            .set_trunk_length(3.4 + v_f * 0.16)
            .set_trunk_radius(0.065 + v_f * 0.004)
            .set_children(vec![7 + v % 3, 4, 3, 1])
            .set_trunk_clear(0.38 + f64::from(v % 4) * 0.05)
            .build_geometry();
        out.push((format!("page_v{v}"), geometry));
    }
    out
}

fn parse(text: &str, origin: &str) -> serde_json::Map<String, serde_json::Value> {
    let json: serde_json::Value =
        serde_json::from_str(text).unwrap_or_else(|e| panic!("{origin} is not JSON: {e}"));
    json.as_object()
        .unwrap_or_else(|| panic!("{origin} is not a JSON object"))
        .clone()
}

fn skip(reason: &str) -> Option<serde_json::Map<String, serde_json::Value>> {
    if std::env::var_os("CI").is_some() {
        panic!("the three.js re-run cannot run: {reason}");
    }
    eprintln!("not re-running three.js: {reason}");
    None
}

fn live_reference() -> Option<serde_json::Map<String, serde_json::Value>> {
    let three = three_rs::testing::three_js_dir();
    if !three
        .join("examples/jsm/generators/TreeGenerator.js")
        .exists()
    {
        return skip(&format!(
            "no checkout at {} (set THREE_JS_DIR)",
            three.display()
        ));
    }

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("tree_generator.json");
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

fn samples(array: &[f64]) -> Vec<(usize, f64)> {
    array
        .iter()
        .enumerate()
        .filter(|(i, _)| *i < HEAD || (i - HEAD).is_multiple_of(STRIDE))
        .map(|(i, &v)| (i, v))
        .collect()
}

fn reference_samples(value: &serde_json::Value, origin: &str, what: &str) -> Vec<(usize, f64)> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("{origin}: `{what}` is not an array"))
        .iter()
        .map(|pair| {
            (
                pair[0].as_u64().expect("sample index") as usize,
                pair[1].as_f64().expect("sample value"),
            )
        })
        .collect()
}

fn floats(geometry: &BufferGeometry, name: &str) -> Vec<f64> {
    geometry
        .get_attribute(name)
        .unwrap_or_else(|| panic!("the tree has no `{name}`"))
        .array()
        .iter()
        .map(|&v| f64::from(v))
        .collect()
}

fn assert_tree(origin: &str, name: &str, want: &serde_json::Value, geometry: &BufferGeometry) {
    let position = floats(geometry, "position");
    let normal = floats(geometry, "normal");
    let index = geometry.index.as_ref().expect("the tree is indexed");
    let (index_type, index_values): (&str, Vec<f64>) = match index {
        Index::U16(v) => ("Uint16Array", v.iter().map(|&i| f64::from(i)).collect()),
        Index::U32(v) => ("Uint32Array", v.iter().map(|&i| f64::from(i)).collect()),
    };

    let count = |key: &str| {
        want[key]
            .as_u64()
            .unwrap_or_else(|| panic!("{origin}: {name}.{key}")) as usize
    };
    assert_eq!(
        position.len() / 3,
        count("vertexCount"),
        "{name}: vertex count against {origin}"
    );
    assert_eq!(
        index_values.len(),
        count("indexCount"),
        "{name}: index count against {origin}"
    );
    assert_eq!(
        index_type,
        want["indexType"].as_str().unwrap(),
        "{name}: index type against {origin}"
    );

    let index_sum: f64 = index_values.iter().sum();
    assert_eq!(
        index_sum,
        want["indexSum"].as_f64().unwrap(),
        "{name}: index sum against {origin}"
    );

    for (key, array) in [("position", &position), ("normal", &normal)] {
        let sum: f64 = array.iter().sum();
        let want_sum = want[format!("{key}Sum").as_str()].as_f64().unwrap();
        assert!(
            (sum - want_sum).abs() <= SUM_TOLERANCE,
            "{name}: {key} sum is {sum}, {origin} says {want_sum}"
        );
        let expected = reference_samples(&want[key], origin, key);
        let actual = samples(array);
        assert_eq!(
            expected.len(),
            actual.len(),
            "{name}: {key} sample count against {origin}"
        );
        for ((wi, w), (gi, g)) in expected.iter().zip(&actual) {
            assert_eq!(wi, gi);
            assert!(
                (w - g).abs() <= VALUE_TOLERANCE,
                "{name}: {key}[{gi}] is {g}, {origin} says {w}"
            );
        }
    }

    let expected = reference_samples(&want["index"], origin, "index");
    let actual = samples(&index_values);
    assert_eq!(expected, actual, "{name}: index samples against {origin}");
}

fn assert_matches(origin: &str, reference: &serde_json::Map<String, serde_json::Value>) {
    for (name, geometry) in trees() {
        let want = reference
            .get(&name)
            .unwrap_or_else(|| panic!("{origin} has no tree `{name}`"));
        assert_eq!(
            want["name"].as_str(),
            Some("Tree"),
            "{origin}: {name}'s mesh name"
        );
        assert_tree(origin, &name, want, &geometry);
    }

    let want: Vec<f64> = reference["seededRandom"]
        .as_array()
        .unwrap_or_else(|| panic!("{origin} has no `seededRandom`"))
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    let mut got = vec![seeded_random(Some(25.0))];
    for _ in 0..200 {
        got.push(seeded_random(None));
    }
    // Each value is an integer over 2^32, so the two sides are the same number
    // or 2^-32 apart; the slack is serde_json's default float parsing, which
    // can land one ulp off the shortest decimal JSON.stringify wrote.
    assert_eq!(
        want.len(),
        got.len(),
        "seededRandom call count against {origin}"
    );
    for (i, (w, g)) in want.iter().zip(&got).enumerate() {
        assert!(
            (w - g).abs() <= 1e-15,
            "seededRandom call {i} is {g}, {origin} says {w}"
        );
    }
}

#[test]
fn matches_the_committed_fixture() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(root.join(FIXTURE)).expect("the committed fixture");
    assert_matches(FIXTURE, &parse(&text, FIXTURE));
}

#[test]
fn matches_three_js_live() {
    if let Some(reference) = live_reference() {
        assert_matches("three.js", &reference);
    }
}

#[test]
fn build_names_the_mesh_and_keeps_the_material() {
    let object = TreeGenerator::new(None).build();
    let node = object.borrow();
    assert_eq!(node.name, "Tree");
    let mesh = node.mesh().expect("build() makes a Mesh");
    assert!(
        mesh.material.is_some(),
        "a generator without a material gets createTreeMaterial()"
    );
}
