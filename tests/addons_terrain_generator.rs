//! Grades [`three_rs::addons::generators::TerrainGenerator`] and
//! [`three_rs::addons::generators::ForestGenerator`] against three.js'
//! `examples/jsm/generators/TerrainGenerator.js` and `ForestGenerator.js`
//! themselves.
//!
//! `tools/terrain_reference.mjs` runs the JS under node for a small terrain
//! and forest, three's default terrain, and `webgpu_custom_fog`'s terrain and
//! half-million-tree forest, and writes each array's length, sum and samples
//! to `tests/fixtures/terrain_generator.json` with the terrain's height range
//! and 64 `sampleHeight` / `sampleSlope` probes. This file builds the same
//! scenes through the port and asserts every number matches.
//!
//! The fixture is committed, so the comparison runs everywhere. Where there is
//! also a three.js checkout and node, the script is run again into a scratch
//! file and the port is held to that too.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Map, Value};
use three_rs::addons::generators::{
    ForestGenerator, ForestParameters, TerrainGenerator, TerrainParameters,
};
use three_rs::core::{BufferGeometry, Index, ObjectRef};

/// How close a baked value has to be. Both sides run the noise on `f64` in
/// the same order and store `f32`; the slack is a last-bit difference in
/// `pow` / `sin` between V8 and Rust's libm that rounds to a neighbouring
/// `f32` (an ulp is 7.6e-6 at the page's highest peaks).
const VALUE_TOLERANCE: f64 = 1e-4;

const SCRIPT: &str = "tools/terrain_reference.mjs";
const FIXTURE: &str = "tests/fixtures/terrain_generator.json";

struct Scene {
    terrain: TerrainGenerator,
    terrain_group: ObjectRef,
    forest: Option<ObjectRef>,
}

fn small() -> Scene {
    let mut terrain = TerrainGenerator::new(TerrainParameters {
        seed: 7,
        size: 120.0,
        segments: 48,
        ..TerrainParameters::default()
    });
    let terrain_group = terrain.build();
    let mut forest = ForestGenerator::new(ForestParameters {
        seed: 3,
        count: 400,
        detail: 1,
        ..ForestParameters::default()
    });
    let forest = Some(forest.build(&terrain));
    Scene {
        terrain,
        terrain_group,
        forest,
    }
}

fn defaults() -> Scene {
    let mut terrain = TerrainGenerator::new(TerrainParameters::default());
    let terrain_group = terrain.build();
    Scene {
        terrain,
        terrain_group,
        forest: None,
    }
}

/// `webgpu_custom_fog`'s terrain and forest, verbatim.
fn page() -> Scene {
    let mut terrain = TerrainGenerator::new(TerrainParameters {
        seed: 1,
        size: 900.0,
        segments: 512,
        frequency: 0.0065,
        height_scale: 150.0,
        erosion: 0.7,
        valley_bias: 1.2,
        ..TerrainParameters::default()
    });
    let terrain_group = terrain.build();
    let mut forest = ForestGenerator::new(ForestParameters {
        count: 500_000,
        cast_shadow: true,
        ..ForestParameters::default()
    });
    let forest = Some(forest.build(&terrain));
    Scene {
        terrain,
        terrain_group,
        forest,
    }
}

fn parse(text: &str, origin: &str) -> Map<String, Value> {
    let json: Value =
        serde_json::from_str(text).unwrap_or_else(|e| panic!("{origin} is not JSON: {e}"));
    json.as_object()
        .unwrap_or_else(|| panic!("{origin} is not a JSON object"))
        .clone()
}

fn skip(reason: &str) -> Option<Map<String, Value>> {
    if std::env::var_os("CI").is_some() {
        panic!("the three.js re-run cannot run: {reason}");
    }
    eprintln!("not re-running three.js: {reason}");
    None
}

