//! Grades [`three_rs::loaders::FbxLoader`] against three.js'
//! `examples/jsm/loaders/FBXLoader.js` itself.
//!
//! `tools/fbx_reference.mjs` runs three's loader under node over every FBX
//! file the three.js checkout ships (`examples/models/fbx/`, binary and
//! ASCII, skinned and morphing, with embedded and external textures) and over
//! a small synthetic ASCII file that reaches what those do not (an n-gon,
//! indexed UVs, per-polygon materials, a spot light aimed by a look-at
//! property, a camera with an aspect, a rotation curve stepping past 180
//! degrees), and writes what each load builds to
//! `tests/fixtures/fbx_loader.json`: the group's tree depth first with every
//! node's type, name, transform and world matrix; each mesh's geometry and
//! materials; each skinned mesh's skeleton and bind matrix; each light's and
//! camera's parameters; and every clip's tracks. This file loads the same
//! inputs through the port and asserts every number matches.
//!
//! The synthetic file's text is in the fixture, so that half runs everywhere;
//! the checkout's files are three's assets, not the repository's, so that
//! half runs where a checkout is named (`THREE_JS_DIR`). Where there is also
//! node, the script is run again into a scratch file and the port is held to
//! that too.
//!
//! One refusal is allowed, by name: `nurbs.fbx`, whose NURBS curve the port
//! does not have.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
use three_rs::core::{ArrayKind, BufferAttribute, BufferGeometry, ObjectRef};
use three_rs::loaders::{Fbx, FbxLoader};
use three_rs::materials::MaterialKind;
use three_rs::math::{ColorSpace, Matrix4};
use three_rs::objects::Payload;
use three_rs::textures::{Texture, Wrapping};
use three_rs::MeshBasicNodeMaterial;

const SCRIPT: &str = "tools/fbx_reference.mjs";
const FIXTURE: &str = "tests/fixtures/fbx_loader.json";
const HEAD: usize = 6;
const STRIDE: usize = 1499;

/// The files the port refuses, and the word its error must carry.
const REFUSED: &[(&str, &str)] = &[("nurbs.fbx", "NurbsCurve")];

fn parse(text: &str, origin: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{origin} is not JSON: {e}"))
}

fn skip(reason: &str) -> Option<Value> {
    if std::env::var_os("CI").is_some() {
        panic!("the three.js re-run cannot run: {reason}");
    }
    eprintln!("not re-running three.js: {reason}");
    None
}

fn fbx_dir() -> PathBuf {
    three_rs::testing::three_js_dir().join("examples/models/fbx")
}

fn live_reference() -> Option<Value> {
    let three = three_rs::testing::three_js_dir();
    if !three.join("examples/jsm/loaders/FBXLoader.js").exists() {
        return skip(&format!(
            "no checkout at {} (set THREE_JS_DIR)",
            three.display()
        ));
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("fbx_loader.json");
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

fn committed() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    parse(&text, FIXTURE)
}

// ---------------------------------------------------------------------------
// Comparing numbers

/// A JSON number, `null` being the `NaN` `JSON.stringify` writes as `null`.
/// A string is a value three stored as one where a number belongs (an ASCII
/// `Vector` property the text parser left as text, indexed character by
/// character into `texture.repeat`), read as JS `Number()` reads it.
fn number(value: &Value) -> f64 {
    match value {
        Value::Null => f64::NAN,
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                0.0
            } else {
                t.parse::<f64>()
                    .ok()
                    .filter(|_| !t.ends_with('.') && !t.starts_with('.'))
                    .unwrap_or(f64::NAN)
            }
        }
        _ => value
            .as_f64()
            .unwrap_or_else(|| panic!("{value} is not a number")),
    }
}

/// Equal to the last bits two float pipelines can differ by: the transforms
/// are composed in f64 on both sides from the same steps, but `sin`, `cos`
/// and `atan2` are the platform's.
fn close(want: f64, got: f64) -> bool {
    if want.is_nan() || got.is_nan() {
        return want.is_nan() && got.is_nan();
    }
    (want - got).abs() <= 1e-6 * want.abs().max(1.0)
}

