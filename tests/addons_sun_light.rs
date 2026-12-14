//! Grades the [`three_rs::addons::lights::SunLight`] cascade fit against
//! three.js' `examples/jsm/lights/SunLightShadow.js` itself.
//!
//! `tools/sun_light_shadow_reference.mjs` runs three's `SunLight` under node
//! through four scenarios — the `webgpu_lights_sunlight` page's own frame, a
//! walked and turned camera, a sun straight overhead under a short view
//! camera with a wide filter and a non-square map, and an orthographic view
//! camera — and writes what `shadow.updateMatrices( sun, camera )` leaves to
//! `tests/fixtures/sun_light_shadow.json`: the splits, the cascade data, the
//! atlas viewports, and per cascade the camera's frustum, position and
//! quaternion and the shadow matrix. This file runs the identical scenarios
//! through the port and asserts every number matches to [`TOLERANCE`]
//! (relative, for the large distances).
//!
//! The fixture is committed, so the comparison runs everywhere. Where there is
//! also a three.js checkout and node, the script is run again into a scratch
//! file and the port is held to that too.

use std::path::{Path, PathBuf};
use std::process::Command;

use three_rs::addons::lights::SunLight;
use three_rs::cameras::{OrthographicCamera, PerspectiveCamera};
use three_rs::core::ObjectRef;
use three_rs::lights::{LightKind, SunViewCamera, SUN_CASCADE_COUNT};
use three_rs::math::math_utils::deg_to_rad;
use three_rs::math::{Color, Vector2, Vector3};

/// How close the port has to be, relative to the size of the number (the
/// fit works in hundreds of units). Both sides are f64 doing the same
/// operations in the same order; the slack is for `sqrt` / `pow` and the
/// matrix inverse's last bits.
const TOLERANCE: f64 = 1e-9;

