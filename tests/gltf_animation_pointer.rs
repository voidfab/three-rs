//! Grades [`GltfLoader`]'s `KHR_animation_pointer` against three.js:
//! `GLTFLoader` (r187) with the plugin three's
//! `webgl_loader_gltf_animation_pointer` page registers,
//! `@needle-tools/three-animation-pointer` 1.0.7 (vendored in
//! tools/vendor/three-animation-pointer/).
//!
//! `tools/gltf_animation_pointer_reference.mjs` loads [`FILES`] that way
//! under node and writes, per clip, every track (the name the plugin gives a
//! pointer, its type, its values sampled through its interpolant) and what an
//! `AnimationMixer` playing the clip does to the nodes, lights and cameras it
//! names and to every mesh's material, into
//! `tests/fixtures/gltf_animation_pointer.json`. This file builds the same
//! description from the port and holds every name, type and count to it and
//! every number within [`TOLERANCE`]. Where there is a three.js checkout and
//! node, the script runs again into a scratch file and the port is held to
//! that too.
//!
//! The files: `tests/gltf/animation_pointer.gltf` (ours, written by
//! `tools/gltf_animation_pointer_fixture.mjs`) and the Khronos
//! glTF-Sample-Assets `PotOfCoalsAnimationPointer`, cut to its animation,
//! materials and nodes (CC-BY-4.0, (c) 2024 Darmstadt Graphics Group GmbH,
//! Eric Chadwick; see THIRD_PARTY_NOTICES.md). The pot animates its texture
//! transforms' `rotation`, which the plugin does not map: its tracks bind to
//! nothing, in three and here. `examples/gltf_pointer_dusk.gltf` is the
//! fork's own scene (`tools/gltf_pointer_dusk.mjs`): its sky, sun, lamps,
//! banner, mist and lens all move on pointers.
//!
//! One clip, `Cubic`, is held to three differently: the plugin plays a
//! `CUBICSPLINE` pointer's tangent triples linearly (see
//! `src/loaders/gltf_animation_pointer.rs`), and the port plays it through
//! `GLTFCubicSplineInterpolant`, so its pointer track is held to three's
//! plain channel over the same sampler.
//!
//! One clip, `Visibility` (`KHR_node_visibility`, TRS46), is held to what the
//! plugin means rather than what three draws: the plugin makes each pointer a
//! `BooleanKeyframeTrack` (an `UNSIGNED_BYTE` output, `v > 0`), but through
//! `Uint8Array.map` its values stay the numbers 1 and 0, the mixer sets
//! `visible` to those numbers, and three's renderers hide an object only when
//! `visible === false`, so in three the node never hides. The tracks are held
//! to three's as they are; an object's `visible` that three left a number is
//! read as the boolean it stands for (`plugin_meant`), and the port hides the
//! node. A node's own `KHR_node_visibility` (`visible: false` on the node) is
//! read by neither three's loader nor the plugin, nor the port: `Twin` stays
//! visible.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Map, Value};
use three_rs::animation::{AnimationMixer, LoopMode};
use three_rs::core::ObjectRef;
use three_rs::lights::LightKind;
use three_rs::loaders::{Gltf, GltfCamera, GltfLoader};
use three_rs::materials::{MaterialKind, MeshBasicNodeMaterial};

const SCRIPT: &str = "tools/gltf_animation_pointer_reference.mjs";
const FIXTURE: &str = "tests/fixtures/gltf_animation_pointer.json";

/// The files the reference script loads, in its order.
const FILES: [&str; 3] = [
    "tests/gltf/animation_pointer.gltf",
    "tests/gltf/khronos/PotOfCoalsAnimationPointer-animation.gltf",
    "examples/gltf_pointer_dusk.gltf",
];

/// three keeps track values and every interpolant's result in
/// `Float32Array`s; the port works in f64, so the slack is f32's.
const TOLERANCE: f64 = 1e-6;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn xyz(v: three_rs::math::Vector3) -> Value {
    json!([v.x, v.y, v.z])
}

