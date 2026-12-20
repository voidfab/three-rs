//! A glTF mesh's `normalScale` as three's own `GLTFLoader` leaves it, plain
//! and under `EXT_mesh_gpu_instancing` (TRS58).
//!
//! `assignFinalMaterial` clones the material of a mesh with no `tangent`
//! attribute and flips `normalScale.y` (mrdoob/three.js#11438: the derivative
//! tangent frame has the other handedness). `GLTFMeshGpuInstancing.createNodeMesh`
//! then runs the `InstancedMesh` it builds through `assignFinalMaterial` once
//! more. The cache key of that second call is the first clone's uuid, so it
//! clones again and flips `y` back: three draws the instanced helmets of
//! `webgl_loader_gltf_instancing` with `normalScale ( 1, 1 )`, the same helmet
//! uninstanced with `( 1, -1 )`. With the port's single flip every instanced
//! helmet's normal map leaned the other way along its bitangent: 319 of 100000
//! off three's frames with antialias off, 1 with the scale flipped back.
//!
//! The numbers are three's (`tools/gltf_normal_scale_reference.mjs`, three's
//! loader under node, over the DamagedHelmet files of the three.js checkout);
//! where there is a checkout and node the script runs again and the port is
//! held to its output too.

use std::process::Command;

use serde_json::{json, Value};
use three_rs::loaders::GltfLoader;

const PLAIN: &str = "examples/models/gltf/DamagedHelmet/glTF/DamagedHelmet.gltf";
const INSTANCED: &str =
    "examples/models/gltf/DamagedHelmet/glTF-instancing/DamagedHelmetGpuInstancing.gltf";

/// Under `CI` a missing checkout or node is a failure, as in
/// `tests/gltf_extensions.rs`; locally it is a skip.
fn skip(reason: &str) {
    if std::env::var_os("CI").is_some() {
        panic!("tests/gltf_normal_scale.rs cannot run: {reason}");
    }
    eprintln!("skipping: {reason}");
}

/// Every mesh of the file the port builds, as the script prints three's: its
/// name and its material's `normalScale`.
fn port(file: &str) -> Value {
    let gltf = GltfLoader::load(three_rs::testing::three_js_dir().join(file))
        .unwrap_or_else(|e| panic!("{file}: {e}"));
    let mut meshes = Vec::new();
    gltf.scene.traverse(&mut |object| {
        let object = object.borrow();
        if let Some(material) = object.material() {
            meshes.push(json!({
                "name": object.name,
                "normalScale": [material.normal_scale.x, material.normal_scale.y],
            }));
        }
    });
    Value::Array(meshes)
}

/// Three's output without the object types (`InstancedMesh` keeps `Mesh`'s
/// `type` in three), its numbers as `f64`.
fn names_and_scales(three: &Value) -> Value {
    Value::Array(
        three
            .as_array()
            .expect("a list of meshes")
            .iter()
            .map(|mesh| {
                // JSON's 1 and the port's 1.0 are different `Value`s.
                let scale: Vec<f64> = mesh["normalScale"]
                    .as_array()
                    .expect("normalScale")
                    .iter()
                    .map(|v| v.as_f64().expect("a number"))
                    .collect();
                json!({ "name": mesh["name"], "normalScale": scale })
            })
            .collect(),
    )
}

#[test]
fn an_instanced_mesh_keeps_three_s_twice_flipped_normal_scale() {
    let three_dir = three_rs::testing::three_js_dir();
    if !three_dir.join(INSTANCED).exists() {
        return skip(&format!(
            "no DamagedHelmet models under {} (set THREE_JS_DIR)",
            three_dir.display()
        ));
    }

    // tools/gltf_normal_scale_reference.mjs over three.js r187.
    let mesh = "node_damagedHelmet_-6514";
    assert_eq!(
        port(PLAIN),
        json!([{ "name": mesh, "normalScale": [1.0, -1.0] }]),
        "the plain helmet: one flip, as three's assignFinalMaterial makes"
    );
    assert_eq!(
        port(INSTANCED),
        json!([{ "name": mesh, "normalScale": [1.0, 1.0] }]),
        "the instanced helmet: flipped twice, as three's createNodeMesh makes"
    );

    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tools/gltf_normal_scale_reference.mjs");
    let output = match Command::new("node").arg(&script).arg(&three_dir).output() {
        Ok(output) => output,
        Err(error) => return skip(&format!("cannot run node ({error})")),
    };
    assert!(
        output.status.success(),
        "the reference script failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let three: Value = serde_json::from_slice(&output.stdout).expect("the script prints JSON");
    for file in [PLAIN, INSTANCED] {
        assert_eq!(
            port(file),
            names_and_scales(&three[file]),
            "{file}: the port against three's loader run now"
        );
    }
}
