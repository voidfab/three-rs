//! Port of `three.js/test/unit/src/objects/InstancedMesh.tests.js`, plus an
//! `InstancedMesh.raycast()` case checked against three.js under node.
//!
//! `dispose` is not ported: GPU resources are released by `Drop`.

use std::rc::Rc;

use three_rs::core::{Object3D, Raycaster};
use three_rs::geometries::box_geometry;
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::math::{Matrix4, Vector3};
use three_rs::objects::InstancedMesh;

fn instanced(count: usize) -> three_rs::core::ObjectRef {
    InstancedMesh::new(
        Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1)),
        MeshBasicNodeMaterial::default(),
        count,
    )
}

#[test]
fn extending() {
    let object = instanced(1);
    assert!(object.borrow().is_mesh(), "InstancedMesh extends from Mesh");
    object.add(&Object3D::new_node());
    assert_eq!(object.children().len(), 1);
}

#[test]
fn instancing() {
    assert!(
        instanced(1).borrow().is_instanced_mesh(),
        "Can instantiate a InstancedMesh."
    );
}

#[test]
fn is_instanced_mesh() {
    assert!(
        instanced(1).borrow().is_instanced_mesh(),
        "InstancedMesh.isInstancedMesh should be true"
    );
}

#[test]
fn raycast() {
    let mesh = instanced(3);
    for i in 0..3 {
        let mut matrix = Matrix4::identity();
        matrix.make_translation(2.0 * i as f64 - 2.0, 0.0, 0.0);
        mesh.borrow_mut().set_matrix_at(i, &matrix);
    }
    mesh.update_matrix_world(false);

    let raycaster = Raycaster::new(
        Vector3::new(2.0, 0.1, 5.0),
        Vector3::new(0.0, 0.0, -1.0),
        0.0,
        f64::INFINITY,
    );
    let hits = raycaster.intersect_object(&mesh, false);
    assert_eq!(hits.len(), 1);
    let hit = &hits[0];
    assert_eq!(hit.instance_id, Some(2));
    assert_eq!(hit.distance, 4.5);
    assert_eq!(hit.point, Vector3::new(2.0, 0.1, 0.5));
    assert_eq!(hit.face_index, Some(8));
    let face = hit.face.unwrap();
    assert_eq!((face.a, face.b, face.c), (16, 18, 17));
    let uv = hit.uv.unwrap();
    assert!((uv.x - 0.5).abs() < 1e-12 && (uv.y - 0.6).abs() < 1e-12);
}

/// `setMorphAt( index, object )`: row `index` of the morph texture is the base
/// influence then the object's `morphTargetInfluences`; the base is 1 for
/// relative morph targets (glTF's) and 1 less the sum otherwise. The texture is
/// `influences + 1` texels wide and `count` high, one red float per texel.
#[test]
fn set_morph_at_writes_the_base_then_the_influences_into_the_instance_row() {
    for (relative, base) in [(true, 1.0_f32), (false, 1.0 - 0.25 - 0.5)] {
        let mut geometry = box_geometry(1.0, 1.0, 1.0, 1, 1, 1);
        geometry.morph_targets_relative = relative;
        let mesh = InstancedMesh::new(Rc::new(geometry), MeshBasicNodeMaterial::default(), 3);
        assert!(
            mesh.borrow().morph_texture().is_none(),
            "made on the first call"
        );

        let dummy = three_rs::Mesh::new(
            Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1)),
            MeshBasicNodeMaterial::default(),
        );
        dummy
            .borrow_mut()
            .mesh_mut()
            .expect("a mesh")
            .morph_target_influences = vec![0.25, 0.5];

        mesh.borrow_mut().set_morph_at(1, &dummy.borrow());

        let object = mesh.borrow();
        let texture = object.morph_texture().expect("a morph texture");
        assert!(texture.is_single_channel());
        assert_eq!(texture.size(), (3, 3));
        let rows = texture.with_f32(|array| array.to_vec());
        assert_eq!(rows.len(), 3 * 3, "(influences + 1) x count");
        assert_eq!(&rows[0..3], &[0.0, 0.0, 0.0], "row 0 untouched");
        assert_eq!(&rows[3..6], &[base, 0.25, 0.5], "relative: {relative}");
        assert_eq!(&rows[6..9], &[0.0, 0.0, 0.0], "row 2 untouched");
    }
}