fn rgb(c: three_rs::math::Color) -> Value {
    json!([c.r, c.g, c.b])
}

/// The script's `describe( object )`, from the port.
fn describe(gltf: &Gltf, node: &ObjectRef) -> Value {
    let mut out = Map::new();
    {
        let object = node.borrow();
        let q = object.quaternion;
        out.insert("name".into(), json!(object.name));
        out.insert("type".into(), json!(object.object_type));
        out.insert("position".into(), xyz(object.position));
        out.insert("quaternion".into(), json!([q.x, q.y, q.z, q.w]));
        out.insert("scale".into(), xyz(object.scale));
        out.insert("visible".into(), json!(object.visible));
    }

    let is_camera = node.borrow().is_camera;
    if is_camera {
        match gltf.animated_camera(node) {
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
            None => panic!("camera node {} has no GltfCamera", node.borrow().name),
        }
    } else if let Some(light) = node.borrow().light() {
        out.insert("color".into(), rgb(light.light.color));
        out.insert("intensity".into(), json!(light.light.intensity));
        if matches!(light.kind, LightKind::Point | LightKind::Spot) {
            out.insert("distance".into(), json!(light.distance));
            out.insert("decay".into(), json!(light.decay));
        }
        if light.kind == LightKind::Spot {
            out.insert("angle".into(), json!(light.angle));
            out.insert("penumbra".into(), json!(light.penumbra));
        }
    } else if let Some(primitive) = gltf.primitive(node) {
        let influences = primitive.morph_target_influences.borrow();
        if !influences.is_empty() {
            out.insert("morphTargetInfluences".into(), json!(*influences));
        }
    }

    Value::Object(out)
}

fn transform(texture: Option<&three_rs::textures::Texture>) -> Value {
    texture.map_or(Value::Null, |texture| {
        let texture = texture.borrow();
        json!({
            "offset": [texture.offset.x, texture.offset.y],
            "repeat": [texture.repeat.x, texture.repeat.y],
        })
    })
}

/// The script's `describeMaterial( material )`.
fn describe_material(name: &str, material: &MeshBasicNodeMaterial) -> Value {
    let kind = match material.kind {
        MaterialKind::Basic => "MeshBasicMaterial",
        MaterialKind::Standard => "MeshStandardMaterial",
        MaterialKind::Physical => "MeshPhysicalMaterial",
        other => panic!("{name}: a glTF material is basic, standard or physical, not {other:?}"),
    };
    let mut out = json!({
        "name": name,
        "type": kind,
        "color": rgb(material.color),
        "opacity": material.opacity,
        "alphaTest": material.alpha_test,
        "aoMapIntensity": material.ao_map_intensity,
        "map": transform(material.map.as_ref()),
    });
    let fields = out.as_object_mut().unwrap();
    if material.kind != MaterialKind::Basic {
        fields.extend(
            json!({
                "roughness": material.roughness,
                "metalness": material.metalness,
                "emissive": rgb(material.emissive),
                "emissiveIntensity": material.emissive_intensity,
                "emissiveMap": transform(material.emissive_map.as_ref()),
            })
            .as_object()
            .unwrap()
            .clone(),
        );
    }
    if material.kind == MaterialKind::Physical {
        fields.extend(
            json!({
                "transmission": material.transmission,
                "ior": material.ior,
                "thickness": material.thickness,
                "attenuationColor": rgb(material.attenuation_color),
                "attenuationDistance": material.attenuation_distance,
                "iridescence": material.iridescence,
                "iridescenceIOR": material.iridescence_ior,
                "iridescenceThicknessRange": material.iridescence_thickness_range,
                "clearcoat": material.clearcoat,
                "clearcoatRoughness": material.clearcoat_roughness,
                "sheenColor": rgb(material.sheen_color),
                "sheenRoughness": material.sheen_roughness,
                "specularIntensity": material.specular_intensity,
                "specularColor": rgb(material.specular_color),
            })
            .as_object()
            .unwrap()
            .clone(),
        );
    }
    out
}

