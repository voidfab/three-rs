//! Grades [`three_rs::addons::loft_geometry`] against three.js'
//! `examples/jsm/geometries/LoftGeometry.js` itself.
//!
//! `tools/loft_geometry_reference.mjs` runs the JS under node over eight
//! inputs (the class's JSDoc example, an open twisting ribbon, a turning and
//! shrinking star, clockwise rings along x, a zero-length loft, a collapsed
//! section, and the two inputs three refuses) and writes every array in full
//! to `tests/fixtures/loft_geometry.json`. This file builds the same lofts
//! through the port and asserts every value matches.
//!
//! The fixture is committed, so the comparison runs everywhere. Where there is
//! also a three.js checkout and node, the script is run again into a scratch
//! file and the port is held to that too.

use std::f64::consts::PI;
use std::path::{Path, PathBuf};
use std::process::Command;

use three_rs::addons::loft_geometry::{loft_geometry, LoftGeometry, LoftOptions};
use three_rs::core::Index;
use three_rs::math::Vector3;

/// How close a vertex value has to be. Both sides compute the sections and
/// the arc lengths in f64 in the same order and store `f32`; the slack is a
/// last-bit difference in `sin` / `cos` / `sqrt` between V8 and Rust's libm
/// that rounds to a neighbouring `f32`.
const VALUE_TOLERANCE: f64 = 1e-6;

const SCRIPT: &str = "tools/loft_geometry_reference.mjs";
const FIXTURE: &str = "tests/fixtures/loft_geometry.json";

fn v(x: f64, y: f64, z: f64) -> Vector3 {
    Vector3::new(x, y, z)
}

fn doc() -> LoftGeometry {
    let mut sections = Vec::new();
    for i in 0..=10 {
        let radius = 2.0 + (f64::from(i) * 0.8).sin();
        let points = (0..32)
            .map(|j| {
                let angle = f64::from(j) / 32.0 * PI * 2.0;
                v(angle.sin() * radius, f64::from(i), angle.cos() * radius)
            })
            .collect();
        sections.push(points);
    }
    loft_geometry(
        &sections,
        LoftOptions {
            cap_start: true,
            cap_end: true,
            ..LoftOptions::default()
        },
    )
}

fn ribbon() -> LoftGeometry {
    let mut sections = Vec::new();
    for i in 0..24 {
        let t = f64::from(i) / 23.0;
        let twist = t * PI * 2.0;
        let (cx, cy, cz) = ((t * PI).cos() * 3.0, t * 4.0, (t * PI).sin() * 3.0);
        let (dx, dz) = (twist.cos() * 0.5, twist.sin() * 0.5);
        sections.push(vec![v(cx - dx, cy, cz - dz), v(cx + dx, cy, cz + dz)]);
    }
    loft_geometry(
        &sections,
        LoftOptions {
            closed: false,
            ..LoftOptions::default()
        },
    )
}

fn star() -> LoftGeometry {
    let mut sections = Vec::new();
    for i in 0..16 {
        let turn = f64::from(i) * 0.08;
        let scale = 1.0 - f64::from(i) / 30.0;
        let points = (0..10)
            .map(|j| {
                let angle = f64::from(j) / 10.0 * PI * 2.0 + turn;
                let radius = if j % 2 == 0 { 1.0 } else { 0.45 } * scale;
                v(
                    angle.sin() * radius,
                    f64::from(i) * 0.25,
                    angle.cos() * radius,
                )
            })
            .collect();
        sections.push(points);
    }
    loft_geometry(
        &sections,
        LoftOptions {
            cap_start: true,
            cap_end: true,
            ..LoftOptions::default()
        },
    )
}

fn xaxis() -> LoftGeometry {
    let mut sections = Vec::new();
    for i in 0..3 {
        let r = 1.0 + f64::from(i) * 0.2;
        let points = (0..6)
            .map(|j| {
                let angle = -f64::from(j) / 6.0 * PI * 2.0;
                v(f64::from(i) * 1.5, angle.cos() * r, angle.sin() * r)
            })
            .collect();
        sections.push(points);
    }
    loft_geometry(
        &sections,
        LoftOptions {
            cap_start: true,
            cap_end: true,
            ..LoftOptions::default()
        },
    )
}

fn ring(y: f64) -> Vec<Vector3> {
    (0..8)
        .map(|j| {
            let angle = f64::from(j) / 8.0 * PI * 2.0;
            v(angle.sin(), y, angle.cos())
        })
        .collect()
}

