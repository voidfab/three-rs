//! Grades the [`three_rs::addons::csm::CsmShadowNode`] cascade fit against
//! three.js' `examples/jsm/csm/CSMShadowNode.js` and `CSMFrustum.js`
//! themselves.
//!
//! `tools/csm_shadow_node_reference.mjs` runs three's `CSMShadowNode` under
//! node through four scenarios — the `webgpu_shadowmap_csm` page's own frame
//! (four practical cascades, the camera through the page's `OrbitControls`),
//! three uniform cascades with a biased shadow, a light margin of 50 and
//! `fade`, five logarithmic cascades through an orthographic view camera with
//! a non-square map, and a custom split callback under a light straight
//! overhead — and writes what the first frame leaves (`_init()`,
//! `updateBefore()`, each cascade's `shadow.updateMatrices( lwLight )`) to
//! `tests/fixtures/csm_shadow_node.json`: the breaks, the cascade ranges,
//! the main frustum, every cascade's frustum, and per cascade the shadow's
//! bias, its camera's frustum, the placeholder light's position and target,
//! and the camera's position, quaternion and shadow matrix. This file runs
//! the identical scenarios through the port and asserts every number matches
//! to [`TOLERANCE`] (relative, for the large distances).
//!
//! The fixture is committed, so the comparison runs everywhere. Where there is
//! also a three.js checkout and node, the script is run again into a scratch
//! file and the port is held to that too.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::csm::{CsmCamera, CsmData, CsmMode, CsmShadowNode};
use three_rs::cameras::{OrthographicCamera, PerspectiveCamera};
use three_rs::core::ObjectRef;
use three_rs::lights::{DirectionalLight, ShadowCamera};
use three_rs::math::{Color, Vector3};

/// How close the port has to be, relative to the size of the number (the
/// fit works in hundreds of units). Both sides are f64 doing the same
/// operations in the same order; the slack is for `sqrt` / `pow` and the
/// matrix inverse's last bits.
const TOLERANCE: f64 = 1e-9;

const SCRIPT: &str = "tools/csm_shadow_node_reference.mjs";
const FIXTURE: &str = "tests/fixtures/csm_shadow_node.json";

/// What one fit leaves, flattened in the fixture's field order.
#[derive(Debug, Default)]
struct Record {
    fields: Vec<(String, f64)>,
}

impl Record {
    fn push(&mut self, name: impl Into<String>, values: &[f64]) {
        let name = name.into();
        for (i, v) in values.iter().enumerate() {
            self.fields.push((format!("{name}[{i}]"), *v));
        }
    }

    fn from_json(value: &serde_json::Value) -> Self {
        let numbers = |v: &serde_json::Value| -> Vec<f64> {
            v.as_array()
                .expect("an array")
                .iter()
                .map(|n| n.as_f64().expect("a number"))
                .collect()
        };
        let mut record = Record::default();
        record.push("breaks", &numbers(&value["breaks"]));
        record.push("ranges", &numbers(&value["ranges"]));
        record.push("main", &numbers(&value["main"]));
        for (i, f) in value["frustums"]
            .as_array()
            .expect("frustums")
            .iter()
            .enumerate()
        {
            record.push(format!("frustum[{i}]"), &numbers(f));
        }
        for (i, c) in value["cascades"]
            .as_array()
            .expect("cascades")
            .iter()
            .enumerate()
        {
            record.push(
                format!("cascade[{i}].bias"),
                &[c["bias"].as_f64().expect("a number")],
            );
            record.push(format!("cascade[{i}].frustum"), &numbers(&c["frustum"]));
            record.push(format!("cascade[{i}].light"), &numbers(&c["light"]));
            record.push(format!("cascade[{i}].position"), &numbers(&c["position"]));
            record.push(
                format!("cascade[{i}].quaternion"),
                &numbers(&c["quaternion"]),
            );
            record.push(format!("cascade[{i}].matrix"), &numbers(&c["matrix"]));
        }
        record
    }
}

/// The shadow settings a scenario's page gives its light.
struct Settings {
    map_size: (f64, f64),
    near: f64,
    far: f64,
    extent: f64,
    bias: Option<f64>,
}