/// The script's `materials( scene )`: every mesh with a named glTF material,
/// in traversal order.
fn materials(gltf: &Gltf) -> Value {
    let mut out = Vec::new();
    gltf.scene.traverse(&mut |node| {
        let Some(index) = gltf.primitive(node).and_then(|p| p.material) else {
            return;
        };
        let name = gltf.materials[index].name.clone();
        if name.is_empty() {
            return;
        }
        let object = node.borrow();
        if let Some(material) = object.payload.mesh().and_then(|m| m.material.as_ref()) {
            out.push(json!([object.name, describe_material(&name, material)]));
        }
    });
    Value::Array(out)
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

/// The script's `trackTargets( clip )`.
fn track_targets(names: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for track in names {
        let sections: Vec<&str> = track.split('.').collect();
        if sections.get(1) == Some(&"materials") {
            continue;
        }
        let name = if matches!(sections.get(1), Some(&"nodes" | &"lights" | &"cameras")) {
            sections[2].to_string()
        } else {
            track[..track.rfind('.').unwrap()].to_string()
        };
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// One file as the script describes it.
fn port(file: &str) -> Value {
    let gltf = GltfLoader::load(root().join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));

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
                    "times": track.times,
                    "samples": samples,
                })
            })
            .collect();

        let names: Vec<String> = clip.tracks.iter().map(|t| t.name.clone()).collect();
        let targets = track_targets(&names);

        let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver()));
        let action = mixer.clip_action(clip, None, None);
        mixer.play(action);
        let mixed: Vec<Value> = sample_times(&clip.tracks[0].times)
            .into_iter()
            .filter(|&t| t >= 0.0)
            .map(|t| {
                mixer.set_time(t);
                let objects: Vec<Value> = targets
                    .iter()
                    .map(|name| {
                        let object = gltf
                            .scene
                            .get_object_by_name(name)
                            .unwrap_or_else(|| panic!("{file}: no object {name}"));
                        describe(&gltf, &object)
                    })
                    .collect();
                json!({ "time": t, "objects": objects, "materials": materials(&gltf) })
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

    // The script's `visible`: every named object's, once loaded.
    let mut visible = Vec::new();
    gltf.scene.traverse(&mut |object| {
        let object = object.borrow();
        if !object.name.is_empty() {
            visible.push(json!([object.name, object.visible]));
        }
    });

    json!({ "materials": materials(&gltf), "visible": visible, "animations": animations })
}

/// `visible` as the plugin means it: a number the mixer wrote (the plugin's
/// boolean track holds 1 and 0, module docs) is the boolean it stands for.
fn plugin_meant(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            for (key, field) in fields.iter_mut() {
                match (key.as_str(), &*field) {
                    ("visible", Value::Number(n)) => {
                        *field = Value::Bool(n.as_f64() != Some(0.0));
                    }
                    _ => plugin_meant(field),
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(plugin_meant),
        _ => {}
    }
}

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

/// What the port is held to for one file: three's description, with the
/// `Cubic` clip's pointer track and its target's pose taken from three's
/// plain channel over the same sampler (`Slider`), and every `visible` the
/// plugin left a number read as the boolean it means ([`plugin_meant`]).
fn expected_for(file: &str, three: &Value) -> Value {
    let mut expected = three.clone();
    plugin_meant(&mut expected);
    let Some(clips) = expected["animations"].as_array_mut() else {
        return expected;
    };
    for clip in clips.iter_mut().filter(|clip| clip["name"] == "Cubic") {
        let tracks = clip["tracks"].as_array_mut().unwrap();
        assert_eq!(tracks[0]["name"], ".nodes.Mover.position", "{file}");
        assert_eq!(tracks[1]["name"], "Slider.position", "{file}");
        let mut plain = tracks[1].clone();
        plain["name"] = tracks[0]["name"].clone();
        tracks[0] = plain;
        for sample in clip["mixed"].as_array_mut().unwrap() {
            let objects = sample["objects"].as_array_mut().unwrap();
            assert_eq!(objects[0]["name"], "Mover", "{file}");
            assert_eq!(objects[1]["name"], "Slider", "{file}");
            objects[0]["position"] = objects[1]["position"].clone();
        }
    }
    expected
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
        assert_same(
            &format!("{origin}: {file}"),
            &port(file),
            &expected_for(file, &reference[file]),
        );
    }
}

fn fixture() -> Value {
    let text = std::fs::read_to_string(root().join(FIXTURE)).expect("the committed fixture");
    serde_json::from_str(&text).expect("the fixture is JSON")
}

#[test]
fn pointer_tracks_and_what_they_animate_match_the_fixture() {
    assert_matches(FIXTURE, &fixture());
}

/// The parts an episode author relies on, spelled out: a lamp's intensity, a
/// material shared by two meshes and a camera's field of view, all driven
/// from the file.
#[test]
fn a_lamp_a_shared_material_and_a_lens_animate_from_the_file() {
    let gltf = GltfLoader::load(root().join("tests/gltf/animation_pointer.gltf")).unwrap();
    let clip = gltf
        .animations
        .iter()
        .find(|clip| clip.name == "Pointers")
        .unwrap();
    let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver()));
    let action = mixer.clip_action(clip, None, None);
    mixer.play(action);
    mixer.set_time(1.25);

    let lamp = gltf.scene.get_object_by_name("Lamp").unwrap();
    assert_eq!(lamp.borrow().light().unwrap().light.intensity, 0.0);
    assert_eq!(lamp.borrow().light().unwrap().distance, 12.0);

    for name in ["Body", "Twin"] {
        let node = gltf.scene.get_object_by_name(name).unwrap();
        let object = node.borrow();
        let material = object.payload.mesh().unwrap().material.as_ref().unwrap();
        assert!((material.roughness - 0.9).abs() < 1e-6, "{name}");
        assert!((material.opacity - 0.25).abs() < 1e-6, "{name}");
    }

    let eye = gltf.scene.get_object_by_name("Eye").unwrap();
    let Some(GltfCamera::Perspective(camera)) = gltf.animated_camera(&eye) else {
        panic!("Eye is not a perspective camera");
    };
    assert!((camera.fov - 1.2_f64.to_degrees()).abs() < 1e-4);
    // `animated_camera` is `updateProjectionMatrix()` after the mixer.
    let mut fresh = camera.clone();
    fresh.update_projection_matrix();
    assert_eq!(camera.projection_matrix, fresh.projection_matrix);
    // The load-time camera is left as the file wrote it.
    let Some(GltfCamera::Perspective(loaded)) = gltf.camera(&eye) else {
        panic!("Eye is not a perspective camera");
    };
    assert!((loaded.fov - 0.8_f64.to_degrees()).abs() < 1e-4);
}

