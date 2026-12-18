//! Grades what [`GltfLoader`] builds from a DCC export beyond its meshes
//! against three.js' own `GLTFLoader`: glTF cameras (`loadCamera`),
//! `KHR_lights_punctual` (`GLTFLightsExtension`), the scene graph the nodes
//! become (a node with one camera or light *is* it; with more than one thing,
//! a `Group` of them), and `CUBICSPLINE` animation
//! (`GLTFCubicSplineInterpolant`), sampled both through each track's own
//! interpolant and through an `AnimationMixer`.
//!
//! `tools/gltf_extensions_reference.mjs` loads [`FILES`] with three's loader
//! under node and writes what it built to
//! `tests/fixtures/gltf_extensions.json`; this file builds the same
//! description from the port and asserts every name, type and count is the
//! same and every number within [`TOLERANCE`]. The fixture is committed, so
//! the comparison runs everywhere; where there is also a three.js checkout
//! and node, the script runs again into a scratch file and the port is held to
//! that too, which catches a fixture gone stale against the pinned three.js.
//!
//! The files: `tests/gltf/extensions.gltf` (ours, written by
//! `tools/gltf_extensions_fixture.mjs`) and three Khronos glTF-Sample-Assets
//! models: `Cameras` and `InterpolationTest` (CC0-1.0) and the nodes and
//! lights of `LightsPunctualLamp` (CC-BY-4.0, (c) 2021 DGG; see
//! THIRD_PARTY_NOTICES.md).

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Map, Value};
use three_rs::animation::AnimationMixer;
use three_rs::core::ObjectRef;
use three_rs::lights::LightKind;
use three_rs::loaders::{Gltf, GltfCamera, GltfLoader};

const SCRIPT: &str = "tools/gltf_extensions_reference.mjs";
const FIXTURE: &str = "tests/fixtures/gltf_extensions.json";

/// The files the reference script loads, in its order.
const FILES: [&str; 6] = [
    "tests/gltf/extensions.gltf",
    "tests/gltf/khronos/Cameras.gltf",
    "tests/gltf/khronos/LightsPunctualLamp-lights.gltf",
    "tests/gltf/khronos/InterpolationTest.glb",
    "examples/gltf_authored_shot.gltf",
    "tests/gltf/khronos/SimpleInstancing.glb",
];

/// How close a number has to be. three keeps track values and every
/// interpolant's result in `Float32Array`s; the port works in f64, so the
/// slack is f32's: a relative 1e-6 plus an absolute 1e-6 for values near 0.
const TOLERANCE: f64 = 1e-6;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn xyz(v: three_rs::math::Vector3) -> Value {
    json!([v.x, v.y, v.z])
}