/// Equal as `f32`s, allowing one `f32` step: a value computed in f64 and
/// stored in a `Float32Array` can round either way when the f64s differ in
/// their last bits.
fn close_f32(want: f64, got: f64) -> bool {
    if want.is_nan() || got.is_nan() {
        return want.is_nan() && got.is_nan();
    }
    let (w, g) = (want as f32, got as f32);
    w == g
        || (w - g).abs() <= f32::EPSILON * 4.0 * w.abs().max(g.abs()).max(1e-6)
        || close(want, got)
}

fn assert_close(what: &str, want: &Value, got: f64) {
    let w = number(want);
    assert!(close(w, got), "{what} is {got}, three says {w}");
}

fn assert_array(what: &str, want: &Value, got: &[f64]) {
    let want = want
        .as_array()
        .unwrap_or_else(|| panic!("{what}: {want} is not an array"));
    assert_eq!(want.len(), got.len(), "{what}: length");
    for (i, (w, g)) in want.iter().zip(got).enumerate() {
        assert_close(&format!("{what}[{i}]"), w, *g);
    }
}

fn samples(values: &[f64]) -> Vec<(usize, f64)> {
    values
        .iter()
        .enumerate()
        .filter(|(i, _)| *i < HEAD || (i - HEAD).is_multiple_of(STRIDE))
        .map(|(i, &v)| (i, v))
        .collect()
}

/// `{ count, sum, samples }` against `values`.
fn assert_numbers(what: &str, want: &Value, values: &[f64]) {
    assert_eq!(
        values.len(),
        want["count"].as_u64().unwrap() as usize,
        "{what}: count"
    );
    let sum: f64 = values.iter().sum();
    let want_sum = number(&want["sum"]);
    let slack = 1e-3 * want_sum.abs().max(1.0) + 1e-5 * values.len() as f64;
    assert!(
        (want_sum.is_nan() && sum.is_nan()) || (sum - want_sum).abs() <= slack,
        "{what}: sum is {sum}, three says {want_sum}"
    );
    let expected = want["samples"].as_array().expect("samples");
    let actual = samples(values);
    assert_eq!(expected.len(), actual.len(), "{what}: sample count");
    for (pair, (gi, g)) in expected.iter().zip(&actual) {
        let wi = pair[0].as_u64().unwrap() as usize;
        let w = number(&pair[1]);
        assert_eq!(wi, *gi, "{what}: sample index");
        assert!(close_f32(w, *g), "{what}[{gi}] is {g}, three says {w}");
    }
}

// ---------------------------------------------------------------------------
// Geometry, materials, textures

fn array_name(kind: ArrayKind) -> &'static str {
    match kind {
        ArrayKind::F32 => "Float32Array",
        ArrayKind::I8 => "Int8Array",
        ArrayKind::U8 => "Uint8Array",
        ArrayKind::U8Clamped => "Uint8ClampedArray",
        ArrayKind::I16 => "Int16Array",
        ArrayKind::U16 => "Uint16Array",
        ArrayKind::I32 => "Int32Array",
        ArrayKind::U32 => "Uint32Array",
        ArrayKind::F16 => "Float16 (Uint16Array)",
    }
}

fn assert_attribute(what: &str, want: &Value, attribute: &BufferAttribute) {
    let data = attribute.data();
    assert_eq!(
        array_name(data.kind()),
        want["array"].as_str().unwrap(),
        "{what}: array type"
    );
    assert_eq!(
        attribute.item_size,
        want["itemSize"].as_u64().unwrap() as usize,
        "{what}: itemSize"
    );
    assert_eq!(
        attribute.name,
        want["name"].as_str().unwrap_or(""),
        "{what}: name"
    );
    let values: Vec<f64> = (0..data.len()).map(|i| data.get(i)).collect();
    assert_numbers(what, want, &values);
}

