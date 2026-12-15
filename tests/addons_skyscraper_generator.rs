//! Grades [`three_rs::addons::generators::SkyscraperGenerator`] and
//! [`three_rs::addons::generators::pick_building_color`] against three.js'
//! `examples/jsm/generators/city/SkyscraperGenerator.js` itself.
//!
//! `tools/skyscraper_generator_reference.mjs` runs the JS under node for
//! `webgpu_generator_building`'s tower, three.js' defaults, the first two
//! arcade towers and plain seeds, and writes each tower's vertex count, the
//! exact sum of each of its six attributes, samples of each, the vertex count
//! per `partId` and the bounding sphere to
//! `tests/fixtures/skyscraper_generator.json`, with `buildingPalette` and
//! `pickBuildingColor` over the page's seeds. This file builds the same towers
//! through the port and asserts every number matches.
//!
//! The fixture is committed, so the comparison runs everywhere. Where there is
//! also a three.js checkout and node, the script is run again into a scratch
//! file and the port is held to that too.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use three_rs::addons::generators::{
    pick_building_color, Footprint, SkyscraperGenerator, SkyscraperParameters, BUILDING_PALETTE,
};
use three_rs::core::BufferGeometry;

/// How close one stored value has to be, relative to its size. Both sides do
/// the layout and the bake in f64 in the same order and store `f32`; the slack
/// is a last-bit difference in `sin` between V8 and Rust's libm (the
/// per-floor and per-window hashes) that rounds to a neighbouring `f32`.
const VALUE_TOLERANCE: f64 = 1e-6;

/// How close a sum over a whole attribute has to be, relative to the sum of
/// its magnitudes: hundreds of thousands of values, each within
/// [`VALUE_TOLERANCE`].
const SUM_TOLERANCE: f64 = 1e-7;

const SCRIPT: &str = "tools/skyscraper_generator_reference.mjs";
const FIXTURE: &str = "tests/fixtures/skyscraper_generator.json";

const HEAD: usize = 60;
const STRIDE: usize = 1999;
const ATTRIBUTES: [&str; 6] = [
    "position",
    "normal",
    "uv",
    "partId",
    "roomCenter",
    "roomSize",
];

/// The parameters `webgpu_generator_building`'s `generate()` passes.
fn page_parameters() -> SkyscraperParameters {
    SkyscraperParameters {
        seed: Some(7.0),
        total_height: Some(100.0),
        footprint: Some(Footprint {
            width: 34.0,
            depth: 28.0,
        }),
        floor_height: Some(4.0),
        bay_width: Some(2.6),
        chamfer_width: Some(5.0),
        setback_depth: Some(1.5),
        ..SkyscraperParameters::default()
    }
}