/// `new DirectionalLight( color, intensity )` with `castShadow` and the
/// scenario's shadow, at `position`.
fn directional(intensity: f64, position: Vector3, settings: &Settings) -> ObjectRef {
    let light = DirectionalLight::new(Color::from_hex(0xffffff), intensity);
    {
        let mut object = light.borrow_mut();
        object.cast_shadow = true;
        object.position = position;
        let shadow = object
            .light_mut()
            .expect("a light")
            .shadow
            .as_mut()
            .expect("a shadow");
        shadow.map_size.x = settings.map_size.0;
        shadow.map_size.y = settings.map_size.1;
        shadow.camera.set_near(settings.near);
        shadow.camera.set_far(settings.far);
        shadow.camera.set_bounds(
            -settings.extent,
            settings.extent,
            settings.extent,
            -settings.extent,
        );
        if let Some(bias) = settings.bias {
            shadow.bias = bias;
        }
    }
    light
}

fn vertices(frustum: &three_rs::addons::csm::CsmFrustum) -> Vec<f64> {
    frustum
        .vertices
        .near
        .iter()
        .chain(&frustum.vertices.far)
        .flat_map(|v| [v.x, v.y, v.z])
        .collect()
}

/// The node's first frame: `_init()`, `updateBefore()`, then each
/// cascade's `shadow.updateMatrices( lwLight )` (the light sits in a scene
/// at the origin, so the placeholders' positions are their world positions).
fn fit(camera: CsmCamera, light: &ObjectRef, data: CsmData, fade: bool) -> Record {
    let csm = CsmShadowNode::new(data);
    csm.borrow_mut().fade = fade;

    let (position, target, shadow) = {
        let object = light.borrow();
        let l = object.light().expect("a light");
        let target = l.target.as_ref().expect("a target").borrow().position;
        (
            object.position,
            target,
            l.shadow.as_ref().expect("a shadow").copied(),
        )
    };

    let mut node = csm.borrow_mut();
    node.init(&shadow, camera);
    node.update_before(&position, &target);

    let mut record = Record::default();
    record.push("breaks", &node.breaks);
    let ranges: Vec<f64> = node
        .cascade_ranges
        .iter()
        .flat_map(|v| [v.x, v.y])
        .collect();
    record.push("ranges", &ranges);
    record.push("main", &vertices(node.main_frustum.as_ref().expect("init")));
    for (i, frustum) in node.frustums.iter().enumerate() {
        record.push(format!("frustum[{i}]"), &vertices(frustum));
    }

    for (i, lw_light) in node.lights.iter_mut().enumerate() {
        let (p, t) = (lw_light.position, lw_light.target);
        lw_light.shadow.camera.update_projection_matrix();
        lw_light.shadow.update_matrices(p, t);

        let shadow = &lw_light.shadow;
        let ShadowCamera::Orthographic(c) = &shadow.camera else {
            panic!("a CSM cascade's camera is orthographic");
        };
        record.push(format!("cascade[{i}].bias"), &[shadow.bias]);
        record.push(
            format!("cascade[{i}].frustum"),
            &[c.left, c.right, c.top, c.bottom, c.near, c.far],
        );
        record.push(
            format!("cascade[{i}].light"),
            &[p.x, p.y, p.z, t.x, t.y, t.z],
        );
        let cp = c.object.position;
        record.push(format!("cascade[{i}].position"), &[cp.x, cp.y, cp.z]);
        let q = c.object.quaternion;
        record.push(format!("cascade[{i}].quaternion"), &[q.x, q.y, q.z, q.w]);
        record.push(format!("cascade[{i}].matrix"), &shadow.matrix.elements);
    }
    record
}

fn view(camera: &PerspectiveCamera) -> CsmCamera {
    CsmCamera {
        near: camera.near,
        far: camera.far,
        projection_matrix: camera.projection_matrix,
        matrix_world: camera.node.borrow().matrix_world,
    }
}

