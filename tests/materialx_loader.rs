//! Grades [`three_rs::addons::materialx_loader`] against three.js'
//! `MaterialXLoader` itself, over every document in three's
//! `examples/materialx/` (the twenty-five `webgpu_loader_materialx` loads).
//!
//! `tools/materialx_reference.mjs` runs three's loader under node and records,
//! per document, the log `parse()` returns and, per material, its name,
//! `transparent`, `side`, `thickness`, `alphaTest` and every node slot the
//! surface mappings write, in `tests/fixtures/materialx_loader.json`. This
//! file translates the same documents with the port and holds it to that:
//!
//! - the log, entry for entry (`[ code, nodeName ]`), less three's
//!   `texture-load-failed` (node cannot load an image; the port can) and the
//!   port's own `port-unwired`;
//! - the materials' names, `transparent` and `side`;
//! - each node slot the port has (colour, opacity, roughness, metalness,
//!   normal, emissive, position): set exactly where three's is;
//! - each slot the port holds as a number or a colour: the number three's
//!   slot holds, where it holds a constant.
//!
//! The documents are three's, so the test needs a three.js checkout
//! (`THREE_JS_DIR`); the fixture is committed, and where there is also node
//! the script is run again into a scratch file and the port is held to that
//! too.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
use three_rs::addons::materialx_loader::{LogCode, MaterialXLoader, UvSpace};
use three_rs::materials::{MeshBasicNodeMaterial, Side};
use three_rs::math::Color;

const SCRIPT: &str = "tools/materialx_reference.mjs";
const FIXTURE: &str = "tests/fixtures/materialx_loader.json";

fn skip(reason: &str) -> Option<Value> {
    if std::env::var_os("CI").is_some() {
        panic!("the three.js re-run cannot run: {reason}");
    }
    eprintln!("not re-running three.js: {reason}");
    None
}

fn materialx_dir() -> Option<PathBuf> {
    let dir = three_rs::testing::three_js_dir().join("examples/materialx");
    dir.exists().then_some(dir)
}

fn live_reference(three: &Path) -> Option<Value> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("materialx_loader.json");
    let output = match Command::new("node")
        .arg(root.join(SCRIPT))
        .arg(three)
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
    Some(serde_json::from_str(&text).expect("the reference script's output is JSON"))
}

fn side_name(side: Side) -> i64 {
    match side {
        Side::Front => 0,
        Side::Back => 1,
        Side::Double => 2,
    }
}

fn rgb(c: Color) -> [f64; 3] {
    [c.r, c.g, c.b]
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 * a.abs().max(b.abs()).max(1.0)
}

/// The slots the port holds as nodes, and whether the port's is set.
fn node_slot(m: &MeshBasicNodeMaterial, slot: &str) -> Option<bool> {
    Some(match slot {
        "colorNode" => m.color_node.is_some(),
        "opacityNode" => m.opacity_node.is_some(),
        "roughnessNode" => m.roughness_node.is_some(),
        "metalnessNode" => m.metalness_node.is_some(),
        "normalNode" => m.normal_node.is_some(),
        "emissiveNode" => m.emissive_node.is_some(),
        "positionNode" => m.position_node.is_some(),
        "alphaTestNode" => m.alpha_test_node.is_some(),
        _ => return None,
    })
}

/// The slots the port holds as a number, and the port's number.
fn number_slot(m: &MeshBasicNodeMaterial, slot: &str) -> Option<f64> {
    Some(match slot {
        "specularIntensityNode" => m.specular_intensity,
        "iorNode" => m.ior,
        "transmissionNode" => m.transmission,
        "thicknessNode" => m.thickness,
        "iridescenceNode" => m.iridescence,
        "iridescenceIORNode" => m.iridescence_ior,
        "iridescenceThicknessNode" => m.iridescence_thickness_range[1],
        "sheenRoughnessNode" => m.sheen_roughness,
        "clearcoatNode" => m.clearcoat,
        "clearcoatRoughnessNode" => m.clearcoat_roughness,
        "dispersionNode" => m.dispersion,
        "attenuationDistanceNode" => m.attenuation_distance,
        _ => return None,
    })
}

