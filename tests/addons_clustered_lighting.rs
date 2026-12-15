//! Grades the CPU half of [`three_rs::addons::clustered_lighting`] against
//! three.js' `examples/jsm/tsl/lighting/ClusteredLightsNode.js` itself.
//!
//! `tools/clustered_lights_reference.mjs` runs three's node under node for
//! three scenarios — `webgpu_lights_clustered`'s 876 lights at time 0 from the
//! page's camera (the graded frame), the same lights 1.3 s later from another
//! camera, and a small mixed list (a spot light, a shadow-casting point light,
//! a point light with no cutoff, two lights at one view depth and a
//! directional light) — and records `setLights()`'s split and
//! `updateLightsTexture()`'s two data textures in
//! `tests/fixtures/clustered_lights.json`. This file builds the same lights
//! as scene objects, runs the port's node over them and holds every float to
//! three's, bit for bit: both sides sort the same `f32` depths and store
//! `f32`s computed in `f64`.
//!
//! The page's lights are built the way the page builds them (`setHSL`,
//! `power = 45`), so the page's own inputs are checked against three's too.
//!
//! The fixture is committed, so the comparison runs everywhere. Where there is
//! also a three.js checkout and node, the script is run again into a scratch
//! file and the port is held to that too.
//!
//! The kernel and the shading loop run on the GPU and are graded by the page
//! (`webgpu_lights_clustered` in `tests/e2e/main.rs`).

use std::path::{Path, PathBuf};
use std::process::Command;

use three_rs::addons::clustered_lighting::{
    update_lights_data, ClusteredLight, ClusteredLightsNode,
};
use three_rs::core::ObjectRef;
use three_rs::{Color, ColorSpace, DirectionalLight, Matrix4, PointLight, SpotLight, Vector3};

const SCRIPT: &str = "tools/clustered_lights_reference.mjs";
const FIXTURE: &str = "tests/fixtures/clustered_lights.json";

// `ClusteredLighting`'s defaults.
const MAX_LIGHTS: usize = 1024;
const TILE_SIZE: u32 = 32;
const Z_SLICES: usize = 24;
const MAX_LIGHTS_PER_CLUSTER: usize = 64;

// `webgpu_lights_clustered`'s constants.
const GRID: usize = 30;
const SPACING: f64 = 5.0;
const RADIUS: f64 = 0.5;
const WAVE_HEIGHT: f64 = 4.0;
const BIG_RADIUS: f64 = 6.0;
const BASE_POWER: f64 = 45.0;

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
        .join("examples/jsm/tsl/lighting/ClusteredLightsNode.js")
        .exists()
    {
        return skip(&format!(
            "no checkout at {} (set THREE_JS_DIR)",
            three.display()
        ));
    }

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("clustered_lights.json");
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

fn floats(value: &serde_json::Value, what: &str) -> Vec<f64> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("`{what}` is not an array"))
        .iter()
        .map(|v| v.as_f64().expect("a number"))
        .collect()
}

fn indices(value: &serde_json::Value, what: &str) -> Vec<usize> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("`{what}` is not an array"))
        .iter()
        .map(|v| v.as_u64().expect("an index") as usize)
        .collect()
}

fn vector(value: &serde_json::Value) -> Vector3 {
    let v = floats(value, "a vector");
    Vector3::new(v[0], v[1], v[2])
}

/// Every float of `got` is the `f32` three stored.
fn assert_f32s(name: &str, origin: &str, what: &str, want: &[f64], got: &[f32]) {
    assert_eq!(
        want.len(),
        got.len(),
        "{name}: {what} length against {origin}"
    );
    for (i, (w, g)) in want.iter().zip(got).enumerate() {
        assert_eq!(
            (*w as f32).to_bits(),
            g.to_bits(),
            "{name}: {what}[{i}] is {g}, {origin} says {w}"
        );
    }
}

/// `matrixWorldInverse.toArray()`, column-major as `elements` is.
fn view_matrix(scenario: &serde_json::Value) -> (Matrix4, f64, f64) {
    let camera = &scenario["camera"];
    let mut view = Matrix4::identity();
    view.from_array(
        &floats(&camera["matrixWorldInverse"], "matrixWorldInverse"),
        0,
    );
    (
        view,
        camera["near"].as_f64().unwrap(),
        camera["far"].as_f64().unwrap(),
    )
}

