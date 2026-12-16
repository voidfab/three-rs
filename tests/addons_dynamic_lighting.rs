//! Grades the CPU half of [`three_rs::addons::dynamic_lighting`] against
//! three.js' `examples/jsm/tsl/lighting/DynamicLightsNode.js` and its five
//! data nodes themselves.
//!
//! `tools/dynamic_lights_reference.mjs` runs three's nodes under node for two
//! scenarios — `webgpu_lights_dynamic`'s graded frame (its ambient light and
//! two point lights, from the page's seeded `Math.random`) and a mixed list of
//! every type, with the lights the node must leave to the built-in path (a
//! shadow-casting point and directional light, a spot light with a `map`, a
//! light probe) and one point light past a lowered maximum — and records which
//! lights were batched, the data nodes in the order `setupLightsNode()`
//! returns them, and each data node's `update( { camera } )`: its count and
//! every uniform array element, in `tests/fixtures/dynamic_lights.json`. This
//! file builds the same lights as scene objects, runs the port's node over
//! them and holds every value to three's.
//!
//! It also holds `customCacheKey()`'s behaviour: a light of a present type
//! leaves the key alone, a new type moves it, and a type whose lights have
//! gone keeps its data node (and so the key).
//!
//! The page is built and drawn once, and the arrays its own lighting system
//! wrote for the graded frame are held to the fixture's page scenario too, so
//! the page's `Math.random` order and placement are three's.
//!
//! The fixture is committed, so the comparison runs everywhere. Where there is
//! also a three.js checkout and node, the script is run again into a scratch
//! file and the port is held to that too.
//!
//! The loops the materials run are graded by the page
//! (`webgpu_lights_dynamic` in `tests/e2e/main.rs`) and by
//! `tests/renderer_dynamic_lights.rs`.

use std::path::{Path, PathBuf};
use std::process::Command;

use three_rs::addons::dynamic_lighting::{BatchedType, DynamicLightingOptions, DynamicLightsNode};
use three_rs::core::ObjectRef;
use three_rs::lights::LightProbe;
use three_rs::math::SphericalHarmonics3;
use three_rs::textures::Texture;
use three_rs::{
    AmbientLight, Color, DirectionalLight, HemisphereLight, Matrix4, PointLight, SpotLight,
};

#[path = "../examples/webgpu_lights_dynamic.rs"]
#[allow(dead_code)]
mod page;

const SCRIPT: &str = "tools/dynamic_lights_reference.mjs";
const FIXTURE: &str = "tests/fixtures/dynamic_lights.json";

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

fn committed() -> serde_json::Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(root.join(FIXTURE)).expect("the committed fixture");
    parse(&text, FIXTURE)
}