/// The slots the port holds as a colour, and the port's colour.
fn color_slot(m: &MeshBasicNodeMaterial, slot: &str) -> Option<[f64; 3]> {
    Some(match slot {
        "specularColorNode" => rgb(m.specular_color),
        "attenuationColorNode" => rgb(m.attenuation_color),
        _ => return None,
    })
}

fn check(reference: &Value, dir: &Path, origin: &str) {
    let documents = reference.as_object().expect("an object of documents");
    assert_eq!(documents.len(), 25, "{origin}: three's examples/materialx");
    let mut failures = Vec::new();
    for (file, expected) in documents {
        let result = MaterialXLoader::new()
            .set_path(dir)
            .set_uv_space(UvSpace::TopLeft)
            .set_throw_on_errors(false)
            .load(file)
            .unwrap_or_else(|e| panic!("{file}: {e}"));

        let three_log: Vec<(String, Option<String>)> = expected["log"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                (
                    e[0].as_str().unwrap().to_string(),
                    e[1].as_str().map(str::to_string),
                )
            })
            .filter(|(code, _)| code != "texture-load-failed")
            .collect();
        let port_log: Vec<(String, Option<String>)> = result
            .log
            .iter()
            .filter(|e| !matches!(e.code, LogCode::TextureLoadFailed | LogCode::PortUnwired))
            .map(|e| (e.code.label().to_string(), e.node_name.clone()))
            .collect();
        if three_log != port_log {
            failures.push(format!("{file}: log {port_log:?}, three {three_log:?}"));
        }

        let three_materials = expected["materials"].as_array().unwrap();
        let names: Vec<&str> = result.materials.iter().map(|(n, _)| n.as_str()).collect();
        let three_names: Vec<&str> = three_materials
            .iter()
            .map(|m| m["name"].as_str().unwrap())
            .collect();
        if names != three_names {
            failures.push(format!(
                "{file}: materials {names:?}, three {three_names:?}"
            ));
            continue;
        }
        for ((name, m), t) in result.materials.iter().zip(three_materials) {
            let at = format!("{file} {name}");
            if m.transparent != t["transparent"].as_bool().unwrap() {
                failures.push(format!("{at}: transparent {}", m.transparent));
            }
            if side_name(m.side) != t["side"].as_i64().unwrap() {
                failures.push(format!("{at}: side {:?}", m.side));
            }
            for (slot, value) in t["slots"].as_object().unwrap() {
                if let Some(set) = node_slot(m, slot) {
                    if set != !value.is_null() {
                        failures.push(format!("{at}: {slot} set {set}, three {value}"));
                    }
                } else if let Some(port) = number_slot(m, slot) {
                    if let Some(n) = value.as_f64() {
                        if !close(port, n) {
                            failures.push(format!("{at}: {slot} {port}, three {n}"));
                        }
                    }
                } else if let Some(port) = color_slot(m, slot) {
                    if let Some(c) = value.as_array() {
                        let c: Vec<f64> = c.iter().map(|v| v.as_f64().unwrap()).collect();
                        if c.len() >= 3 && !(0..3).all(|k| close(port[k], c[k])) {
                            failures.push(format!("{at}: {slot} {port:?}, three {c:?}"));
                        }
                    }
                }
            }
            if t["slots"]["thicknessNode"].is_null() {
                if let Some(th) = t["thickness"].as_f64() {
                    if !close(m.thickness, th) {
                        failures.push(format!("{at}: thickness {}, three {th}", m.thickness));
                    }
                }
            }
            if let Some(a) = t["alphaTest"].as_f64() {
                if !close(m.alpha_test, a) {
                    failures.push(format!("{at}: alphaTest {}, three {a}", m.alpha_test));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{origin}:\n{}", failures.join("\n"));
}

#[test]
fn every_document_of_three_translates_as_three_translates_it() {
    let Some(dir) = materialx_dir() else {
        skip("no three.js checkout (set THREE_JS_DIR)");
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(root.join(FIXTURE)).expect("the committed fixture");
    let fixture: Value = serde_json::from_str(&text).expect("the fixture is JSON");
    check(&fixture, &dir, FIXTURE);
    let three = three_rs::testing::three_js_dir();
    if let Some(live) = live_reference(&three) {
        assert_eq!(live, fixture, "{FIXTURE} is not what three.js builds now");
    }
}