const SCRIPT: &str = "tools/sun_light_shadow_reference.mjs";
const FIXTURE: &str = "tests/fixtures/sun_light_shadow.json";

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
        record.push("splits", &numbers(&value["splits"]));
        for (i, d) in value["data"].as_array().expect("data").iter().enumerate() {
            record.push(format!("data[{i}]"), &numbers(d));
        }
        for (i, v) in value["viewports"]
            .as_array()
            .expect("viewports")
            .iter()
            .enumerate()
        {
            record.push(format!("viewports[{i}]"), &numbers(v));
        }
        for (i, c) in value["cascades"]
            .as_array()
            .expect("cascades")
            .iter()
            .enumerate()
        {
            record.push(format!("cascade[{i}].frustum"), &numbers(&c["frustum"]));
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

/// The shadow settings a scenario changes from `SunLightShadow`'s defaults.
#[derive(Default)]
struct Settings {
    far: Option<f64>,
    near: Option<f64>,
    map_size: Option<(f64, f64)>,
    radius: Option<f64>,
}

/// `new SunLight()`, placed, `updateMatrixWorld()`, the settings, then
/// `shadow.updateMatrices( sun, camera )` — through the light's own shadow,
/// as the renderer's shadow pass calls it.
fn fit(view: SunViewCamera, sun_position: Option<Vector3>, settings: Settings) -> Record {
    let sun: ObjectRef = SunLight::new(Color::from_hex(0xffffff), 1.0);
    if let Some(position) = sun_position {
        sun.borrow_mut().position = position;
    }
    sun.borrow_mut().update_matrix_world(None);
    let world = sun.borrow().matrix_world;
    let light_position = Vector3::new(world.elements[12], world.elements[13], world.elements[14]);

    let mut object = sun.borrow_mut();
    let light = object.light_mut().expect("a light");
    let shadow = light.shadow.as_mut().expect("a SunLightShadow");
    if let Some(far) = settings.far {
        shadow.camera.set_far(far);
    }
    if let Some(near) = settings.near {
        shadow.camera.set_near(near);
    }
    if let Some((x, y)) = settings.map_size {
        shadow.map_size = Vector2::new(x, y);
    }
    if let Some(radius) = settings.radius {
        shadow.radius = radius;
    }
    let (near, far, map_size, radius) = (
        shadow.camera.near(),
        shadow.camera.far(),
        shadow.map_size,
        shadow.radius,
    );
    let cascades = shadow.cascades.as_mut().expect("the sun's cascades");
    cascades.update_matrices(near, far, map_size, radius, light_position, &view);

    let mut record = Record::default();
    record.push("splits", &cascades.cascade_splits);
    for (i, d) in cascades.cascade_data.iter().enumerate() {
        record.push(format!("data[{i}]"), &[d.x, d.y, d.z, d.w]);
    }
    for (i, v) in cascades.viewports.iter().enumerate() {
        record.push(format!("viewports[{i}]"), &[v.x, v.y, v.z, v.w]);
    }
    for (i, c) in cascades.cameras.iter().enumerate() {
        record.push(
            format!("cascade[{i}].frustum"),
            &[c.left, c.right, c.top, c.bottom, c.near, c.far],
        );
        let p = c.object.position;
        record.push(format!("cascade[{i}].position"), &[p.x, p.y, p.z]);
        let q = c.object.quaternion;
        record.push(format!("cascade[{i}].quaternion"), &[q.x, q.y, q.z, q.w]);
        record.push(
            format!("cascade[{i}].matrix"),
            &cascades.matrices[i].elements,
        );
    }
    record
}

fn perspective(
    fov: f64,
    aspect: f64,
    near: f64,
    far: f64,
    at: Vector3,
    look: Vector3,
) -> SunViewCamera {
    let mut camera = PerspectiveCamera::new(fov, aspect, near, far);
    camera.node.borrow_mut().position = at;
    camera.look_at(&look);
    camera.update_projection_matrix();
    camera.update_matrix_world();
    let matrix_world = camera.node.borrow().matrix_world;
    SunViewCamera {
        near,
        far,
        projection_matrix_inverse: camera.projection_matrix_inverse,
        matrix_world,
        is_perspective: true,
    }
}

fn spherical(phi_degrees: f64, theta_degrees: f64) -> Vector3 {
    let mut v = Vector3::default();
    v.set_from_spherical_coords(1.0, deg_to_rad(phi_degrees), deg_to_rad(theta_degrees));
    v
}

fn scenarios() -> Vec<(&'static str, Record)> {
    let page = fit(
        perspective(
            60.0,
            800.0 / 500.0,
            0.5,
            5000.0,
            Vector3::new(60.0, 8.0, 0.0),
            Vector3::new(-60.0, 8.0, 0.0),
        ),
        Some(spherical(80.0, 135.0)),
        Settings {
            far: Some(1000.0),
            map_size: Some((2048.0, 2048.0)),
            ..Settings::default()
        },
    );

    let walked = fit(
        perspective(
            60.0,
            800.0 / 500.0,
            0.5,
            5000.0,
            Vector3::new(20.25, 8.5, 3.125),
            Vector3::new(-80.0, 6.0, 10.0),
        ),
        Some(spherical(55.0, 200.0)),
        Settings {
            far: Some(700.0),
            map_size: Some((1024.0, 1024.0)),
            ..Settings::default()
        },
    );

    let overhead = fit(
        perspective(
            45.0,
            1.25,
            1.0,
            300.0,
            Vector3::new(3.0, 40.0, 10.0),
            Vector3::new(0.0, 0.0, 0.0),
        ),
        None,
        Settings {
            far: Some(500.0),
            map_size: Some((1024.0, 512.0)),
            radius: Some(3.0),
            ..Settings::default()
        },
    );

    let orthographic = {
        let mut camera = OrthographicCamera::new(-20.0, 20.0, 10.0, -10.0, 0.1, 200.0);
        camera.object.position = Vector3::new(5.0, 10.0, 30.0);
        camera.look_at(&Vector3::new(0.0, 0.0, 0.0));
        camera.update_projection_matrix();
        camera.update_matrix_world();
        fit(
            SunViewCamera {
                near: camera.near,
                far: camera.far,
                projection_matrix_inverse: camera.projection_matrix_inverse,
                matrix_world: camera.object.matrix_world,
                is_perspective: false,
            },
            Some(Vector3::new(-1.0, 2.0, 0.5)),
            Settings {
                far: Some(100.0),
                near: Some(2.0),
                map_size: Some((512.0, 512.0)),
                ..Settings::default()
            },
        )
    };

    vec![
        ("page", page),
        ("walked", walked),
        ("overhead", overhead),
        ("orthographic", orthographic),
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
    if !three.join("examples/jsm/lights/SunLightShadow.js").exists() {
        return skip(&format!(
            "no checkout at {} (set THREE_JS_DIR)",
            three.display()
        ));
    }

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("sun_light_shadow.json");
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
        for ((field, want), (_, got)) in expected.fields.iter().zip(&actual.fields) {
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

/// `new SunLight()`: at `Object3D.DEFAULT_UP`, no target, a shadow of two
/// cascades with `SunLightShadow`'s 1024² map and `( -5, 5, 5, -5, 0.5, 500 )`
/// camera, an atlas two maps across; `isSunLight`.
#[test]
fn a_new_sun_is_three_s() {
    let sun = SunLight::new(Color::from_hex(0xffffff), 1.0);
    assert!(SunLight::is_sun_light(&sun));
    let object = sun.borrow();
    assert_eq!(object.object_type, "SunLight");
    assert_eq!(
        (object.position.x, object.position.y, object.position.z),
        (0.0, 1.0, 0.0)
    );
    let light = object.light().expect("a light");
    assert_eq!(light.kind, LightKind::Directional);
    assert!(light.target.is_none(), "a sun has no target");
    let shadow = light.shadow.as_ref().expect("a shadow");
    assert_eq!((shadow.map_size.x, shadow.map_size.y), (1024.0, 1024.0));
    assert_eq!((shadow.camera.near(), shadow.camera.far()), (0.5, 500.0));
    let cascades = shadow.cascades.as_ref().expect("cascades");
    assert_eq!(cascades.cameras.len(), SUN_CASCADE_COUNT);
    let extents = shadow.frame_extents();
    assert_eq!((extents.x, extents.y), (2.0, 1.0));
}