/// A file that lists `KHR_animation_pointer` in `extensionsRequired` loads.
#[test]
fn a_file_requiring_animation_pointer_loads() {
    let mut json: Value = serde_json::from_slice(
        &std::fs::read(root().join("tests/gltf/animation_pointer.gltf")).unwrap(),
    )
    .unwrap();
    json["extensionsRequired"] = json!(["KHR_animation_pointer"]);
    let gltf = GltfLoader::parse(&serde_json::to_vec(&json).unwrap(), root().to_path_buf())
        .expect("a file requiring KHR_animation_pointer loads");
    assert_eq!(gltf.animations.len(), 5);
}

/// `KHR_node_visibility` through `KHR_animation_pointer` (TRS46): an
/// `UNSIGNED_BYTE` pointer on `/nodes/<i>/extensions/KHR_node_visibility/visible`
/// is a boolean track on the node's `visible`, played discretely whatever the
/// sampler says, and it hides and shows the node.
#[test]
fn a_visibility_pointer_hides_and_shows_its_node() {
    let gltf = GltfLoader::load(root().join("tests/gltf/animation_pointer.gltf")).unwrap();
    let clip = gltf
        .animations
        .iter()
        .find(|clip| clip.name == "Visibility")
        .unwrap();
    let names: Vec<(&str, &str)> = clip
        .tracks
        .iter()
        .map(|t| (t.name.as_str(), t.value_type().value_type_name()))
        .collect();
    assert_eq!(
        names,
        [
            (".nodes.Body.visible", "bool"),
            (".nodes.Morph.visible", "bool"),
            (".nodes.Window.visible", "bool"),
        ]
    );
    let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver()));
    let action = mixer.clip_action(clip, None, None);
    mixer.play(action);
    let visible = |name: &str| {
        gltf.scene
            .get_object_by_name(name)
            .unwrap()
            .borrow()
            .visible
    };
    // Keys at 0, 0.5, 1.25 and 2: Body 1 0 1 0 (STEP), Morph 0 1 1 0
    // (LINEAR, played discretely), Window 255 0 3 0 normalized.
    for (t, body, morph, window) in [
        (0.0, true, false, true),
        (0.49, true, false, true),
        (0.5, false, true, false),
        (1.0, false, true, false),
        (1.3, true, true, true),
        (1.99, true, true, true),
        // The last keys (all 0) sit at the clip's end, 2 s, where three's
        // `LoopRepeat` wraps to 0: a clip held at its end shows them.
    ] {
        mixer.set_time(t);
        assert_eq!(
            (visible("Body"), visible("Morph"), visible("Window")),
            (body, morph, window),
            "at {t} s"
        );
    }
    // `action.setLoop( THREE.LoopOnce ); action.clampWhenFinished = true;`
    mixer.set_loop(action, LoopMode::Once, 1.0);
    mixer.action_mut(action).clamp_when_finished = true;
    mixer.set_time(2.0);
    assert_eq!(
        (visible("Body"), visible("Morph"), visible("Window")),
        (false, false, false),
        "held at its end"
    );
}

