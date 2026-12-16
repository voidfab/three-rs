//! A `BatchedMesh` casts a shadow (TRS19).
//!
//! Three's shadow pass is `renderer.render( scene, shadow.camera )` with an
//! override material, so a `BatchedMesh` with `castShadow` runs its
//! `onBeforeRender()` and draws its instances into the map like any mesh.
//! `webgpu_shadowmap_array`'s forest is batched; before TRS19 the port's
//! shadow pass drew a batched caster as a plain mesh with no batch, and the
//! trees cast nothing.
//!
//! The same three boxes over a ground plane, once as three `Mesh`es and once
//! as one `BatchedMesh` of three instances: the two frames are the same, and
//! both differ from a frame whose casters cast nothing. The boxes stand
//! eighteen units from the origin and neither the camera nor the light's
//! shadow camera sees the origin, so the batch is culled by its instances'
//! sphere (`BatchedMesh.computeBoundingSphere()`), not by the packed
//! geometry's, which sits at the origin; before TRS19 the port culled it by
//! the latter and the batch drew nothing in either pass.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::geometries::{box_geometry, plane_geometry};
use three_rs::lights::ShadowMapType;
use three_rs::math::Matrix4;
use three_rs::objects::BatchedMesh;
use three_rs::{
    AmbientLight, Color, DirectionalLight, Mesh, MeshPhongNodeMaterial, PerspectiveCamera,
    Renderer, RendererParameters, Scene, Vector3,
};

const SIZE: f64 = 128.0;
const BOXES: [(f64, f64); 3] = [(15.0, -2.0), (20.5, 1.0), (18.0, 3.5)];

#[derive(Clone, Copy, PartialEq)]
enum Casters {
    Meshes,
    Batched,
    /// The meshes, `castShadow` off.
    None,
}

fn frame(casters: Casters) -> Vec<u8> {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_size(SIZE, SIZE);
    renderer.shadow_map_enabled = true;
    renderer.shadow_map_type = ShadowMapType::Basic;

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x101020));
    scene.add(&AmbientLight::new(Color::from_hex(0xffffff), 0.5));

    let light = DirectionalLight::new(Color::from_hex(0xffffff), 3.0);
    {
        let mut object = light.borrow_mut();
        // Low over +z, so the boxes' shadows reach several units towards -z
        // and the light's frame keeps world x as its own.
        object.position.set(0.0, 8.0, 10.0);
        object.cast_shadow = true;
        let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.camera.set_near(1.0);
        shadow.camera.set_far(40.0);
        // The light looks at the origin; its box spans x 8 to 28 in its own
        // frame, so the origin is outside it.
        shadow.camera.set_bounds(8.0, 28.0, 10.0, -10.0);
    }
    scene.add(&light);

    let ground = Mesh::new(
        Rc::new(plane_geometry(80.0, 80.0, 1, 1)),
        MeshPhongNodeMaterial::phong(Color::from_hex(0xbbbbbb)),
    );
    {
        let mut object = ground.borrow_mut();
        object.set_rotation(-PI / 2.0, 0.0, 0.0);
        object.receive_shadow = true;
    }
    scene.add(&ground);

    let cube = box_geometry(1.5, 3.0, 1.5, 1, 1, 1);
    let material = MeshPhongNodeMaterial::phong(Color::from_hex(0x4477cc));
    match casters {
        Casters::Meshes | Casters::None => {
            let cube = Rc::new(cube);
            for (x, z) in BOXES {
                let mesh = Mesh::new(cube.clone(), material.clone());
                {
                    let mut object = mesh.borrow_mut();
                    object.position.set(x, 2.0, z);
                    object.cast_shadow = casters == Casters::Meshes;
                }
                scene.add(&mesh);
            }
        }
        Casters::Batched => {
            let mesh = BatchedMesh::new(BOXES.len(), 100, 100, material);
            {
                let mut object = mesh.borrow_mut();
                object.cast_shadow = true;
                let batched = object.payload.batched_mesh_mut().unwrap();
                let id = batched.add_geometry(&cube);
                let mut matrix = Matrix4::identity();
                for (x, z) in BOXES {
                    let instance = batched.add_instance(id);
                    matrix.make_translation(x, 2.0, z);
                    batched.set_matrix_at(instance, &matrix);
                }
            }
            scene.add(&mesh);
        }
    }

    // On the shadows' side (-z), so the boxes do not hide them.
    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.5, 100.0);
    camera.node.borrow_mut().position.set(18.0, 14.0, -14.0);
    camera.look_at(&Vector3::new(18.0, 0.0, 0.0));

    renderer.render(&scene, &mut camera);
    renderer.read_canvas_pixels().unwrap().2
}

fn differing(a: &[u8], b: &[u8]) -> usize {
    a.chunks_exact(4)
        .zip(b.chunks_exact(4))
        .filter(|(p, q)| p.iter().zip(q.iter()).any(|(x, y)| x.abs_diff(*y) > 8))
        .count()
}

#[test]
fn a_batched_mesh_casts_the_shadow_its_meshes_would() {
    let meshes = frame(Casters::Meshes);
    let batched = frame(Casters::Batched);
    let none = frame(Casters::None);
    let pixels = (SIZE * SIZE) as usize;
    let shadowed = differing(&meshes, &none);
    let off = differing(&meshes, &batched);
    println!(
        "batched shadow: {off} of {pixels} pixels off the meshes' frame; {shadowed} shadowed in it"
    );
    assert!(
        shadowed > pixels / 100,
        "the boxes cast visible shadows ({shadowed})"
    );
    assert!(
        off <= pixels / 1000,
        "the batched boxes shade like the meshes: {off} of {pixels} pixels differ"
    );
}