fn assert_geometry(what: &str, want: &Value, geometry: &BufferGeometry) {
    let attributes: Vec<(&str, &BufferAttribute)> = geometry.attributes().collect();
    let want_attributes = want["attributes"].as_array().unwrap();
    let names: Vec<&str> = attributes.iter().map(|(n, _)| *n).collect();
    let want_names: Vec<&str> = want_attributes
        .iter()
        .map(|a| a["key"].as_str().unwrap())
        .collect();
    assert_eq!(names, want_names, "{what}: attribute names and order");
    for ((key, attribute), want) in attributes.iter().zip(want_attributes) {
        assert_attribute(&format!("{what}.{key}"), want, attribute);
    }
    assert!(
        geometry.index.is_none() && want["index"].is_null(),
        "{what}: an index"
    );

    let groups: Vec<[u64; 3]> = geometry
        .groups
        .iter()
        .map(|g| [g.start as u64, g.count as u64, g.material_index as u64])
        .collect();
    let want_groups: Vec<[u64; 3]> = want["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| {
            [
                g[0].as_u64().unwrap(),
                g[1].as_u64().unwrap(),
                g[2].as_u64().unwrap_or(u64::MAX),
            ]
        })
        .collect();
    assert_eq!(groups, want_groups, "{what}: groups");

    let morph: Vec<(&str, &[BufferAttribute])> = geometry.morph_attributes().collect();
    let want_morph = want["morphAttributes"].as_array().unwrap();
    assert_eq!(
        morph.len(),
        want_morph.len(),
        "{what}: morph attribute keys"
    );
    for ((key, targets), want) in morph.iter().zip(want_morph) {
        assert_eq!(*key, want["key"].as_str().unwrap(), "{what}: morph key");
        let want_targets = want["targets"].as_array().unwrap();
        assert_eq!(
            targets.len(),
            want_targets.len(),
            "{what}: morph targets of {key}"
        );
        for (i, (target, want)) in targets.iter().zip(want_targets).enumerate() {
            assert_attribute(&format!("{what}.morph.{key}[{i}]"), want, target);
        }
    }
    assert_eq!(
        geometry.morph_targets_relative,
        want["morphTargetsRelative"].as_bool().unwrap(),
        "{what}: morphTargetsRelative"
    );
}

fn color_space_name(space: ColorSpace) -> &'static str {
    match space {
        ColorSpace::NoColorSpace => "",
        ColorSpace::Srgb => "srgb",
        _ => "srgb-linear",
    }
}

fn assert_texture(what: &str, want: &Value, texture: &Texture, fbx: &Fbx) {
    let entry = fbx
        .textures
        .iter()
        .find(|t| t.texture.id() == texture.id())
        .unwrap_or_else(|| panic!("{what}: not one of the loader's textures"));
    let file = entry.file.clone().unwrap_or_else(|| "embedded".to_string());
    match want["file"].as_str() {
        Some(w) => assert_eq!(file, w, "{what}: file"),
        None => panic!("{what}: three has no image for it"),
    }
    let (s, t) = texture.wrapping();
    let wrap = [s == Wrapping::Repeat, t == Wrapping::Repeat];
    let want_wrap = [
        want["repeatWrap"][0].as_bool().unwrap(),
        want["repeatWrap"][1].as_bool().unwrap(),
    ];
    assert_eq!(wrap, want_wrap, "{what}: repeat wrapping");
    assert_eq!(entry.repeat_wrap, want_wrap, "{what}: recorded wrapping");
    assert_array(&format!("{what}.repeat"), &want["repeat"], &entry.repeat);
    assert_array(&format!("{what}.offset"), &want["offset"], &entry.offset);
    assert_eq!(
        color_space_name(texture.color_space()),
        want["colorSpace"].as_str().unwrap(),
        "{what}: colorSpace"
    );
}

