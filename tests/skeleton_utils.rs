//! Grades [`three_rs::addons::skeleton_utils`] against three.js'
//! `examples/jsm/utils/SkeletonUtils.js` itself.
//!
//! `tools/skeleton_utils_reference.mjs` runs three's module under node over
//! the two models `webgpu_animation_retargeting_readyplayer` reads
//! (`mixamo.fbx`, the source, through three's `FBXLoader`, and
//! `readyplayer.me.glb`, the target, through its `GLTFLoader`) and prints what
//! each case builds. This file loads the same models through the port, makes
//! the same calls in the same order and compares the two value by value:
//!
//! - `page`: the page's calls, `retargetClip` from the skeleton a
//!   `SkeletonHelper` collects, then both mixers at the graded frame and half
//!   a second on;
//! - `options`: every other `retargetClip` option, from a skinned mesh;
//! - `retarget`: `retarget()` onto a skinned mesh with a local offset and a hip
//!   position, then skeleton to skeleton;
//! - `pose`: `Skeleton::pose()` with the root bone's parent (an armature node,
//!   not a bone) moved and turned in the world.
//! - `gltfPage`: `webgpu_animation_retargeting`'s calls, glTF to glTF
//!   (`Michelle.glb` to the Soldier, both turned a quarter round, the Soldier
//!   scaled to 0.01), with a `names` map and the page's sixteen
//!   `localOffsets`, then both mixers at the graded frame and half a second
//!   on.
//! - `clone`: `clone()` of the Soldier, the copy moved, turned and played half
//!   a second into a clip on its own; the copy's tree and every skeleton of
//!   both, `boneMatrices` included.
//!
//! The reference is computed live, not checked in, so the comparison is
//! always against three.js itself; the models are three's assets, read from
//! the checkout. A missing `node` or checkout fails the test rather than
//! skipping it, as the core helpers gate does.
//!
//! Tolerances: the clip's times and values are `Float32Array`s on both sides
//! (the port rounds each value to `f32` as three's array does) and get a
//! relative 1e-6; the bones' transforms are `f64` on both sides and get 1e-9.
//! `boneMatrices` is a `Float32Array` on both sides and gets the clip's 1e-6.

use std::cell::RefCell;
use std::process::Command;
use std::rc::Rc;

use serde_json::{json, Value};
use three_rs::addons::skeleton_utils::{
    clone, retarget, retarget_clip, RetargetOptions, SkeletonSource,
};
use three_rs::animation::{AnimationClip, AnimationMixer, SceneResolver};
use three_rs::core::ObjectRef;
use three_rs::helpers::SkeletonHelper;
use three_rs::loaders::{Fbx, FbxLoader, Gltf, GltfLoader};
use three_rs::math::math_utils::deg_to_rad;
use three_rs::math::{Euler, Matrix4, Vector3};
use three_rs::objects::{Scene, Skeleton};
use three_rs::testing::three_js_dir;

fn reference() -> Value {
    let three_dir = three_js_dir();
    let module = three_dir.join("build/three.module.js");
    assert!(
        module.is_file(),
        "the SkeletonUtils gate needs the pinned three.js checkout: {} is missing \
         (set THREE_JS_DIR)",
        module.display()
    );

    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tools/skeleton_utils_reference.mjs"
    );
    let output = Command::new("node")
        .arg(script)
        .arg(&three_dir)
        .output()
        .unwrap_or_else(|error| panic!("the SkeletonUtils gate needs node on PATH: {error}"));
    assert!(
        output.status.success(),
        "{script} failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );

    serde_json::from_slice(&output.stdout).expect("the reference script prints JSON")
}

// --- The port's side ------------------------------------------------------------

fn floats(values: impl IntoIterator<Item = f64>) -> Value {
    Value::Array(values.into_iter().map(|v| json!(v)).collect())
}