/// The script's `describe( object )`, from the port.
fn describe(gltf: &Gltf, node: &ObjectRef) -> Value {
    let object = node.borrow();
    let q = object.quaternion;
    let mut out = Map::new();
    out.insert("name".into(), json!(object.name));
    // three's `InstancedMesh` keeps `Mesh`'s `type` (it sets only
    // `isInstancedMesh`); three-rs names it, so the comparison reads it as
    // three's.
    let kind = match object.object_type {
        "InstancedMesh" => "Mesh",
        other => other,
    };
    out.insert("type".into(), json!(kind));
    out.insert("position".into(), xyz(object.position));
    out.insert("quaternion".into(), json!([q.x, q.y, q.z, q.w]));
    out.insert("scale".into(), xyz(object.scale));
    out.insert(
        "children".into(),
        json!(node
            .children()
            .iter()
            .map(|child| child.borrow().name.clone())
            .collect::<Vec<_>>()),
    );

    if object.is_camera {
        match gltf.camera(node) {
            Some(GltfCamera::Perspective(camera)) => {
                out.insert("fov".into(), json!(camera.fov));
                out.insert("aspect".into(), json!(camera.aspect));
                out.insert("near".into(), json!(camera.near));
                out.insert("far".into(), json!(camera.far));
                out.insert("zoom".into(), json!(camera.zoom));
            }
            Some(GltfCamera::Orthographic(ortho)) => {
                let camera = &ortho.camera;
                out.insert("left".into(), json!(camera.left));
                out.insert("right".into(), json!(camera.right));
                out.insert("top".into(), json!(camera.top));
                out.insert("bottom".into(), json!(camera.bottom));
                out.insert("near".into(), json!(camera.near));
                out.insert("far".into(), json!(camera.far));
                out.insert("zoom".into(), json!(camera.zoom));
            }
            None => panic!("camera node {} has no GltfCamera", object.name),
        }
    } else if let Some(light) = object.light() {
        let c = light.light.color;
        out.insert("color".into(), json!([c.r, c.g, c.b]));
        out.insert("intensity".into(), json!(light.light.intensity));
        if matches!(light.kind, LightKind::Point | LightKind::Spot) {
            out.insert("distance".into(), json!(light.distance));
            out.insert("decay".into(), json!(light.decay));
        }
        if light.kind == LightKind::Spot {
            out.insert("angle".into(), json!(light.angle));
            out.insert("penumbra".into(), json!(light.penumbra));
        }
        if let Some(target) = &light.target {
            out.insert(
                "target".into(),
                json!({
                    "position": xyz(target.borrow().position),
                    "childOfLight": target.parent().is_some_and(|p| ObjectRef::ptr_eq(&p, node)),
                }),
            );
        }
    } else if let Some(instanced) = object.payload.instanced_mesh() {
        out.insert("count".into(), json!(instanced.count));
        out.insert(
            "instanceMatrix".into(),
            json!(instanced.instance_matrix.array().to_vec()),
        );
        out.insert(
            "instanceColor".into(),
            instanced
                .instance_color
                .as_ref()
                .map_or(Value::Null, |color| json!(color.array().to_vec())),
        );
        // The custom instance attributes on the geometry's copy.
        let mut attributes = Map::new();
        for (name, attribute) in instanced.mesh.geometry.attributes() {
            if !attribute.is_instanced() {
                continue;
            }
            let values: Vec<f64> = (0..attribute.count())
                .flat_map(|i| (0..attribute.item_size).map(move |c| (i, c)))
                .map(|(i, c)| attribute.get_component(i, c))
                .collect();
            attributes.insert(
                name.to_string(),
                json!({ "itemSize": attribute.item_size, "values": values }),
            );
        }
        out.insert("instanceAttributes".into(), Value::Object(attributes));
    } else if let Some(primitive) = gltf.primitive(node) {
        let influences = primitive.morph_target_influences.borrow();
        if !influences.is_empty() {
            out.insert("morphTargetInfluences".into(), json!(*influences));
        }
    }

    Value::Object(out)
}

/// The script's `sampleTimes( times )`.
fn sample_times(times: &[f64]) -> Vec<f64> {
    let mut out = vec![times[0] - 0.25];
    for i in 0..times.len() {
        out.push(times[i]);
        if i + 1 < times.len() {
            let (t0, t1) = (times[i], times[i + 1]);
            out.extend([
                t0 + (t1 - t0) * 0.25,
                t0 + (t1 - t0) * 0.5,
                t0 + (t1 - t0) * 0.75,
            ]);
        }
    }
    out.push(times[times.len() - 1] + 0.3);
    out
}