/// The page's lights at `time` seconds, as its `init()` makes them and its
/// `animate()` moves them.
fn page_lights(time: f64) -> Vec<ObjectRef> {
    let big_positions = [(-9.0, -9.0), (9.0, -9.0), (-9.0, 9.0), (9.0, 9.0)];
    let span = (GRID - 1) as f64 * SPACING;
    let mut color = Color::default();
    let mut lights = Vec::new();
    for ix in 0..GRID {
        for iz in 0..GRID {
            let x = ix as f64 * SPACING - span / 2.0;
            let z = iz as f64 * SPACING - span / 2.0;
            if big_positions
                .iter()
                .any(|&(bx, bz): &(f64, f64)| (x - bx).hypot(z - bz) < BIG_RADIUS + 1.0)
            {
                continue;
            }
            let phase = (ix + iz) as f64 * 0.5;
            color.set_hsl(
                (ix * GRID + iz) as f64 / (GRID * GRID) as f64,
                1.0,
                0.5,
                ColorSpace::LinearSrgb,
            );
            let light = PointLight::new(color, 1.0, 9.0);
            {
                let mut object = light.borrow_mut();
                object.light_mut().unwrap().set_power(BASE_POWER);
                let y = RADIUS + (0.5 + 0.5 * (time * 1.5 + phase).sin()) * WAVE_HEIGHT;
                object.position.set(x, y, z);
                object.update_matrix_world(None);
            }
            lights.push(light);
        }
    }
    lights
}

/// The mixed list, as the script builds it.
fn mixed_lights() -> Vec<ObjectRef> {
    let place = |light: &ObjectRef, x: f64, y: f64, z: f64| {
        let mut object = light.borrow_mut();
        object.position.set(x, y, z);
        object.update_matrix_world(None);
    };

    let spot = SpotLight::new(Color::from_hex(0xffffff), 3.0);
    spot.borrow_mut().light_mut().unwrap().distance = 20.0;
    place(&spot, 0.0, 10.0, 0.0);

    let a = PointLight::new(Color::from_hex(0xff8000), 2.0, 12.0);
    a.borrow_mut().light_mut().unwrap().decay = 1.5;
    place(&a, 3.0, 1.0, -4.0);

    let shadow = PointLight::new(Color::from_hex(0x00ff00), 5.0, 30.0);
    shadow.borrow_mut().cast_shadow = true;
    place(&shadow, -2.0, 4.0, 1.0);

    let endless = PointLight::new(Color::from_hex(0x4060ff), 1.0, 0.0);
    place(&endless, 0.0, 2.0, -30.0);

    let left = PointLight::new(Color::from_hex(0xffffff), 1.0, 6.0);
    place(&left, -5.0, 0.0, -10.0);
    let right = PointLight::new(Color::from_hex(0xff0000), 1.0, 6.0);
    place(&right, 5.0, 0.0, -10.0);

    let directional = DirectionalLight::new(Color::from_hex(0xffffff), 1.0);
    place(&directional, 0.0, 1.0, 0.0);

    vec![spot, a, shadow, endless, left, right, directional]
}

/// The lights' own inputs agree with the ones three recorded: the page's
/// colours and intensities, and every position.
fn assert_inputs(name: &str, origin: &str, lights: &[ObjectRef], want: &serde_json::Value) {
    let want = want.as_array().expect("lights");
    assert_eq!(
        lights.len(),
        want.len(),
        "{name}: light count against {origin}"
    );
    for (i, (light, want)) in lights.iter().zip(want).enumerate() {
        let object = light.borrow();
        let mut position = Vector3::default();
        position.set_from_matrix_position(&object.matrix_world);
        let want_position = vector(&want["position"]);
        assert!(
            position.distance_to(&want_position) <= 1e-12,
            "{name}: light {i} at {position:?}, {origin} says {want_position:?}"
        );
        let light = object.light().unwrap();
        let color = floats(&want["color"], "color");
        for (channel, (got, w)) in [
            light.light.color.r,
            light.light.color.g,
            light.light.color.b,
        ]
        .iter()
        .zip(&color)
        .enumerate()
        {
            assert!(
                (got - w).abs() <= 1e-15,
                "{name}: light {i} colour[{channel}] is {got}, {origin} says {w}"
            );
        }
        let intensity = want["intensity"].as_f64().unwrap();
        assert!(
            (light.light.intensity - intensity).abs() <= 1e-15 * intensity.abs().max(1.0),
            "{name}: light {i} intensity is {}, {origin} says {intensity}",
            light.light.intensity
        );
        assert_eq!(
            light.distance,
            want["distance"].as_f64().unwrap(),
            "{name}: light {i} distance"
        );
        assert_eq!(
            light.decay,
            want["decay"].as_f64().unwrap(),
            "{name}: light {i} decay"
        );
        assert_eq!(
            object.cast_shadow,
            want["castShadow"].as_bool().unwrap(),
            "{name}: light {i} castShadow"
        );
    }
}