fn bones(skeleton: &Rc<RefCell<Skeleton>>) -> Value {
    Value::Array(
        skeleton
            .borrow()
            .bones
            .iter()
            .map(|bone| {
                let bone = bone.borrow();
                json!({
                    "name": bone.name,
                    "position": floats(bone.position.to_array()),
                    "quaternion": floats(bone.quaternion.to_array()),
                    "scale": floats(bone.scale.to_array()),
                    "matrixWorld": floats(bone.matrix_world.elements),
                })
            })
            .collect(),
    )
}

fn clip(clip: &AnimationClip) -> Value {
    json!({
        "name": clip.name,
        "duration": clip.duration,
        "tracks": clip.tracks.iter().map(|track| json!({
            "name": track.name,
            "type": track.value_type().value_type_name(),
            "times": floats(track.times.iter().copied()),
            "values": floats(track.values.iter().copied()),
        })).collect::<Vec<_>>(),
    })
}

fn skeleton_of(object: &ObjectRef) -> Rc<RefCell<Skeleton>> {
    object
        .borrow()
        .payload
        .skinned_mesh()
        .and_then(|skin| skin.skeleton.clone())
        .expect("a skinned mesh with a skeleton")
}

fn first_skinned_mesh(root: &ObjectRef) -> ObjectRef {
    let mut found = None;
    root.traverse(&mut |node| {
        if found.is_none() && node.borrow().payload.is_skinned_mesh() {
            found = Some(node.clone());
        }
    });
    found.expect("the FBX holds a skinned mesh")
}

fn mixamo_name() -> three_rs::addons::skeleton_utils::BoneNameFn {
    Rc::new(|bone: &ObjectRef| Some(format!("mixamorig{}", bone.borrow().name)))
}

/// The script's `setup()`.
struct Setup {
    scene: Scene,
    source: Fbx,
    target: Gltf,
    target_skin: ObjectRef,
}

fn setup() -> Setup {
    let models = three_js_dir().join("examples/models");
    let source = FbxLoader::new()
        .load(models.join("fbx/mixamo.fbx"))
        .expect("mixamo.fbx loads");
    let target =
        GltfLoader::load(models.join("gltf/readyplayer.me.glb")).expect("readyplayer.me.glb loads");

    let scene = Scene::new();
    scene.add(&source.group);
    scene.add(&target.scene);

    source.group.borrow_mut().position.x -= 0.9;
    target.scene.borrow_mut().position.x += 0.9;
    source.group.borrow_mut().scale.set(0.01, 0.01, 0.01);

    let target_skin = target.scene.children()[0].children()[1].clone();

    Setup {
        scene,
        source,
        target,
        target_skin,
    }
}

fn page() -> Value {
    let Setup {
        scene,
        source,
        target: _target,
        target_skin,
    } = setup();

    // getSource( sourceModel )
    let source_clip = &source.animations[0];
    let helper = SkeletonHelper::new(&source.group);
    let skeleton = Rc::new(RefCell::new(Skeleton::new(helper.bones.clone(), None)));
    let mut source_mixer = AnimationMixer::new(Box::new(source.scene_resolver()));
    let action = source_mixer.clip_action(&source.animations[0], None, None);
    source_mixer.play(action);

    // retargetModel( source, targetModel )
    let mut options = RetargetOptions {
        hip: "mixamorigHips".to_string(),
        scale: 0.01,
        get_bone_name: Some(mixamo_name()),
        ..RetargetOptions::default()
    };
    let retargeted = retarget_clip(
        &target_skin,
        &SkeletonSource::Skeleton(skeleton.clone()),
        source_clip,
        &mut options,
    )
    .expect("the page's retarget");
    let target_skeleton = skeleton_of(&target_skin);
    let after_retarget = json!({ "target": bones(&target_skeleton), "source": bones(&skeleton) });

    let mut mixer = AnimationMixer::new(Box::new(SceneResolver::new(target_skin.clone())));
    let action = mixer.clip_action(&retargeted, None, None);
    mixer.play(action);

    source_mixer.update(0.0);
    mixer.update(0.0);
    scene.update_matrix_world();
    let graded = json!({ "target": bones(&target_skeleton), "source": bones(&skeleton) });

    source_mixer.update(0.5);
    mixer.update(0.5);
    scene.update_matrix_world();
    let later = json!({ "target": bones(&target_skeleton), "source": bones(&skeleton) });

    let skin = target_skin.borrow();
    json!({
        "targetSkin": { "name": skin.name, "type": skin.object_type },
        "sourceClip": {
            "name": source_clip.name,
            "duration": source_clip.duration,
            "tracks": source_clip.tracks.len(),
        },
        "helperBones": helper.bones.iter().map(|bone| bone.borrow().name.clone()).collect::<Vec<_>>(),
        "clip": clip(&retargeted),
        "afterRetarget": after_retarget,
        "graded": graded,
        "later": later,
    })
}

