//! `Object3D.rotation` and `Object3D.quaternion` kept in step, graded against
//! three.js' own `Object3D`.
//!
//! In three.js the two keep each other in step through their `_onChange`
//! callbacks: `rotation.set()`, a write to `rotation.x`, `rotation.copy()` or
//! `rotation.order` refreshes the quaternion `updateMatrix()` composes from,
//! and a quaternion write refreshes the Euler. The port's fields are plain, so
//! a direct write is picked up at the next `updateMatrix()` /
//! `updateMatrixWorld()` or the next `Object3D` method that reads either
//! field (see `Object3D::sync_rotation_and_quaternion`).
//!
//! `tools/object3d_rotation_reference.mjs` runs the scripts below under node
//! on three's `Object3D` and writes, after each, the child's world matrix,
//! quaternion and Euler to `tests/fixtures/object3d_rotation_sync.json`. This
//! file replays the identical scripts through the port and holds every number
//! to [`TOLERANCE`]. The fixture is committed, so the comparison runs
//! everywhere; where there is also a three.js checkout and node, the script
//! is run again into a scratch file and the port is held to that too.

use std::path::{Path, PathBuf};
use std::process::Command;

use three_rs::core::{Object3D, ObjectRef};
use three_rs::math::{Euler, EulerOrder, Vector3};

/// Both sides are f64 doing the same operations in the same order; the slack
/// is for the last bits of reassociation.
const TOLERANCE: f64 = 1e-9;

const SCRIPT: &str = "tools/object3d_rotation_reference.mjs";
const FIXTURE: &str = "tests/fixtures/object3d_rotation_sync.json";

#[derive(Debug, Clone)]
struct Step {
    matrix_world: [f64; 16],
    quaternion: [f64; 4],
    rotation: [f64; 3],
    order: String,
}

impl Step {
    fn from_json(value: &serde_json::Value) -> Self {
        let array = |key: &str| -> Vec<f64> {
            value[key]
                .as_array()
                .unwrap_or_else(|| panic!("reference step has no array `{key}`"))
                .iter()
                .map(|n| n.as_f64().expect("reference step is not numeric"))
                .collect()
        };
        Self {
            matrix_world: array("matrixWorld").try_into().expect("16 elements"),
            quaternion: array("quaternion").try_into().expect("4 components"),
            rotation: array("rotation").try_into().expect("3 angles"),
            order: value["order"].as_str().expect("an order").to_owned(),
        }
    }
}

struct Tree {
    root: ObjectRef,
    child: ObjectRef,
}

/// root > parent > child, the parent moved and turned by a field write of its
/// own, as the reference script builds it.
fn tree() -> Tree {
    let root = ObjectRef::new(Object3D::default());
    let parent = ObjectRef::new(Object3D::default());
    let child = ObjectRef::new(Object3D::default());
    root.add(&parent);
    parent.add(&child);
    parent.borrow_mut().position.set(0.5, -1.0, 2.0);
    parent.borrow_mut().rotation.y = 0.7;
    child.borrow_mut().position.set(1.0, 2.0, 3.0);
    Tree { root, child }
}

/// `root.updateMatrixWorld()`, then the child's world matrix, quaternion and
/// Euler.
fn record(t: &Tree) -> Step {
    t.root.update_matrix_world(false);
    let child = t.child.borrow();
    let q = child.quaternion;
    let r = child.rotation;
    Step {
        matrix_world: child.matrix_world.elements,
        quaternion: [q.x, q.y, q.z, q.w],
        rotation: [r.x, r.y, r.z],
        order: format!("{:?}", r.order),
    }
}

fn set() -> Vec<Step> {
    let t = tree();
    t.child.borrow_mut().rotation.set(0.5, 0.6, 0.0);
    vec![record(&t)]
}

fn fields() -> Vec<Step> {
    let t = tree();
    {
        let mut child = t.child.borrow_mut();
        child.rotation.x = 0.3;
        child.rotation.y = -1.1;
        child.rotation.z = 2.4;
    }
    vec![record(&t)]
}

fn accumulate() -> Vec<Step> {
    let t = tree();
    (0..3)
        .map(|_| {
            {
                let mut child = t.child.borrow_mut();
                child.rotation.y += 0.25;
                child.rotation.x -= 0.1;
            }
            record(&t)
        })
        .collect()
}