/// The node over scene lights: `setLights()`'s split and both textures.
fn assert_node(name: &str, origin: &str, lights: &[ObjectRef], want: &serde_json::Value) {
    let node = ClusteredLightsNode::new(MAX_LIGHTS, TILE_SIZE, Z_SLICES, MAX_LIGHTS_PER_CLUSTER);
    let taken = node.set_lights(lights);
    assert_eq!(
        taken,
        indices(&want["clustered"], "clustered"),
        "{name}: clustered lights against {origin}"
    );
    let material: Vec<usize> = (0..lights.len()).filter(|i| !taken.contains(i)).collect();
    assert_eq!(
        material,
        indices(&want["material"], "material"),
        "{name}: material lights against {origin}"
    );
    assert_eq!(
        node.clustered_count(),
        want["lightsCount"].as_u64().unwrap() as usize,
        "{name}: lightsCount against {origin}"
    );

    let (view, near, far) = view_matrix(want);
    node.update_lights_texture(&view, near, far);

    let count = taken.len();
    let line = MAX_LIGHTS * 4;
    node.lights_texture().with_f32(|data| {
        assert_f32s(
            name,
            origin,
            "row 0",
            &floats(&want["row0"], "row0"),
            &data[..count * 4],
        );
        assert_f32s(
            name,
            origin,
            "row 1",
            &floats(&want["row1"], "row1"),
            &data[line..line + count * 4],
        );
    });
    node.z_slice_ranges_texture().with_f32(|data| {
        assert_f32s(
            name,
            origin,
            "z ranges",
            &floats(&want["zRanges"], "zRanges"),
            data,
        );
    });
}

/// `update_lights_data` over the recorded inputs alone, no scene objects.
fn assert_data(name: &str, origin: &str, want: &serde_json::Value) {
    let lights: Vec<ClusteredLight> = indices(&want["clustered"], "clustered")
        .into_iter()
        .map(|index| {
            let light = &want["lights"][index];
            let color = floats(&light["color"], "color");
            ClusteredLight {
                position: vector(&light["position"]),
                color: Color::new(color[0], color[1], color[2]),
                intensity: light["intensity"].as_f64().unwrap(),
                distance: light["distance"].as_f64().unwrap(),
                decay: light["decay"].as_f64().unwrap(),
            }
        })
        .collect();
    let (view, near, far) = view_matrix(want);
    let line = MAX_LIGHTS * 4;
    let mut data = vec![0.0_f32; line * 2];
    let mut z_ranges = vec![0.0_f32; Z_SLICES * 4];
    update_lights_data(&lights, &view, near, far, line, &mut data, &mut z_ranges);

    let count = lights.len();
    assert_f32s(
        name,
        origin,
        "row 0",
        &floats(&want["row0"], "row0"),
        &data[..count * 4],
    );
    assert_f32s(
        name,
        origin,
        "row 1",
        &floats(&want["row1"], "row1"),
        &data[line..line + count * 4],
    );
    assert_f32s(
        name,
        origin,
        "z ranges",
        &floats(&want["zRanges"], "zRanges"),
        &z_ranges,
    );
}

fn assert_matches(origin: &str, reference: &serde_json::Value) {
    assert_eq!(reference["maxLights"].as_u64(), Some(MAX_LIGHTS as u64));
    assert_eq!(reference["zSlices"].as_u64(), Some(Z_SLICES as u64));
    let scenarios = &reference["scenarios"];

    for (name, lights) in [
        ("page", page_lights(0.0)),
        ("page_later", page_lights(1.3)),
        ("mixed", mixed_lights()),
    ] {
        let want = &scenarios[name];
        assert_inputs(name, origin, &lights, &want["lights"]);
        assert_data(name, origin, want);
        assert_node(name, origin, &lights, want);
    }
}

#[test]
fn clustered_lights_match_the_committed_fixture() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(root.join(FIXTURE)).expect("the committed fixture");
    assert_matches(FIXTURE, &parse(&text, FIXTURE));
}

#[test]
fn clustered_lights_match_three_js_run_now() {
    if let Some(reference) = live_reference() {
        assert_matches("three.js run now", &reference);
    }
}

/// The page's graded frame, by the numbers: every one of its 876 lights is
/// clustered, none left to the materials.
#[test]
fn the_page_clusters_every_light() {
    let lights = page_lights(0.0);
    assert_eq!(lights.len(), 876);
    let node = ClusteredLightsNode::new(MAX_LIGHTS, TILE_SIZE, Z_SLICES, MAX_LIGHTS_PER_CLUSTER);
    assert_eq!(node.set_lights(&lights), (0..876).collect::<Vec<_>>());
}