fn assert_material(what: &str, want: &Value, material: &MeshBasicNodeMaterial, fbx: &Fbx) {
    let kind = match material.kind {
        MaterialKind::Phong => "MeshPhongMaterial",
        MaterialKind::Lambert => "MeshLambertMaterial",
        _ => "another kind",
    };
    assert_eq!(kind, want["type"].as_str().unwrap(), "{what}: type");
    let rgb = |c: &three_rs::Color| [c.r, c.g, c.b];
    assert_array(
        &format!("{what}.color"),
        &want["color"],
        &rgb(&material.color),
    );
    assert_array(
        &format!("{what}.emissive"),
        &want["emissive"],
        &rgb(&material.emissive),
    );
    assert_close(
        &format!("{what}.emissiveIntensity"),
        &want["emissiveIntensity"],
        material.emissive_intensity,
    );
    assert_close(
        &format!("{what}.opacity"),
        &want["opacity"],
        material.opacity,
    );
    assert_eq!(
        material.transparent,
        want["transparent"].as_bool().unwrap(),
        "{what}: transparent"
    );
    assert_eq!(
        material.vertex_colors,
        want["vertexColors"].as_bool().unwrap(),
        "{what}: vertexColors"
    );
    assert_close(
        &format!("{what}.bumpScale"),
        &want["bumpScale"],
        material.bump_scale,
    );
    assert_close(
        &format!("{what}.displacementScale"),
        &want["displacementScale"],
        material.displacement_scale,
    );
    assert_close(
        &format!("{what}.reflectivity"),
        &want["reflectivity"],
        material.reflectivity,
    );
    if kind == "MeshPhongMaterial" {
        assert_array(
            &format!("{what}.specular"),
            &want["specular"],
            &rgb(&material.specular),
        );
        assert_close(
            &format!("{what}.shininess"),
            &want["shininess"],
            material.shininess,
        );
    }
    let slots: [(&str, &Option<Texture>); 8] = [
        ("map", &material.map),
        ("bumpMap", &material.bump_map),
        ("aoMap", &material.ao_map),
        ("displacementMap", &material.displacement_map),
        ("emissiveMap", &material.emissive_map),
        ("normalMap", &material.normal_map),
        ("specularMap", &material.specular_map),
        ("alphaMap", &material.alpha_map),
    ];
    let want_maps = want["maps"].as_object().unwrap();
    for (slot, texture) in slots {
        match (texture, want_maps.get(slot)) {
            (None, None) => {}
            (Some(texture), Some(w)) => assert_texture(&format!("{what}.{slot}"), w, texture, fbx),
            (got, w) => panic!(
                "{what}.{slot}: the port has {}, three has {}",
                got.is_some(),
                w.is_some()
            ),
        }
    }
    // `envMap`: three's is an equirectangular texture, the port's a cube one;
    // the loader carries none (see the module doc).
}

// ---------------------------------------------------------------------------
// The tree

fn matrix(m: &Matrix4) -> Vec<f64> {
    m.elements.to_vec()
}