fn options() -> Value {
    let Setup {
        source,
        target_skin,
        ..
    } = setup();

    let source_skin = first_skinned_mesh(&source.group);
    let target_skeleton = skeleton_of(&target_skin);
    let names = target_skeleton
        .borrow()
        .bones
        .iter()
        .map(|bone| bone.borrow().name.clone())
        .filter(|name| name != "LeftHand" && name != "Neck")
        .map(|name| (name.clone(), format!("mixamorig{name}")))
        .collect();

    let mut options = RetargetOptions {
        hip: "mixamorigHips".to_string(),
        scale: 0.01,
        names,
        hip_influence: Vector3::new(0.0, 1.0, 0.0),
        use_first_frame_position: true,
        fps: Some(12.0),
        trim: Some([0.25, 1.0]),
        ..RetargetOptions::default()
    };
    let retargeted = retarget_clip(
        &target_skin,
        &SkeletonSource::Object(source_skin.clone()),
        &source.animations[0],
        &mut options,
    )
    .expect("the options retarget");

    let source_skeleton = skeleton_of(&source_skin);
    let skin = source_skin.borrow();
    json!({
        "sourceSkin": { "name": skin.name, "bones": source_skeleton.borrow().bones.len() },
        "clip": clip(&retargeted),
        "afterRetarget": { "target": bones(&target_skeleton), "source": bones(&source_skeleton) },
    })
}

fn retarget_case() -> Value {
    let Setup {
        scene,
        source,
        target_skin,
        ..
    } = setup();

    let source_skin = first_skinned_mesh(&source.group);
    let mut source_mixer = AnimationMixer::new(Box::new(source.scene_resolver()));
    let action = source_mixer.clip_action(&source.animations[0], None, None);
    source_mixer.play(action);
    source_mixer.update(0.5);
    scene.update_matrix_world();

    let mut offset = Matrix4::identity();
    offset.make_rotation_from_euler(&Euler::new(0.3, -0.2, 0.1));
    let mut options = RetargetOptions {
        hip: "mixamorigHips".to_string(),
        scale: 0.01,
        get_bone_name: Some(mixamo_name()),
        preserve_bone_positions: false,
        local_offsets: Some([("Spine".to_string(), offset)].into_iter().collect()),
        hip_position: Some(Vector3::new(0.0, 10.0, 0.0)),
        ..RetargetOptions::default()
    };
    retarget(
        &SkeletonSource::Object(target_skin.clone()),
        &SkeletonSource::Object(source_skin.clone()),
        &mut options,
    )
    .expect("retarget onto the skin");
    let target_skeleton = skeleton_of(&target_skin);
    let onto = bones(&target_skeleton);

    source_mixer.update(0.25);
    scene.update_matrix_world();

    let mut options = RetargetOptions {
        hip: "mixamorigHips".to_string(),
        get_bone_name: Some(mixamo_name()),
        ..RetargetOptions::default()
    };
    retarget(
        &SkeletonSource::Skeleton(target_skeleton.clone()),
        &SkeletonSource::Skeleton(skeleton_of(&source_skin)),
        &mut options,
    )
    .expect("retarget skeleton to skeleton");

    json!({
        "onto": onto,
        "skeletonToSkeleton": bones(&target_skeleton),
        "optionsAfter": {
            "useTargetMatrix": options.use_target_matrix,
            "preserveBoneMatrix": options.preserve_bone_matrix,
        },
    })
}