/// The tower a scenario name stands for.
fn tower(name: &str) -> BufferGeometry {
    let parameters = match name {
        "page" => page_parameters(),
        "defaults" => SkyscraperParameters::default(),
        _ => {
            let seed: f64 = name
                .rsplit("seed")
                .next()
                .and_then(|s| s.parse().ok())
                .unwrap_or_else(|| panic!("unknown tower `{name}`"));
            SkyscraperParameters {
                seed: Some(seed),
                ..SkyscraperParameters::default()
            }
        }
    };
    SkyscraperGenerator::new(parameters, None).build_geometry()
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
        .join("examples/jsm/generators/city/SkyscraperGenerator.js")
        .exists()
    {
        return skip(&format!(
            "no checkout at {} (set THREE_JS_DIR)",
            three.display()
        ));
    }

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("skyscraper_generator.json");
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

fn close(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance * a.abs().max(b.abs()).max(1.0)
}

fn assert_tower(origin: &str, name: &str, want: &serde_json::Value, geometry: &BufferGeometry) {
    assert!(geometry.index.is_none(), "{name}: the bake is non-indexed");
    assert_eq!(
        want["indexed"].as_bool(),
        Some(false),
        "{origin}: {name}.indexed"
    );

    let vertex_count = geometry.get_attribute("position").unwrap().count();
    assert_eq!(
        vertex_count as u64,
        want["vertexCount"].as_u64().unwrap(),
        "{name}: vertex count against {origin}"
    );

    // the vertex count of each zone: a bay, a floor or a pier more or less
    // shows here first, by kind
    let ids = geometry.get_attribute("partId").unwrap().array().clone();
    let mut counts: BTreeMap<String, u64> = BTreeMap::new();
    for id in ids {
        *counts.entry(format!("{id}")).or_default() += 1;
    }
    let want_counts: BTreeMap<String, u64> = want["partCounts"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.as_u64().unwrap()))
        .collect();
    assert_eq!(
        counts, want_counts,
        "{name}: vertices per partId against {origin}"
    );

    for key in ATTRIBUTES {
        let attribute = geometry
            .get_attribute(key)
            .unwrap_or_else(|| panic!("{name} has no `{key}`"));
        let array: Vec<f64> = attribute.array().iter().map(|&v| f64::from(v)).collect();
        let w = &want["attributes"][key];
        assert_eq!(
            attribute.item_size as u64,
            w["itemSize"].as_u64().unwrap(),
            "{name}: {key}.itemSize against {origin}"
        );
        assert_eq!(
            array.len() as u64,
            w["length"].as_u64().unwrap(),
            "{name}: {key} length against {origin}"
        );

        let sum: f64 = array.iter().sum();
        let magnitude: f64 = array.iter().map(|v| v.abs()).sum();
        let want_sum = w["sum"].as_f64().unwrap();
        assert!(
            (sum - want_sum).abs() <= SUM_TOLERANCE * magnitude.max(1.0),
            "{name}: {key} sum is {sum}, {origin} says {want_sum}"
        );

        let samples = w["samples"].as_array().unwrap();
        let expected_samples = array
            .iter()
            .enumerate()
            .filter(|(i, _)| *i < HEAD || (i - HEAD).is_multiple_of(STRIDE))
            .count();
        assert_eq!(
            samples.len(),
            expected_samples,
            "{name}: {key} sample count against {origin}"
        );
        for pair in samples {
            let i = pair[0].as_u64().unwrap() as usize;
            let value = pair[1].as_f64().unwrap();
            assert!(
                close(array[i], value, VALUE_TOLERANCE),
                "{name}: {key}[{i}] is {}, {origin} says {value}",
                array[i]
            );
        }
    }

    let sphere = geometry
        .bounding_sphere
        .as_ref()
        .expect("the bake sets the bounding sphere");
    let center = want["boundingSphere"]["center"].as_array().unwrap();
    let got = [sphere.center.x, sphere.center.y, sphere.center.z];
    for (axis, (g, w)) in got.iter().zip(center).enumerate() {
        assert!(
            close(*g, w.as_f64().unwrap(), 1e-12),
            "{name}: bounding sphere centre[{axis}] is {g}, {origin} says {w}"
        );
    }
    let radius = want["boundingSphere"]["radius"].as_f64().unwrap();
    assert!(
        close(sphere.radius, radius, 1e-12),
        "{name}: bounding sphere radius is {}, {origin} says {radius}",
        sphere.radius
    );
}

fn assert_matches(origin: &str, reference: &serde_json::Map<String, serde_json::Value>) {
    let towers = reference["towers"].as_object().expect("towers");
    assert!(towers.contains_key("page") && towers.contains_key("defaults"));
    assert!(
        towers.keys().filter(|k| k.starts_with("arcade_")).count() >= 2,
        "{origin}: the arcade towers"
    );
    for (name, want) in towers {
        assert_eq!(
            want["name"].as_str(),
            Some("Skyscraper"),
            "{origin}: {name}'s mesh name"
        );
        assert_tower(origin, name, want, &tower(name));
    }

    let palette: Vec<u64> = reference["palette"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_u64().unwrap())
        .collect();
    let ours: Vec<u64> = BUILDING_PALETTE.iter().map(|&c| u64::from(c)).collect();
    assert_eq!(ours, palette, "buildingPalette against {origin}");

    let picks = reference["pickBuildingColor"].as_array().unwrap();
    for (seed, want) in picks.iter().enumerate() {
        assert_eq!(
            u64::from(pick_building_color(seed as f64)),
            want.as_u64().unwrap(),
            "pickBuildingColor( {seed} ) against {origin}"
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
fn build_names_the_mesh_and_keeps_it() {
    let mut generator = SkyscraperGenerator::new(page_parameters(), None);
    let object = generator.build();
    {
        let node = object.borrow();
        assert_eq!(node.name, "Skyscraper");
        let mesh = node.mesh().expect("build() makes a Mesh");
        assert!(
            mesh.material.is_some(),
            "a generator without a material gets a standard one"
        );
    }
    assert!(generator.mesh.is_some());
    generator.dispose();
    assert!(generator.mesh.is_none());
}