fn live_reference() -> Option<Map<String, Value>> {
    let three = three_rs::testing::three_js_dir();
    if !three
        .join("examples/jsm/generators/TerrainGenerator.js")
        .exists()
    {
        return skip(&format!(
            "no checkout at {} (set THREE_JS_DIR)",
            three.display()
        ));
    }

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("terrain_generator.json");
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

/// One array against its `{ length, sum, samples }` summary.
fn assert_array(origin: &str, what: &str, want: &Value, got: &[f64], tolerance: f64) {
    let length = want["length"]
        .as_u64()
        .unwrap_or_else(|| panic!("{origin}: {what}.length")) as usize;
    assert_eq!(got.len(), length, "{what}: length against {origin}");

    for pair in want["samples"]
        .as_array()
        .unwrap_or_else(|| panic!("{origin}: {what}.samples"))
    {
        let i = pair[0].as_u64().expect("sample index") as usize;
        let w = pair[1].as_f64().expect("sample value");
        assert!(
            (got[i] - w).abs() <= tolerance,
            "{what}[{i}] is {}, {origin} says {w}",
            got[i]
        );
    }

    let sum: f64 = got.iter().sum();
    let want_sum = want["sum"].as_f64().expect("sum");
    assert!(
        (sum - want_sum).abs() <= tolerance * length as f64,
        "{what}: sum is {sum}, {origin} says {want_sum}"
    );
}

fn floats(geometry: &BufferGeometry, name: &str) -> Vec<f64> {
    geometry
        .get_attribute(name)
        .unwrap_or_else(|| panic!("no `{name}`"))
        .array()
        .iter()
        .map(|&v| f64::from(v))
        .collect()
}

fn index(geometry: &BufferGeometry) -> (&'static str, Vec<f64>) {
    match geometry.index.as_ref().expect("indexed") {
        Index::U16(v) => ("Uint16Array", v.iter().map(|&i| f64::from(i)).collect()),
        Index::U32(v) => ("Uint32Array", v.iter().map(|&i| f64::from(i)).collect()),
    }
}

fn assert_geometry(
    origin: &str,
    what: &str,
    want: &Value,
    geometry: &BufferGeometry,
    extra: &[&str],
) {
    for name in ["position", "normal"].iter().chain(extra) {
        assert_array(
            origin,
            &format!("{what}.{name}"),
            &want[*name],
            &floats(geometry, name),
            VALUE_TOLERANCE,
        );
    }
    let (index_type, values) = index(geometry);
    assert_eq!(
        Some(index_type),
        want["indexType"].as_str(),
        "{what}: index type against {origin}"
    );
    assert_array(
        origin,
        &format!("{what}.index"),
        &want["index"],
        &values,
        0.0,
    );
}

fn assert_terrain(origin: &str, name: &str, want: &Value, scene: &Scene) {
    let terrain = &scene.terrain;
    let group = scene.terrain_group.borrow();
    assert_eq!(
        Some(group.name.as_str()),
        want["name"].as_str(),
        "{name}: group name"
    );
    let mesh_node = group.children[0].borrow();
    assert_eq!(Some(mesh_node.cast_shadow), want["castShadow"].as_bool());
    assert_eq!(
        Some(mesh_node.receive_shadow),
        want["receiveShadow"].as_bool()
    );
    let geometry = &mesh_node.mesh().expect("the terrain is a Mesh").geometry;

    assert_eq!(
        Some(terrain.grid_size as u64),
        want["gridSize"].as_u64(),
        "{name}: gridSize against {origin}"
    );
    for (key, got) in [("minY", terrain.min_y), ("maxY", terrain.max_y)] {
        let w = want[key].as_f64().unwrap();
        assert!(
            (got - w).abs() <= VALUE_TOLERANCE,
            "{name}.{key} is {got}, {origin} says {w}"
        );
    }

    let heights: Vec<f64> = terrain.heights.iter().map(|&h| f64::from(h)).collect();
    assert_array(
        origin,
        &format!("{name}.heights"),
        &want["heights"],
        &heights,
        VALUE_TOLERANCE,
    );
    assert_geometry(origin, name, want, geometry, &[]);

    for probe in want["probes"].as_array().expect("probes") {
        let p: Vec<f64> = probe
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        let height = terrain.sample_height(p[0], p[1]);
        let slope = terrain.sample_slope(p[0], p[1]);
        assert!(
            (height - p[2]).abs() <= VALUE_TOLERANCE,
            "{name}: sampleHeight( {}, {} ) is {height}, {origin} says {}",
            p[0],
            p[1],
            p[2]
        );
        assert!(
            (slope - p[3]).abs() <= 1e-6,
            "{name}: sampleSlope( {}, {} ) is {slope}, {origin} says {}",
            p[0],
            p[1],
            p[3]
        );
    }
}

fn assert_forest(origin: &str, name: &str, want: &Value, group: &ObjectRef) {
    let group = group.borrow();
    assert_eq!(
        Some(group.name.as_str()),
        want["name"].as_str(),
        "{name}: group name"
    );
    let node = group.children[0].borrow();
    assert_eq!(Some(node.cast_shadow), want["castShadow"].as_bool());
    assert_eq!(Some(node.receive_shadow), want["receiveShadow"].as_bool());
    let instanced = node
        .payload
        .instanced_mesh()
        .expect("the forest is an InstancedMesh");
    assert_eq!(
        Some(instanced.instance_matrix.count() as u64),
        want["instances"].as_u64(),
        "{name}: instances against {origin}"
    );
    assert_eq!(
        Some(instanced.count as u64),
        want["count"].as_u64(),
        "{name}: planted trees against {origin}"
    );

    let matrices: Vec<f64> = instanced.instance_matrix.array()[..instanced.count * 16]
        .iter()
        .map(|&v| f64::from(v))
        .collect();
    assert_array(
        origin,
        &format!("{name}.matrices"),
        &want["matrices"],
        &matrices,
        VALUE_TOLERANCE,
    );

    let geometry = &instanced.mesh.geometry;
    for key in ["cull", "region"] {
        assert_array(
            origin,
            &format!("{name}.{key}"),
            &want[key],
            &floats(geometry, key),
            VALUE_TOLERANCE,
        );
    }
    assert_geometry(
        origin,
        &format!("{name}.blob"),
        &want["blob"],
        geometry,
        &["ao"],
    );
}

fn assert_matches(origin: &str, reference: &Map<String, Value>) {
    let get = |key: &str| {
        reference
            .get(key)
            .unwrap_or_else(|| panic!("{origin} has no `{key}`"))
    };
    for (name, scene) in [
        ("small", small()),
        ("defaults", defaults()),
        ("page", page()),
    ] {
        assert_terrain(origin, name, get(name), &scene);
        if let Some(forest) = &scene.forest {
            let key = format!("{name}Forest");
            assert_forest(origin, &key, get(&key), forest);
        }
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