fn pose_case() -> Value {
    let Setup {
        scene, target_skin, ..
    } = setup();

    let skeleton = skeleton_of(&target_skin);
    let root_parent = skeleton.borrow().bones[0]
        .parent()
        .expect("the root bone has a parent");
    {
        let mut parent = root_parent.borrow_mut();
        let (x, z) = (parent.rotation.x, parent.rotation.z);
        parent.set_rotation(x, 0.4, z);
    }
    scene.update_matrix_world();
    skeleton.borrow_mut().pose();

    let parent = root_parent.borrow();
    json!({
        "rootParent": parent.name,
        "rootParentIsBone": three_rs::objects::is_bone(&parent),
        "bones": bones(&skeleton),
    })
}

/// `new THREE.Matrix4().makeRotationY( THREE.MathUtils.degToRad( deg ) )`.
fn rotation_y(deg: f64) -> Matrix4 {
    let mut m = Matrix4::identity();
    m.make_rotation_y(deg_to_rad(deg));
    m
}

/// `webgpu_animation_retargeting`'s module body, `getSource()` and
/// `retargetModel()`, in the script's `gltfPage` order.
fn gltf_page() -> Value {
    let models = three_js_dir().join("examples/models");
    let source = GltfLoader::load(models.join("gltf/Michelle.glb")).expect("Michelle.glb loads");
    let target = GltfLoader::load(models.join("gltf/Soldier.glb")).expect("Soldier.glb loads");

    let scene = Scene::new();
    scene.add(&source.scene);
    scene.add(&target.scene);

    source.scene.borrow_mut().position.x -= 0.8;
    target.scene.borrow_mut().position.x += 0.7;
    target.scene.borrow_mut().position.z -= 0.1;
    target.scene.borrow_mut().scale.set_scalar(0.01);
    for (model, y) in [
        (&source.scene, std::f64::consts::FRAC_PI_2),
        (&target.scene, -std::f64::consts::FRAC_PI_2),
    ] {
        let mut model = model.borrow_mut();
        let (x, z) = (model.rotation.x, model.rotation.z);
        model.set_rotation(x, y, z);
    }

    // getSource( sourceModel )
    let source_clip = &source.animations[0];
    let helper = SkeletonHelper::new(&source.scene);
    let skeleton = Rc::new(RefCell::new(Skeleton::new(helper.bones.clone(), None)));
    let mut source_mixer = AnimationMixer::new(Box::new(source.scene_resolver()));
    let action = source_mixer.clip_action(&source.animations[0], None, None);
    source_mixer.play(action);

    // retargetModel( source, targetModel )
    let target_skin = target.scene.children()[0].children()[0].clone();
    let (cw45, ccw180, cw180) = (rotation_y(45.0), rotation_y(-180.0), rotation_y(180.0));
    let mut foot = Matrix4::identity();
    foot.make_rotation_from_euler(&Euler::new(
        deg_to_rad(45.0),
        deg_to_rad(180.0),
        deg_to_rad(0.0),
    ));
    let local_offsets = [
        ("LeftShoulder", cw45),
        ("RightShoulder", ccw180),
        ("LeftArm", cw45),
        ("RightArm", ccw180),
        ("LeftForeArm", cw45),
        ("RightForeArm", ccw180),
        ("LeftHand", cw45),
        ("RightHand", ccw180),
        ("LeftUpLeg", cw180),
        ("RightUpLeg", cw180),
        ("LeftLeg", cw180),
        ("RightLeg", cw180),
        ("LeftFoot", foot),
        ("RightFoot", foot),
        ("LeftToeBase", cw180),
        ("RightToeBase", cw180),
    ]
    .into_iter()
    .map(|(name, m)| (format!("mixamorig{name}"), m))
    .collect();
    let names = [
        "Hips",
        "Spine",
        "Spine2",
        "Head",
        "LeftShoulder",
        "RightShoulder",
        "LeftArm",
        "RightArm",
        "LeftForeArm",
        "RightForeArm",
        "LeftHand",
        "RightHand",
        "LeftUpLeg",
        "RightUpLeg",
        "LeftLeg",
        "RightLeg",
        "LeftFoot",
        "RightFoot",
        "LeftToeBase",
        "RightToeBase",
    ]
    .into_iter()
    .map(|name| (format!("mixamorig{name}"), format!("mixamorig{name}")))
    .collect();

    let mut options = RetargetOptions {
        hip: "mixamorigHips".to_string(),
        scale: 1.0 / target.scene.borrow().scale.y,
        local_offsets: Some(local_offsets),
        names,
        ..RetargetOptions::default()
    };
    let retargeted = retarget_clip(
        &target_skin,
        &SkeletonSource::Skeleton(skeleton.clone()),
        source_clip,
        &mut options,
    )
    .expect("the page's retarget");
    let target_skeleton = skeleton_of(&target_skin);
    let after_retarget = json!({ "target": bones(&target_skeleton), "source": bones(&skeleton) });

    let mut mixer = AnimationMixer::new(Box::new(SceneResolver::new(target_skin.clone())));
    let action = mixer.clip_action(&retargeted, None, None);
    mixer.play(action);

    source_mixer.update(0.0);
    mixer.update(0.0);
    scene.update_matrix_world();
    let graded = json!({ "target": bones(&target_skeleton), "source": bones(&skeleton) });

    source_mixer.update(0.5);
    mixer.update(0.5);
    scene.update_matrix_world();
    let later = json!({ "target": bones(&target_skeleton), "source": bones(&skeleton) });

    let skin = target_skin.borrow();
    json!({
        "targetSkin": { "name": skin.name, "type": skin.object_type },
        "sourceClip": {
            "name": source_clip.name,
            "duration": source_clip.duration,
            "tracks": source_clip.tracks.len(),
        },
        "helperBones": helper.bones.iter().map(|bone| bone.borrow().name.clone()).collect::<Vec<_>>(),
        "clip": clip(&retargeted),
        "afterRetarget": after_retarget,
        "graded": graded,
        "later": later,
    })
}