fn copy() -> Vec<Step> {
    let t = tree();
    t.child
        .borrow_mut()
        .rotation
        .copy(&Euler::new_with_order(0.2, 0.4, 0.6, EulerOrder::ZYX));
    vec![record(&t)]
}

fn order() -> Vec<Step> {
    let t = tree();
    t.child.borrow_mut().rotation.set(0.5, 0.6, 0.7);
    let before = record(&t);
    t.child.borrow_mut().rotation.order = EulerOrder::YXZ;
    vec![before, record(&t)]
}

fn quaternion() -> Vec<Step> {
    let t = tree();
    t.child
        .borrow_mut()
        .quaternion
        .set(0.1, 0.2, 0.3, 0.9)
        .normalize();
    vec![record(&t)]
}

fn quaternion_axis_angle() -> Vec<Step> {
    let t = tree();
    {
        let mut child = t.child.borrow_mut();
        child.rotation.set(1.0, 1.0, 1.0);
        child
            .quaternion
            .set_from_axis_angle(&Vector3::new(0.0, 0.6, 0.8), 1.2);
    }
    vec![record(&t)]
}

fn look_at() -> Vec<Step> {
    let t = tree();
    t.child.borrow_mut().rotation.set(1.0, 1.0, 1.0);
    t.child.look_at(&Vector3::new(4.0, -2.0, 7.0));
    vec![record(&t)]
}

fn rotate_after_field() -> Vec<Step> {
    let t = tree();
    {
        let mut child = t.child.borrow_mut();
        child.rotation.x = 0.4;
        child.rotate_y(0.3);
    }
    vec![record(&t)]
}

fn translate_after_field() -> Vec<Step> {
    let t = tree();
    {
        let mut child = t.child.borrow_mut();
        child.rotation.y = std::f64::consts::FRAC_PI_2;
        child.translate_z(2.0);
    }
    vec![record(&t)]
}

fn scenarios() -> Vec<(&'static str, Vec<Step>)> {
    vec![
        ("set", set()),
        ("fields", fields()),
        ("accumulate", accumulate()),
        ("copy", copy()),
        ("order", order()),
        ("quaternion", quaternion()),
        ("quaternion_axis_angle", quaternion_axis_angle()),
        ("look_at", look_at()),
        ("rotate_after_field", rotate_after_field()),
        ("translate_after_field", translate_after_field()),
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
/// `tests/addons_fly_controls.rs`; locally it is a skip.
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
    if !three.join("build/three.module.js").exists() {
        return skip(&format!(
            "no checkout at {} (set THREE_JS_DIR)",
            three.display()
        ));
    }

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("object3d_rotation_sync.json");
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

    let mut failures = Vec::new();
    for (name, actual) in ported {
        let expected: Vec<Step> = reference[name]
            .as_array()
            .unwrap_or_else(|| panic!("{origin} has no scenario `{name}`"))
            .iter()
            .map(Step::from_json)
            .collect();
        assert_eq!(
            expected.len(),
            actual.len(),
            "{name}: {origin} recorded {} steps, the port {}",
            expected.len(),
            actual.len()
        );

        for (index, (want, got)) in expected.iter().zip(&actual).enumerate() {
            let fields = [
                ("matrixWorld", &want.matrix_world[..], &got.matrix_world[..]),
                ("quaternion", &want.quaternion[..], &got.quaternion[..]),
                ("rotation", &want.rotation[..], &got.rotation[..]),
            ];
            for (field, w, g) in fields {
                let worst = w
                    .iter()
                    .zip(g)
                    .map(|(w, g)| (w - g).abs())
                    .fold(0.0_f64, f64::max);
                if worst > TOLERANCE || worst.is_nan() {
                    failures.push(format!(
                        "{name} step {index}: {field} off by {worst:e}\n  three.js: {w:?}\n  the port: {g:?}"
                    ));
                }
            }
            if want.order != got.order {
                failures.push(format!(
                    "{name} step {index}: order is {}, {origin} says {}",
                    got.order, want.order
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} mismatches against {origin}:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn matches_the_committed_fixture() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    assert_matches(FIXTURE, &parse(&text, FIXTURE));
}

#[test]
fn matches_three_js_run_now() {
    if let Some(reference) = live_reference() {
        assert_matches("three.js run now", &reference);
    }
}