fn live_reference() -> Option<serde_json::Value> {
    let three = three_rs::testing::three_js_dir();
    if !three
        .join("examples/jsm/tsl/lighting/DynamicLightsNode.js")
        .exists()
    {
        return skip(&format!(
            "no checkout at {} (set THREE_JS_DIR)",
            three.display()
        ));
    }

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("dynamic_lights.json");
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

fn number(value: &serde_json::Value, what: &str) -> f64 {
    value
        .as_f64()
        .unwrap_or_else(|| panic!("`{what}` is not a number"))
}

/// `want` and `got` agree to `tolerance` relative to the larger of 1 and the
/// value: both sides do the same `f64` arithmetic in the same order, so the
/// committed scenarios agree far below it.
fn assert_close(what: &str, want: &[f64], got: &[f64], tolerance: f64) {
    assert_eq!(want.len(), got.len(), "{what}: length");
    for (i, (w, g)) in want.iter().zip(got).enumerate() {
        assert!(
            (w - g).abs() <= tolerance * w.abs().max(1.0),
            "{what}[{i}] is {g}, three.js says {w}"
        );
    }
}

/// `matrixWorldInverse.toArray()`, column-major as `elements` is.
fn view_matrix(scenario: &serde_json::Value) -> Matrix4 {
    let mut view = Matrix4::identity();
    view.from_array(
        &floats(
            &scenario["camera"]["matrixWorldInverse"],
            "matrixWorldInverse",
        ),
        0,
    );
    view
}

fn color(value: &serde_json::Value) -> Color {
    let c = floats(value, "a colour");
    Color::new(c[0], c[1], c[2])
}

/// The scenario's lights as scene objects, in the script's order (so their
/// ids sort the same way), each placed and with its matrix up to date.
fn build_lights(scenario: &serde_json::Value) -> Vec<ObjectRef> {
    let mut lights = Vec::new();
    for want in scenario["lights"].as_array().expect("lights") {
        let intensity = number(&want["intensity"], "intensity");
        let light = match want["type"].as_str().expect("a type") {
            "AmbientLight" => AmbientLight::new(color(&want["color"]), intensity),
            "DirectionalLight" => DirectionalLight::new(color(&want["color"]), intensity),
            "HemisphereLight" => HemisphereLight::new(
                color(&want["color"]),
                color(&want["groundColor"]),
                intensity,
            ),
            "PointLight" => PointLight::new(
                color(&want["color"]),
                intensity,
                number(&want["distance"], "distance"),
            ),
            "SpotLight" => SpotLight::new(color(&want["color"]), intensity),
            // three's `LightProbe` keeps `Light`'s `type`; it is the only
            // plain `Light` the script makes.
            "Light" | "LightProbe" => LightProbe::new(SphericalHarmonics3::default(), intensity),
            other => panic!("the script made a {other}"),
        };
        {
            let mut object = light.borrow_mut();
            object.cast_shadow = want["castShadow"].as_bool().expect("castShadow");
            let p = floats(&want["position"], "position");
            object.position.set(p[0], p[1], p[2]);
            object.update_matrix_world(None);
            let l = object.light_mut().expect("a light");
            l.distance = number(&want["distance"], "distance");
            l.decay = number(&want["decay"], "decay");
            if let Some(angle) = want["angle"].as_f64() {
                l.angle = angle;
            }
            if let Some(penumbra) = want["penumbra"].as_f64() {
                l.penumbra = penumbra;
            }
            if want["map"].as_bool() == Some(true) {
                l.map = Some(Texture::new(1, 1, None));
            }
            if let (Some(target), false) = (l.target.as_ref(), want["target"].is_null()) {
                let t = floats(&want["target"], "target");
                let mut target = target.borrow_mut();
                target.position.set(t[0], t[1], t[2]);
                target.update_matrix_world(None);
            }
        }
        lights.push(light);
    }
    lights
}

fn batched_type(name: &str) -> BatchedType {
    match name {
        "AmbientLightDataNode" => BatchedType::Ambient,
        "DirectionalLightDataNode" => BatchedType::Directional,
        "HemisphereLightDataNode" => BatchedType::Hemisphere,
        "PointLightDataNode" => BatchedType::Point,
        "SpotLightDataNode" => BatchedType::Spot,
        other => panic!("the script recorded a {other}"),
    }
}

fn options(scenario: &serde_json::Value) -> DynamicLightingOptions {
    let o = &scenario["options"];
    let max = |name: &str| o[name].as_u64().expect("a maximum") as usize;
    DynamicLightingOptions {
        max_directional_lights: max("maxDirectionalLights"),
        max_point_lights: max("maxPointLights"),
        max_spot_lights: max("maxSpotLights"),
        max_hemisphere_lights: max("maxHemisphereLights"),
    }
}

/// Every data node of `node`, in setup order, against the scenario's.
fn assert_data_nodes(
    name: &str,
    origin: &str,
    node: &DynamicLightsNode,
    want: &serde_json::Value,
    tolerance: f64,
) {
    let want = want.as_array().expect("dataNodes");
    let types: Vec<BatchedType> = want
        .iter()
        .map(|w| batched_type(w["type"].as_str().expect("a type")))
        .collect();
    assert_eq!(
        node.setup_types(),
        types,
        "{name}: the data nodes setupLightsNode() returns, in order, against {origin}"
    );
    for (w, kind) in want.iter().zip(types) {
        let data = node.data_node(kind).expect("the data node");
        assert_eq!(
            data.light_count(),
            w["lights"].as_array().expect("lights").len(),
            "{name}: {kind:?}'s lights against {origin}"
        );
        if let Some(count) = w["count"].as_u64() {
            assert_eq!(
                data.count(),
                count as usize,
                "{name}: {kind:?}'s countNode against {origin}"
            );
        }
        let arrays = data.arrays();
        let want_arrays = w["arrays"].as_object().expect("arrays");
        assert_eq!(
            arrays.len(),
            want_arrays.len(),
            "{name}: {kind:?}'s arrays against {origin}"
        );
        for (array, values) in arrays {
            let want_values = floats(&want_arrays[array], array);
            assert_close(
                &format!("{name}: {kind:?}.{array} against {origin}"),
                &want_values,
                &values,
                tolerance,
            );
        }
    }
}

fn assert_scenario(name: &str, origin: &str, scenario: &serde_json::Value) {
    let lights = build_lights(scenario);
    let node = DynamicLightsNode::new(options(scenario));
    let taken = node.set_lights(&lights);
    assert_eq!(
        taken,
        indices(&scenario["batched"], "batched"),
        "{name}: the lights batched against {origin}"
    );
    let view = view_matrix(scenario);
    for kind in node.setup_types() {
        node.data_node(kind).unwrap().update(&view);
    }
    assert_data_nodes(name, origin, &node, &scenario["dataNodes"], 1e-12);
}

/// `customCacheKey()` across light lists, as the script recorded it.
fn assert_cache_keys(origin: &str, want: &serde_json::Value) {
    use three_rs::renderer::lighting::CustomLightsNode;

    let node = DynamicLightsNode::new(DynamicLightingOptions::default());
    let points = [
        PointLight::new(Color::from_hex(0xffffff), 1.0, 0.0),
        PointLight::new(Color::from_hex(0xff0000), 2.0, 0.0),
    ];
    node.set_lights(&points[..1]);
    let one = node.cache_key();
    node.set_lights(&points);
    let two = node.cache_key();
    let spot = SpotLight::new(Color::from_hex(0xffffff), 1.0);
    node.set_lights(&[points[0].clone(), points[1].clone(), spot]);
    let with_spot = node.cache_key();
    node.set_lights(&points);
    let spot_gone = node.cache_key();
    node.set_lights(&[]);
    let none = node.cache_key();

    let flag = |name: &str| want[name].as_bool().expect("a flag");
    assert_eq!(
        one == two,
        flag("onePointTwoPointsSame"),
        "a second point light against {origin}"
    );
    assert_eq!(
        two != with_spot,
        flag("addSpotMoves"),
        "a first spot light against {origin}"
    );
    assert_eq!(
        spot_gone == with_spot,
        flag("spotGoneKeepsKey"),
        "the spot light removed against {origin}"
    );
    assert_eq!(
        none == with_spot,
        flag("noLightsKeepsKey"),
        "every light removed against {origin}"
    );
    assert_eq!(
        node.has_data_nodes(),
        flag("hasLightsWithNone"),
        "hasLights with no lights against {origin}"
    );
}

fn assert_matches(origin: &str, reference: &serde_json::Value) {
    for (name, scenario) in reference["scenarios"]
        .as_object()
        .expect("scenarios")
        .iter()
    {
        assert_scenario(name, origin, scenario);
    }
    assert_cache_keys(origin, &reference["cacheKeys"]);
}

#[test]
fn dynamic_lights_match_the_committed_fixture() {
    assert_matches(FIXTURE, &committed());
}

#[test]
fn dynamic_lights_match_three_js_run_now() {
    if let Some(reference) = live_reference() {
        assert_matches("three.js run now", &reference);
    }
}

/// The page's own lighting system, after its graded frame: the same lights
/// batched, and the same arrays, as three's node made of three's page. The
/// camera here is where the port's `OrbitControls` left it, so the view-space
/// positions agree to the controls' rounding rather than bit for bit.
#[test]
fn the_page_batches_its_ambient_and_point_lights() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = page::init();
    page::animate(&mut app);

    let reference = committed();
    let scenario = &reference["scenarios"]["page"];

    // The lights the page made, in the order three's page made them.
    let lights: Vec<ObjectRef> = app.point_lights.iter().map(|o| o.light.clone()).collect();
    let want = scenario["lights"].as_array().expect("lights");
    assert_eq!(lights.len() + 1, want.len(), "the page's lights");
    for (light, w) in lights.iter().zip(&want[1..]) {
        let object = light.borrow();
        let l = object.light().unwrap();
        let mut position = three_rs::Vector3::default();
        position.set_from_matrix_position(&object.matrix_world);
        assert_close(
            "a page light's position",
            &floats(&w["position"], "position"),
            &[position.x, position.y, position.z],
            1e-12,
        );
        assert_close(
            "a page light's colour",
            &floats(&w["color"], "color"),
            &[l.light.color.r, l.light.color.g, l.light.color.b],
            1e-12,
        );
    }

    let lighting = app
        .lighting
        .as_ref()
        .expect("the page starts in dynamic mode");
    let node = lighting.get_node(&app.scene);
    assert_data_nodes(
        "page",
        "the committed fixture",
        &node,
        &scenario["dataNodes"],
        1e-9,
    );
}