fn clone_case() -> Value {
    let models = three_js_dir().join("examples/models");
    let model = GltfLoader::load(models.join("gltf/Soldier.glb")).expect("Soldier.glb loads");

    let scene = Scene::new();
    scene.add(&model.scene);
    model.scene.borrow_mut().position.x -= 0.5;

    let copy = clone(&model.scene);
    scene.add(&copy);
    {
        let mut object = copy.borrow_mut();
        object.position.x += 1.0;
        let (x, z) = (object.rotation.x, object.rotation.z);
        object.set_rotation(x, 0.6, z);
    }

    let mut mixer = AnimationMixer::new(Box::new(SceneResolver::new(copy.clone())));
    let action = mixer.clip_action(&model.animations[1], None, None);
    mixer.play(action);
    mixer.update(0.5);
    scene.update_matrix_world();

    let skins = |root: &ObjectRef| {
        let mut found = Vec::new();
        root.traverse(&mut |node| {
            if node.borrow().payload.is_skinned_mesh() {
                found.push(node.clone());
            }
        });
        found
    };

    let record = |mesh: &ObjectRef, source: Option<&ObjectRef>| -> Value {
        let skeleton = skeleton_of(mesh);
        skeleton.borrow_mut().update();
        let object = mesh.borrow();
        let skin = object.payload.skinned_mesh().unwrap();
        let (shares_skeleton, shares_geometry) = match source {
            Some(source) => {
                let source = source.borrow();
                let source = source.payload.skinned_mesh().unwrap();
                (
                    Rc::ptr_eq(source.skeleton.as_ref().unwrap(), &skeleton),
                    Rc::ptr_eq(source.geometry(), skin.geometry()),
                )
            }
            None => (false, false),
        };
        let skeleton = skeleton.borrow();
        json!({
            "name": object.name,
            "sharesSourceSkeleton": shares_skeleton,
            "sharesSourceGeometry": shares_geometry,
            "bones": skeleton.bones.iter().map(|b| b.borrow().name.clone()).collect::<Vec<_>>(),
            "bonesUnderCopy": skeleton
                .bones
                .iter()
                .map(|b| copy.get_object_by_id(b.borrow().id).is_some())
                .collect::<Vec<_>>(),
            "bindMatrix": floats(skin.bind_matrix.elements),
            "bindMatrixInverse": floats(skin.bind_matrix_inverse.elements),
            "boneInverses": floats(skeleton.bone_inverses.iter().flat_map(|m| m.elements)),
            "boneMatrices": floats(skeleton.bone_matrices.iter().map(|&v| f64::from(v))),
        })
    };

    let mut names = Vec::new();
    copy.traverse(&mut |node| names.push(node.borrow().name.clone()));
    let source_skins = skins(&model.scene);
    let copy_skins = skins(&copy);

    json!({
        "clip": model.animations[1].name,
        "names": names,
        "source": source_skins.iter().map(|mesh| record(mesh, None)).collect::<Vec<_>>(),
        "copy": copy_skins
            .iter()
            .enumerate()
            .map(|(i, mesh)| record(mesh, source_skins.get(i)))
            .collect::<Vec<_>>(),
    })
}