/// One file as the script describes it.
fn port(file: &str) -> Value {
    let gltf = GltfLoader::load(root().join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));

    let cameras: Vec<Value> = gltf
        .cameras
        .iter()
        .map(|camera| describe(&gltf, camera.node()))
        .collect();

    let scenes: Vec<Value> = gltf
        .scenes
        .iter()
        .map(|scene| {
            let mut objects = Vec::new();
            scene.traverse(&mut |object| objects.push(describe(&gltf, object)));
            Value::Array(objects)
        })
        .collect();

    let mut animations = Vec::new();
    for clip in &gltf.animations {
        let tracks: Vec<Value> = clip
            .tracks
            .iter()
            .map(|track| {
                let mut interpolant = track
                    .create_interpolant(None)
                    .expect("a numeric track has an interpolant");
                let samples: Vec<Value> = sample_times(&track.times)
                    .into_iter()
                    .map(|t| json!([t, interpolant.evaluate(t).to_vec()]))
                    .collect();
                json!({
                    "name": track.name,
                    "type": track.value_type().value_type_name(),
                    "valueSize": track.get_value_size(),
                    "cubicSpline": track.is_gltf_cubic_spline(),
                    "times": track.times,
                    "samples": samples,
                })
            })
            .collect();

        let mut targets: Vec<String> = Vec::new();
        for track in &clip.tracks {
            let name = track.name[..track.name.rfind('.').unwrap()].to_string();
            if !targets.contains(&name) {
                targets.push(name);
            }
        }

        let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver()));
        let action = mixer.clip_action(clip, None, None);
        mixer.play(action);
        let mixed: Vec<Value> = sample_times(&clip.tracks[0].times)
            .into_iter()
            .filter(|&t| t >= 0.0)
            .map(|t| {
                mixer.set_time(t);
                let described: Vec<Value> = targets
                    .iter()
                    .map(|name| {
                        let object = gltf
                            .scene
                            .get_object_by_name(name)
                            .unwrap_or_else(|| panic!("{file}: no object {name}"));
                        describe(&gltf, &object)
                    })
                    .collect();
                json!([t, described])
            })
            .collect();
        mixer.stop_all_action();

        animations.push(json!({
            "name": clip.name,
            "duration": clip.duration,
            "tracks": tracks,
            "mixed": mixed,
        }));
    }

    json!({ "cameras": cameras, "scenes": scenes, "animations": animations })
}

/// Asserts `actual` is `expected`: the same shape, the same strings and
/// booleans, numbers within [`TOLERANCE`]. `at` names the place for the
/// message.
fn assert_same(at: &str, actual: &Value, expected: &Value) {
    match (actual, expected) {
        (Value::Number(a), Value::Number(e)) => {
            let (a, e) = (a.as_f64().unwrap(), e.as_f64().unwrap());
            assert!(
                (a - e).abs() <= TOLERANCE + TOLERANCE * e.abs(),
                "{at}: port {a}, three {e}"
            );
        }
        (Value::Array(a), Value::Array(e)) => {
            assert_eq!(
                a.len(),
                e.len(),
                "{at}: port has {} entries, three {}\nport:  {actual}\nthree: {expected}",
                a.len(),
                e.len()
            );
            for (i, (a, e)) in a.iter().zip(e).enumerate() {
                assert_same(&format!("{at}[{i}]"), a, e);
            }
        }
        (Value::Object(a), Value::Object(e)) => {
            let mut a_keys: Vec<_> = a.keys().collect();
            let mut e_keys: Vec<_> = e.keys().collect();
            a_keys.sort();
            e_keys.sort();
            assert_eq!(a_keys, e_keys, "{at}: the port's fields are not three's");
            for (key, e) in e {
                assert_same(&format!("{at}.{key}"), &a[key], e);
            }
        }
        _ => assert_eq!(actual, expected, "{at}"),
    }
}

fn assert_matches(origin: &str, reference: &Value) {
    let reference = reference
        .as_object()
        .unwrap_or_else(|| panic!("{origin} is not a JSON object"));
    let mut files: Vec<&str> = reference.keys().map(String::as_str).collect();
    let mut expected = FILES.to_vec();
    files.sort_unstable();
    expected.sort_unstable();
    assert_eq!(files, expected, "{origin} describes other files");
    for file in FILES {
        assert_same(&format!("{origin}: {file}"), &port(file), &reference[file]);
    }
}

fn fixture() -> Value {
    let text = std::fs::read_to_string(root().join(FIXTURE)).expect("the committed fixture");
    serde_json::from_str(&text).expect("the fixture is JSON")
}

#[test]
fn cameras_lights_and_cubic_splines_match_the_fixture() {
    assert_matches(FIXTURE, &fixture());
}