fn scenarios() -> Vec<(&'static str, Record)> {
    // 1. The page's own frame.
    let page = {
        let mut camera = PerspectiveCamera::new(70.0, 800.0 / 500.0, 0.1, 5000.0);
        let mut controls = OrbitControls::new(&mut camera);
        controls.max_polar_angle = std::f64::consts::PI / 2.0;
        camera.node.borrow_mut().position.set(60.0, 60.0, 0.0);
        controls.target = Vector3::new(-100.0, 10.0, 0.0);
        let _ = controls.update(&mut camera, None);
        camera.update_projection_matrix();
        camera.update_matrix_world();
        let mut position = Vector3::new(-1.0, -1.0, -1.0);
        position.normalize().multiply_scalar(-200.0);
        let light = directional(
            3.0,
            position,
            &Settings {
                map_size: (2048.0, 2048.0),
                near: 1.0,
                far: 2000.0,
                extent: 1000.0,
                bias: None,
            },
        );
        fit(
            view(&camera),
            &light,
            CsmData {
                cascades: 4,
                max_far: 1000.0,
                mode: CsmMode::Practical,
                ..CsmData::default()
            },
            false,
        )
    };

    // 2. Uniform, biased, a margin of 50, fade.
    let uniform = {
        let mut camera = PerspectiveCamera::new(50.0, 1.5, 0.5, 400.0);
        camera.node.borrow_mut().position.set(12.5, 7.25, -30.0);
        camera.look_at(&Vector3::new(-40.0, 2.0, 25.0));
        camera.update_projection_matrix();
        camera.update_matrix_world();
        let mut position = Vector3::new(0.4, 1.2, -0.7);
        position.multiply_scalar(100.0);
        let light = directional(
            1.0,
            position,
            &Settings {
                map_size: (1024.0, 1024.0),
                near: 0.5,
                far: 800.0,
                extent: 300.0,
                bias: Some(-0.0005),
            },
        );
        fit(
            view(&camera),
            &light,
            CsmData {
                cascades: 3,
                max_far: 600.0,
                mode: CsmMode::Uniform,
                light_margin: 50.0,
                ..CsmData::default()
            },
            true,
        )
    };

    // 3. Logarithmic through an orthographic view camera.
    let logarithmic = {
        let mut camera = OrthographicCamera::new(-40.0, 40.0, 25.0, -25.0, 0.1, 300.0);
        camera.object.position = Vector3::new(30.0, 50.0, 60.0);
        camera.look_at(&Vector3::new(0.0, 0.0, 0.0));
        camera.update_projection_matrix();
        camera.update_matrix_world();
        let light = directional(
            2.0,
            Vector3::new(-30.0, 80.0, 10.0),
            &Settings {
                map_size: (1024.0, 512.0),
                near: 1.0,
                far: 500.0,
                extent: 200.0,
                bias: None,
            },
        );
        fit(
            CsmCamera {
                near: camera.near,
                far: camera.far,
                projection_matrix: camera.projection_matrix,
                matrix_world: camera.object.matrix_world,
            },
            &light,
            CsmData {
                cascades: 5,
                mode: CsmMode::Logarithmic,
                ..CsmData::default()
            },
            false,
        )
    };

    // 4. A custom callback, a light straight overhead.
    let custom = {
        let mut camera = PerspectiveCamera::new(75.0, 1.0, 1.0, 2000.0);
        camera.node.borrow_mut().position.set(0.0, 25.0, 40.0);
        camera.look_at(&Vector3::new(10.0, 0.0, -10.0));
        camera.update_projection_matrix();
        camera.update_matrix_world();
        let light = directional(
            1.0,
            Vector3::new(0.0, 150.0, 0.0),
            &Settings {
                map_size: (512.0, 512.0),
                near: 1.0,
                far: 400.0,
                extent: 100.0,
                bias: None,
            },
        );
        fit(
            view(&camera),
            &light,
            CsmData {
                cascades: 2,
                max_far: 250.0,
                mode: CsmMode::Custom,
                custom_splits_callback: Some(Rc::new(|amount, near, far, target| {
                    for i in 1..amount {
                        target.push(
                            (near + (far - near) * (i as f64 / amount as f64).powf(2.0)) / far,
                        );
                    }
                    target.push(1.0);
                })),
                ..CsmData::default()
            },
            false,
        )
    };

    vec![
        ("page", page),
        ("uniform", uniform),
        ("logarithmic", logarithmic),
        ("custom", custom),
    ]
}

fn parse(text: &str, origin: &str) -> serde_json::Map<String, serde_json::Value> {
    let json: serde_json::Value =
        serde_json::from_str(text).unwrap_or_else(|e| panic!("{origin} is not JSON: {e}"));
    json.as_object()
        .unwrap_or_else(|| panic!("{origin} is not a JSON object"))
        .clone()
}