fn assert_object(what: &str, want: &Value, node: &ObjectRef, fbx: &Fbx) {
    let what = format!("{what}/{}", want["name"].as_str().unwrap_or(""));
    {
        let o = node.borrow();
        assert_eq!(
            o.object_type,
            want["type"].as_str().unwrap(),
            "{what}: type"
        );
        assert_eq!(o.name, want["name"].as_str().unwrap(), "{what}: name");
        let original = o.user_data.get("originalName").and_then(|v| v.as_str());
        assert_eq!(
            original,
            want["originalName"].as_str(),
            "{what}: userData.originalName"
        );
        assert_array(
            &format!("{what}.position"),
            &want["position"],
            &[o.position.x, o.position.y, o.position.z],
        );
        let q = o.quaternion;
        assert_array(
            &format!("{what}.quaternion"),
            &want["quaternion"],
            &[q.x, q.y, q.z, q.w],
        );
        assert_array(
            &format!("{what}.scale"),
            &want["scale"],
            &[o.scale.x, o.scale.y, o.scale.z],
        );
        assert_array(
            &format!("{what}.matrixWorld"),
            &want["matrixWorld"],
            &matrix(&o.matrix_world),
        );

        let mesh = match &o.payload {
            Payload::Mesh(mesh) => Some(mesh),
            Payload::SkinnedMesh(skin) => Some(&skin.mesh),
            _ => None,
        };
        if let Some(mesh) = mesh {
            assert_geometry(
                &format!("{what}.geometry"),
                &want["geometry"],
                &mesh.geometry,
            );
            let array = !mesh.materials.is_empty();
            assert_eq!(
                array,
                want["materialArray"].as_bool().unwrap(),
                "{what}: material array"
            );
            let materials: Vec<&MeshBasicNodeMaterial> = if array {
                mesh.materials.iter().collect()
            } else {
                mesh.material.iter().collect()
            };
            let want_materials = want["materials"].as_array().unwrap();
            assert_eq!(
                materials.len(),
                want_materials.len(),
                "{what}: material count"
            );
            for (i, (m, w)) in materials.iter().zip(want_materials).enumerate() {
                assert_material(&format!("{what}.material[{i}]"), w, m, fbx);
            }
            let influences = mesh.morph_target_influences.len();
            let want_influences = want["morphTargetInfluences"].as_u64().unwrap_or(0) as usize;
            assert_eq!(influences, want_influences, "{what}: morphTargetInfluences");
        } else {
            assert!(
                want.get("geometry").is_none(),
                "{what}: three has a mesh here"
            );
        }

        if let Payload::SkinnedMesh(skin) = &o.payload {
            let skeleton = skin
                .skeleton
                .as_ref()
                .unwrap_or_else(|| panic!("{what}: no skeleton"));
            let skeleton = skeleton.borrow();
            let names: Vec<String> = skeleton
                .bones
                .iter()
                .map(|b| b.borrow().name.clone())
                .collect();
            let want_names: Vec<&str> = want["skeleton"]["bones"]
                .as_array()
                .unwrap()
                .iter()
                .map(|b| b.as_str().unwrap())
                .collect();
            assert_eq!(names, want_names, "{what}: skeleton bones");
            let inverses = want["skeleton"]["boneInverses"].as_array().unwrap();
            assert_eq!(
                skeleton.bone_inverses.len(),
                inverses.len(),
                "{what}: boneInverses"
            );
            for (i, (m, w)) in skeleton.bone_inverses.iter().zip(inverses).enumerate() {
                assert_array(&format!("{what}.boneInverses[{i}]"), w, &matrix(m));
            }
            assert_array(
                &format!("{what}.bindMatrix"),
                &want["bindMatrix"],
                &matrix(&skin.bind_matrix),
            );
        } else {
            assert!(
                want.get("skeleton").is_none(),
                "{what}: three has a skinned mesh here"
            );
        }

        if let Some(light) = o.payload.light() {
            let w = &want["light"];
            let c = light.light.color;
            assert_array(
                &format!("{what}.light.color"),
                &w["color"],
                &[c.r, c.g, c.b],
            );
            assert_close(
                &format!("{what}.light.intensity"),
                &w["intensity"],
                light.light.intensity,
            );
            assert_eq!(
                o.cast_shadow,
                w["castShadow"].as_bool().unwrap(),
                "{what}: castShadow"
            );
            if let Some(d) = w.get("distance") {
                assert_close(&format!("{what}.light.distance"), d, light.distance);
            }
            if let Some(d) = w.get("decay") {
                assert_close(&format!("{what}.light.decay"), d, light.decay);
            }
            if let Some(a) = w.get("angle") {
                assert_close(&format!("{what}.light.angle"), a, light.angle);
            }
            if let Some(p) = w.get("penumbra") {
                assert_close(&format!("{what}.light.penumbra"), p, light.penumbra);
            }
            if let Some(t) = w.get("target") {
                let target = light
                    .target
                    .as_ref()
                    .unwrap_or_else(|| panic!("{what}: no target"));
                let p = target.borrow().position;
                assert_array(&format!("{what}.light.target"), t, &[p.x, p.y, p.z]);
            }
        } else {
            assert!(
                want.get("light").is_none(),
                "{what}: three has a light here"
            );
        }
    }

    if let Some(w) = want.get("camera") {
        let camera = fbx
            .cameras
            .iter()
            .find(|c| ObjectRef::ptr_eq(&c.node, node))
            .unwrap_or_else(|| panic!("{what}: not one of the loader's cameras"));
        assert_close(&format!("{what}.fov"), &w["fov"], camera.fov);
        assert_close(&format!("{what}.aspect"), &w["aspect"], camera.aspect);
        assert_close(&format!("{what}.near"), &w["near"], camera.near);
        assert_close(&format!("{what}.far"), &w["far"], camera.far);
        assert_close(
            &format!("{what}.focalLength"),
            &w["focalLength"],
            camera.get_focal_length(),
        );
    }

    let children = node.children();
    let want_children = want["children"].as_array().unwrap();
    let got_names: Vec<String> = children
        .iter()
        .map(|c| format!("{}:{}", c.borrow().object_type, c.borrow().name))
        .collect();
    let want_names: Vec<String> = want_children
        .iter()
        .map(|c| {
            format!(
                "{}:{}",
                c["type"].as_str().unwrap(),
                c["name"].as_str().unwrap()
            )
        })
        .collect();
    assert_eq!(got_names, want_names, "{what}: children");
    for (child, w) in children.iter().zip(want_children) {
        assert_object(&what, w, child, fbx);
    }
}