/// The parts of [`cameras_lights_and_cubic_splines_match_the_fixture`] an
/// episode author relies on, spelled out so a failure reads plainly.
#[test]
fn a_blender_shot_and_lamp_load_as_a_camera_and_a_light() {
    let gltf = GltfLoader::load(root().join("tests/gltf/extensions.gltf")).unwrap();

    // `gltf.cameras`: one per camera definition, the unused one included.
    assert_eq!(gltf.cameras.len(), 4);
    let lens = gltf.scene.get_object_by_name("Lens").unwrap();
    let Some(GltfCamera::Perspective(camera)) = gltf.camera(&lens) else {
        panic!("Lens is not a perspective camera");
    };
    assert!(
        ObjectRef::ptr_eq(&camera.node, &lens),
        "the camera is the node"
    );
    assert!((camera.fov - 0.6_f64.to_degrees()).abs() < 1e-9);
    assert_eq!((camera.aspect, camera.near, camera.far), (1.5, 0.1, 50.0));

    let key = gltf.scene.get_object_by_name("KeyLight").unwrap();
    let object = key.borrow();
    let light = object.light().expect("KeyLight is a light");
    assert_eq!(light.kind, LightKind::Spot);
    assert_eq!((light.light.intensity, light.distance), (40.0, 12.0));
    assert!((light.penumbra - (1.0 - 0.2 / 0.5)).abs() < 1e-12);
    assert_eq!(gltf.lights.len(), 10, "every light node in the graph");
}

/// `EXT_mesh_gpu_instancing`'s custom attributes land on a copy of the
/// geometry, one element per instance: the mesh two nodes share keeps its own
/// geometry clean, and `_COLOR_0` stays `instanceColor`.
#[test]
fn custom_instance_attributes_go_on_a_copy_of_the_geometry() {
    let gltf = GltfLoader::load(root().join("tests/gltf/extensions.gltf")).unwrap();
    let tufts = gltf.scene.get_object_by_name("Tufts").unwrap();
    let object = tufts.borrow();
    let instanced = object.payload.instanced_mesh().expect("an InstancedMesh");
    let id = instanced
        .mesh
        .geometry
        .get_attribute("_ID")
        .expect("the _ID attribute");
    assert!(id.is_instanced());
    assert_eq!((id.count(), id.item_size), (3, 1));
    assert_eq!(id.get_component(2, 0), 11.0);
    assert!(instanced.instance_color.is_some());
    assert!(instanced.mesh.geometry.get_attribute("_COLOR_0").is_none());
    assert!(instanced.mesh.geometry.get_attribute("position").is_some());

    let source = &gltf.primitive(&tufts).expect("the primitive").geometry;
    assert!(
        source.get_attribute("_ID").is_none(),
        "the shared geometry is untouched"
    );
}

/// A file that lists `KHR_lights_punctual` in `extensionsRequired` loads, as
/// three's does: the loader reads it now, so the required-extension check
/// (made fatal here, where three only warns) must not refuse it.
#[test]
fn a_file_requiring_lights_loads() {
    let mut json: Value =
        serde_json::from_slice(&std::fs::read(root().join("tests/gltf/extensions.gltf")).unwrap())
            .unwrap();
    json["extensionsRequired"] = json!(["KHR_lights_punctual"]);
    let gltf = GltfLoader::parse(&serde_json::to_vec(&json).unwrap(), root().to_path_buf())
        .expect("a file requiring KHR_lights_punctual loads");
    assert_eq!(gltf.lights.len(), 10);
}

/// Under `CI` a missing checkout or node is a failure, as in
/// `tests/loaders_webp.rs`; locally it is a skip.
fn skip(reason: &str) -> Option<Value> {
    if std::env::var_os("CI").is_some() {
        panic!("the three.js re-run cannot run: {reason}");
    }
    eprintln!("not re-running three.js: {reason}");
    None
}

fn live_reference() -> Option<Value> {
    let three = three_rs::testing::three_js_dir();
    if !three.join("examples/jsm/loaders/GLTFLoader.js").exists() {
        return skip(&format!(
            "no checkout at {} (set THREE_JS_DIR)",
            three.display()
        ));
    }

    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("gltf_extensions.json");
    let output = match Command::new("node")
        .arg(root().join(SCRIPT))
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
    Some(serde_json::from_str(&text).expect("the reference script's output is JSON"))
}

#[test]
fn cameras_lights_and_cubic_splines_match_three_live() {
    let Some(live) = live_reference() else {
        return;
    };
    assert_same("fixture vs live three", &fixture(), &live);
    assert_matches("live three", &live);
}