// --- Comparing ------------------------------------------------------------------

/// The clip's arrays are `Float32Array`s; everything else is `f64`.
fn tolerance(path: &str) -> f64 {
    if path.contains(".clip.") || path.contains(".boneMatrices") {
        1e-6
    } else {
        1e-9
    }
}

fn compare(path: &str, expected: &Value, actual: &Value, failures: &mut Vec<String>) {
    match (expected, actual) {
        (Value::Number(e), Value::Number(a)) => {
            let (e, a) = (e.as_f64().unwrap(), a.as_f64().unwrap());
            let scale = e.abs().max(a.abs()).max(1.0);
            if (e - a).abs() > tolerance(path) * scale {
                failures.push(format!("{path}: three {e}, port {a}"));
            }
        }
        (Value::Array(e), Value::Array(a)) => {
            if e.len() != a.len() {
                failures.push(format!(
                    "{path}: three has {} entries, port {}",
                    e.len(),
                    a.len()
                ));
                return;
            }
            for (i, (e, a)) in e.iter().zip(a).enumerate() {
                compare(&format!("{path}[{i}]"), e, a, failures);
            }
        }
        (Value::Object(e), Value::Object(a)) => {
            for (key, e) in e {
                match a.get(key) {
                    Some(a) => compare(&format!("{path}.{key}"), e, a, failures),
                    None => failures.push(format!("{path}.{key}: missing in the port")),
                }
            }
            for key in a.keys().filter(|key| !e.contains_key(*key)) {
                failures.push(format!("{path}.{key}: not in three's"));
            }
        }
        _ => {
            if expected != actual {
                failures.push(format!("{path}: three {expected}, port {actual}"));
            }
        }
    }
}

type Case = fn() -> Value;

#[test]
fn skeleton_utils_match_three() {
    let reference = reference();
    let reference = reference.as_object().expect("the reference is an object");

    let cases: Vec<(&str, Case)> = vec![
        ("page", page),
        ("options", options),
        ("retarget", retarget_case),
        ("pose", pose_case),
        ("gltfPage", gltf_page),
        ("clone", clone_case),
    ];

    let mut names: Vec<&str> = cases.iter().map(|(name, _)| *name).collect();
    let mut reference_names: Vec<&str> = reference.keys().map(String::as_str).collect();
    names.sort_unstable();
    reference_names.sort_unstable();
    assert_eq!(names, reference_names, "the case lists have drifted apart");

    let mut failures = Vec::new();
    let mut counts = Vec::new();
    for (name, build) in cases {
        let before = failures.len();
        compare(name, &reference[name], &build(), &mut failures);
        counts.push(format!("{name}: {}", failures.len() - before));
    }

    assert!(
        failures.is_empty(),
        "{} differences from three.js ({}):\n{}",
        failures.len(),
        counts.join(", "),
        failures
            .iter()
            .take(60)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