fn assert_load(origin: &str, name: &str, want: &Value, fbx: &Fbx) {
    let what = format!("{origin}: {name}");
    fbx.group.update_matrix_world(true);
    assert_object(&what, &want["tree"], &fbx.group, fbx);
    match want["unitScaleFactor"].as_f64() {
        Some(w) => assert!(
            fbx.unit_scale_factor.is_some_and(|g| close(w, g)),
            "{what}: unitScaleFactor is {:?}, three says {w}",
            fbx.unit_scale_factor
        ),
        None => assert_eq!(fbx.unit_scale_factor, None, "{what}: unitScaleFactor"),
    }

    let clips = want["animations"].as_array().unwrap();
    assert_eq!(fbx.animations.len(), clips.len(), "{what}: clip count");
    for (clip, w) in fbx.animations.iter().zip(clips) {
        let cwhat = format!("{what} clip {}", w["name"].as_str().unwrap());
        assert_eq!(clip.name, w["name"].as_str().unwrap(), "{cwhat}: name");
        assert!(
            close_f32(number(&w["duration"]), clip.duration),
            "{cwhat}: duration is {}, three says {}",
            clip.duration,
            w["duration"]
        );
        let tracks = w["tracks"].as_array().unwrap();
        let names: Vec<&str> = clip.tracks.iter().map(|t| t.name.as_str()).collect();
        let want_names: Vec<&str> = tracks.iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(names, want_names, "{cwhat}: track names and order");
        for (track, tw) in clip.tracks.iter().zip(tracks) {
            let twhat = format!("{cwhat} {}", track.name);
            assert_eq!(
                track.value_type().value_type_name(),
                tw["valueTypeName"].as_str().unwrap(),
                "{twhat}: value type"
            );
            assert_numbers(&format!("{twhat} times"), &tw["times"], &track.times);
            assert_numbers(&format!("{twhat} values"), &tw["values"], &track.values);
        }
    }
}

fn assert_synthetic(origin: &str, reference: &Value) {
    let synthetic = &reference["synthetic"];
    let text = synthetic["text"].as_str().unwrap();
    assert!(
        synthetic.get("error").is_none(),
        "{origin}: three refused the synthetic file: {}",
        synthetic["error"]
    );
    let fbx = FbxLoader::new()
        .parse(text.as_bytes(), PathBuf::new())
        .unwrap_or_else(|e| panic!("{origin}: the port refused the synthetic file: {e}"));
    assert_load(origin, "synthetic", synthetic, &fbx);
}

fn assert_files(origin: &str, reference: &Value) -> usize {
    let files = reference["files"].as_object().unwrap();
    let dir = fbx_dir();
    let mut graded = 0;
    for (name, want) in files {
        let path = dir.join(name);
        let result = FbxLoader::new().load(&path);
        if let Some(error) = want.get("error") {
            assert!(
                result.is_err(),
                "{origin}: {name}: three refused it ({error}), the port loaded it"
            );
            continue;
        }
        if let Some((_, word)) = REFUSED.iter().find(|(file, _)| file == name) {
            let error = result
                .err()
                .unwrap_or_else(|| panic!("{origin}: {name} was expected to be refused"));
            assert!(
                error.to_string().contains(word),
                "{origin}: {name} refused with {error}, not for {word}"
            );
            continue;
        }
        let fbx = result.unwrap_or_else(|e| panic!("{origin}: {name}: the port refused it: {e}"));
        assert_load(origin, name, want, &fbx);
        graded += 1;
    }
    graded
}

#[test]
fn fbx_synthetic_file_matches_the_committed_fixture() {
    assert_synthetic(FIXTURE, &committed());
}

#[test]
fn fbx_checkout_files_match_the_committed_fixture() {
    if !fbx_dir().is_dir() {
        if std::env::var_os("CI").is_some() {
            panic!("no three.js checkout at {}", fbx_dir().display());
        }
        eprintln!("no three.js checkout: the checkout's FBX files are not graded");
        return;
    }
    let graded = assert_files(FIXTURE, &committed());
    assert!(graded >= 5, "only {graded} checkout files graded");
}

#[test]
fn fbx_matches_three_run_live() {
    if let Some(reference) = live_reference() {
        assert_synthetic("three.js under node", &reference);
        assert_files("three.js under node", &reference);
    }
}