/// Under `CI` a missing checkout or node is a failure, as in
/// `tests/loaders_webp.rs`; locally it is a skip.
fn skip(reason: &str) -> Option<serde_json::Map<String, serde_json::Value>> {
    if std::env::var_os("CI").is_some() {
        panic!("the three.js re-run cannot run: {reason}");
    }
    eprintln!("not re-running three.js: {reason}");
    None
}

/// Runs the reference script into a scratch file, or says why it cannot.
fn live_reference() -> Option<serde_json::Map<String, serde_json::Value>> {
    let three = three_rs::testing::three_js_dir();
    if !three.join("examples/jsm/csm/CSMShadowNode.js").exists() {
        return skip(&format!(
            "no checkout at {} (set THREE_JS_DIR)",
            three.display()
        ));
    }

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("csm_shadow_node.json");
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

fn assert_matches(origin: &str, reference: &serde_json::Map<String, serde_json::Value>) {
    let ported = scenarios();
    assert_eq!(
        reference.len(),
        ported.len(),
        "{origin} has {} scenarios, the test {}",
        reference.len(),
        ported.len()
    );
    for (name, actual) in ported {
        let expected = Record::from_json(
            reference
                .get(name)
                .unwrap_or_else(|| panic!("{origin} has no scenario `{name}`")),
        );
        assert_eq!(
            expected.fields.len(),
            actual.fields.len(),
            "{name}: {origin} recorded {} numbers, the port {}",
            expected.fields.len(),
            actual.fields.len()
        );
        for ((field, want), (got_field, got)) in expected.fields.iter().zip(&actual.fields) {
            assert_eq!(field, got_field, "{name}: the records' fields diverge");
            let slack = TOLERANCE * want.abs().max(1.0);
            assert!(
                (want - got).abs() <= slack,
                "{name}: {field} is {got}, {origin} says {want} (off by {:e})",
                (want - got).abs()
            );
        }
    }
}

#[test]
fn matches_the_committed_fixture() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(root.join(FIXTURE))
        .unwrap_or_else(|e| panic!("{FIXTURE}: {e} (run `node {SCRIPT}`)"));
    assert_matches(FIXTURE, &parse(&text, FIXTURE));
}

#[test]
fn matches_three_js_run_now() {
    if let Some(reference) = live_reference() {
        assert_matches("the reference script", &reference);
    }
}

/// `new CSMShadowNode( light )`: three cascades, `maxFar` 100000, the
/// practical split, a light margin of 200, no fade, no camera until the first
/// setup.
#[test]
fn a_new_node_has_three_s_defaults() {
    let csm = CsmShadowNode::new(CsmData::default());
    let node = csm.borrow();
    assert_eq!(node.cascades, 3);
    assert_eq!(node.max_far, 100000.0);
    assert_eq!(node.mode, CsmMode::Practical);
    assert_eq!(node.light_margin, 200.0);
    assert!(!node.fade);
    assert!(node.camera.is_none());
    assert!(node.lights.is_empty());
}

/// `light.shadow.clone()` is `LightShadow.copy()`: the camera, intensity,
/// bias, radius, normal bias, blur samples and map size, and not the
/// shadow node — so a cascade's shadow does not hold the node that holds it.
#[test]
fn a_cascade_shadow_is_three_s_copy() {
    let light = directional(
        1.0,
        Vector3::new(1.0, 2.0, 3.0),
        &Settings {
            map_size: (256.0, 128.0),
            near: 2.0,
            far: 30.0,
            extent: 7.0,
            bias: Some(0.25),
        },
    );
    let mut object = light.borrow_mut();
    let shadow = object
        .light_mut()
        .expect("a light")
        .shadow
        .as_mut()
        .expect("a shadow");
    shadow.radius = 3.0;
    shadow.normal_bias = 0.5;
    shadow.csm = Some(CsmShadowNode::new(CsmData::default()));
    let copy = shadow.copied();
    assert!(copy.csm.is_none() && copy.shadow_node.is_none() && copy.filter_node.is_none());
    assert_eq!((copy.bias, copy.radius, copy.normal_bias), (0.25, 3.0, 0.5));
    assert_eq!((copy.map_size.x, copy.map_size.y), (256.0, 128.0));
    assert_eq!((copy.camera.near(), copy.camera.far()), (2.0, 30.0));
}