fn scenarios() -> Vec<(&'static str, LoftGeometry)> {
    let defaults = LoftOptions::default();
    vec![
        ("doc", doc()),
        ("ribbon", ribbon()),
        ("star", star()),
        ("xaxis", xaxis()),
        ("flat", loft_geometry(&[ring(0.0), ring(0.0)], defaults)),
        (
            "point",
            loft_geometry(&[ring(0.0), ring(1.0), vec![v(0.0, 2.0, 0.0); 8]], defaults),
        ),
        ("one", loft_geometry(&[ring(0.0)], defaults)),
        (
            "ragged",
            loft_geometry(&[ring(0.0), ring(1.0)[..5].to_vec()], defaults),
        ),
    ]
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
        .join("examples/jsm/geometries/LoftGeometry.js")
        .exists()
    {
        return skip(&format!(
            "no checkout at {} (set THREE_JS_DIR)",
            three.display()
        ));
    }

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("loft_geometry.json");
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

fn floats(loft: &LoftGeometry, name: &str) -> Option<Vec<f64>> {
    loft.geometry
        .get_attribute(name)
        .map(|a| a.array().iter().map(|&v| f64::from(v)).collect())
}

fn reference_floats(want: &serde_json::Value) -> Option<Vec<f64>> {
    want.as_array().map(|a| {
        a.iter()
            .map(|v| v.as_f64().expect("a number"))
            .collect::<Vec<_>>()
    })
}

fn assert_loft(origin: &str, name: &str, want: &serde_json::Value, loft: &LoftGeometry) {
    assert_eq!(
        want["type"].as_str(),
        Some(LoftGeometry::TYPE),
        "{name}: type against {origin}"
    );
    assert_eq!(
        want["closed"].as_bool(),
        Some(loft.options.closed),
        "{name}: closed against {origin}"
    );
    assert_eq!(
        want["capStart"].as_bool(),
        Some(loft.options.cap_start),
        "{name}: capStart against {origin}"
    );
    assert_eq!(
        want["capEnd"].as_bool(),
        Some(loft.options.cap_end),
        "{name}: capEnd against {origin}"
    );
    assert_eq!(
        want["sections"].as_u64(),
        Some(loft.sections.len() as u64),
        "{name}: sections against {origin}"
    );

    for attribute in ["position", "normal", "uv"] {
        let got = floats(loft, attribute);
        let expected = reference_floats(&want[attribute]);
        match (&got, &expected) {
            (None, None) => {}
            (Some(got), Some(expected)) => {
                assert_eq!(
                    got.len(),
                    expected.len(),
                    "{name}: {attribute} length against {origin}"
                );
                for (i, (g, e)) in got.iter().zip(expected).enumerate() {
                    assert!(
                        (g - e).abs() <= VALUE_TOLERANCE,
                        "{name}: {attribute}[{i}] is {g}, {origin} has {e}"
                    );
                }
            }
            _ => panic!(
                "{name}: {attribute} is {:?} here and {:?} in {origin}",
                got.map(|a| a.len()),
                expected.map(|a| a.len())
            ),
        }
    }

    let (index_type, index): (Option<&str>, Option<Vec<u64>>) = match &loft.geometry.index {
        None => (None, None),
        Some(Index::U16(v)) => (
            Some("Uint16Array"),
            Some(v.iter().map(|&i| u64::from(i)).collect()),
        ),
        Some(Index::U32(v)) => (
            Some("Uint32Array"),
            Some(v.iter().map(|&i| u64::from(i)).collect()),
        ),
    };
    assert_eq!(
        index_type,
        want["indexType"].as_str(),
        "{name}: index type against {origin}"
    );
    let expected_index = want["index"].as_array().map(|a| {
        a.iter()
            .map(|i| i.as_u64().expect("an index"))
            .collect::<Vec<_>>()
    });
    assert_eq!(index, expected_index, "{name}: index against {origin}");
}

fn assert_all(origin: &str, reference: &serde_json::Map<String, serde_json::Value>) {
    let scenarios = scenarios();
    assert_eq!(
        reference.len(),
        scenarios.len(),
        "{origin} has {} scenarios, the test {}",
        reference.len(),
        scenarios.len()
    );
    for (name, loft) in &scenarios {
        let want = reference
            .get(*name)
            .unwrap_or_else(|| panic!("{origin} has no `{name}`"));
        assert_loft(origin, name, want, loft);
    }
}

#[test]
fn lofts_match_the_committed_fixture() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(root.join(FIXTURE)).expect("the committed fixture");
    assert_all(FIXTURE, &parse(&text, FIXTURE));
}

#[test]
fn lofts_match_three_js_run_now() {
    if let Some(reference) = live_reference() {
        assert_all("three.js under node", &reference);
    }
}

/// A closed loft's seam is two vertices per section with one normal: the
/// average of the two that `computeVertexNormals()` gave them.
#[test]
fn a_closed_seam_shares_one_normal() {
    let loft = doc();
    let normal = loft.geometry.get_attribute("normal").unwrap();
    let points_per_row = 33;
    for i in 0..11 {
        let (a, b) = (i * points_per_row, i * points_per_row + 32);
        assert_eq!(
            (normal.get_x(a), normal.get_y(a), normal.get_z(a)),
            (normal.get_x(b), normal.get_y(b), normal.get_z(b)),
            "row {i}"
        );
    }
}