/// A plain `BooleanKeyframeTrack` on `<node>.visible` binds, as three's
/// `PropertyBinding` binds any property: no pointer needed.
#[test]
fn a_boolean_track_binds_to_visible() {
    use three_rs::animation::{AnimationBlendMode, AnimationClip, KeyframeTrack};
    let gltf = GltfLoader::load(root().join("tests/gltf/animation_pointer.gltf")).unwrap();
    // The clip runs 0 to 2 s, so 1.5 s is inside it, not wrapped.
    let track = KeyframeTrack::boolean("Slider.visible", vec![0.0, 1.0, 2.0], &[false, true, true])
        .unwrap();
    let clip = AnimationClip::new("blink", -1.0, vec![track], AnimationBlendMode::Normal);
    let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver()));
    let action = mixer.clip_action(&clip, None, None);
    mixer.play(action);
    let slider = gltf.scene.get_object_by_name("Slider").unwrap();
    mixer.set_time(0.5);
    assert!(!slider.borrow().visible);
    mixer.set_time(1.5);
    assert!(slider.borrow().visible);
}

/// A node's own `KHR_node_visibility` (`Twin`'s `visible: false`) is read by
/// neither three r187's `GLTFLoader` nor the plugin, and the port leaves it
/// too: the node loads visible, as `visible` in the fixture says.
#[test]
fn a_nodes_own_visibility_is_left_as_three_leaves_it() {
    let gltf = GltfLoader::load(root().join("tests/gltf/animation_pointer.gltf")).unwrap();
    let twin = gltf.scene.get_object_by_name("Twin").unwrap();
    assert!(twin.borrow().visible);
    let three = &fixture()["tests/gltf/animation_pointer.gltf"]["visible"];
    assert!(three
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| entry == &json!(["Twin", true])));
}

/// Under `CI` a missing checkout or node is a failure; locally it is a skip.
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

    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("gltf_animation_pointer.json");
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
fn pointer_tracks_match_three_live() {
    let Some(live) = live_reference() else {
        return;
    };
    assert_same("fixture vs live three", &fixture(), &live);
    assert_matches("live three", &live);
}
