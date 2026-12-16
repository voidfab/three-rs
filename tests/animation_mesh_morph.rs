//! A glTF `weights` channel on an unnamed mesh node moves the mesh the
//! renderer draws.
//!
//! three's `GLTFLoader._createAnimationTracks` names a track's target
//! `object.name ? object.name : object.uuid`, and `PropertyBinding.findNode`
//! matches `uuid` beside `name`. facecap.glb's head (52 ARKit blend shapes) is
//! an unnamed node under `head`, so the port's track came out as
//! `.morphTargetInfluences`: no node name, which binds the mixer's root, where
//! no influences are registered. The binding never resolved, and
//! `webgpu_morphtargets_face` stood on the mesh's default weights forever. The
//! graded frame is one pixel off three's either way, so the grader could not
//! see it; the gallery's film did (TRS8). The loader then named the target by
//! uuid, ported `collectMorphTargets` (a multi-primitive group's sub-meshes get
//! a track each), and a plain `Mesh` keeps the influences the mixer writes.
//! Since TRS25 (after upstream #375) the unnamed node has three's own name,
//! its mesh's unique name, and the track targets that.

use three_rs::animation::{AnimationMixer, SceneResolver};
use three_rs::loaders::{GltfLoader, Ktx2Loader};
use three_rs::ObjectRef;

fn influences(node: &ObjectRef) -> Vec<f64> {
    node.borrow().payload.morph_target_influences()
}

#[test]
fn a_morph_track_on_a_plain_mesh_reaches_the_drawn_mesh() {
    let path = three_rs::testing::three_js_dir().join("examples/models/gltf/facecap.glb");
    if !path.is_file() {
        eprintln!("skipped: no {}", path.display());
        return;
    }
    let gltf = GltfLoader::load_with_ktx2(&path, &Ktx2Loader::new()).expect("facecap.glb");
    // the head: the one primitive with blend shapes, its node a plain Mesh;
    // the page's clip, `gltf.animations[ 0 ]`, is its weights track alone
    let head = gltf
        .primitives
        .iter()
        .find(|p| !p.morph_target_influences.borrow().is_empty())
        .expect("facecap has a morphing primitive");
    let mesh = head.node.clone();
    assert_eq!(
        mesh.borrow().object_type,
        "Mesh",
        "facecap's head is a plain Mesh"
    );

    // the page's mixer: rooted at `gltf.scene.children[ 0 ]`, each primitive's
    // influences beside it (`examples/webgpu_morphtargets_face.rs`)
    let root = gltf.scene.borrow().children[0].clone();
    let mut resolver = SceneResolver::new(root);
    for primitive in &gltf.primitives {
        resolver.add_morph_target_influences(
            &primitive.node,
            primitive.morph_target_influences.clone(),
        );
    }
    let mut mixer = AnimationMixer::new(Box::new(resolver));
    let action = mixer.clip_action(&gltf.animations[0], None, None);
    mixer.play(action);

    mixer.update(0.0);
    let first = influences(&mesh);
    assert_eq!(first.len(), 52);

    let mut moved = 0;
    for step in 1..=8 {
        mixer.update(0.25);
        let now = influences(&mesh);
        let shared = head.morph_target_influences.borrow().clone();
        assert_eq!(
            now, shared,
            "step {step}: the drawn mesh is not what the mixer wrote"
        );
        if now != first {
            moved += 1;
        }
    }
    assert!(moved > 0, "two seconds of the capture never moved the face");
}

/// `PropertyBinding.findNode` matches a node's `uuid` beside its name, at the
/// root and in the subtree; an unnamed node's tracks go by it.
#[test]
fn find_node_matches_the_uuid() {
    let root = three_rs::Object3D::new_node();
    let named = three_rs::Object3D::new_node();
    named.borrow_mut().name = "head".to_string();
    let unnamed = three_rs::Object3D::new_node();
    root.add(&named);
    named.add(&unnamed);

    let resolver = SceneResolver::new(root.clone());
    let id = |n: Option<ObjectRef>| n.map(|n| n.borrow().id);
    let uuid = unnamed.borrow().uuid();
    let root_uuid = root.borrow().uuid();
    assert_eq!(
        id(resolver.find_node(Some(&uuid))),
        Some(unnamed.borrow().id)
    );
    assert_eq!(
        id(resolver.find_node(Some("head"))),
        Some(named.borrow().id)
    );
    assert_eq!(
        id(resolver.find_node(Some(&root_uuid))),
        Some(root.borrow().id)
    );
    assert_eq!(unnamed.borrow().name_or_uuid(), uuid);
    assert_eq!(named.borrow().name_or_uuid(), "head");
    assert_ne!(uuid, root_uuid);
}

/// facecap's weights track names the head's unnamed mesh node by the name
/// `GLTFLoader` gives it (`object.name ? object.name : object.uuid`): three
/// names an unnamed node after its single primitive's mesh,
/// `createUniqueName( meshDef.name || 'mesh_' + meshIndex )`, so the target
/// is `mesh_2`, not the uuid (TRS25, after upstream #375;
/// `tests/gltf_meshopt.rs`' `facecap_mixer_drives_the_render_mesh` reads the
/// same track name from three's loader under node).
#[test]
fn facecap_weights_track_names_the_head_by_its_unique_name() {
    let path = three_rs::testing::three_js_dir().join("examples/models/gltf/facecap.glb");
    if !path.is_file() {
        eprintln!("skipped: no {}", path.display());
        return;
    }
    let gltf = GltfLoader::load_with_ktx2(&path, &Ktx2Loader::new()).expect("facecap.glb");
    let head = gltf
        .primitives
        .iter()
        .find(|p| !p.morph_target_influences.borrow().is_empty())
        .expect("facecap has a morphing primitive");
    let names: Vec<&str> = gltf.animations[0]
        .tracks
        .iter()
        .map(|t| t.name.as_str())
        .collect();
    assert_eq!(head.node.borrow().name, "mesh_2");
    assert_eq!(names, ["mesh_2.morphTargetInfluences"]);
}
