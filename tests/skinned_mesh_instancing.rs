//! A `SkinnedMesh` a page gives `isInstancedMesh`, an `instanceMatrix` and a
//! `count` draws `count` skinned copies, each moved by its matrix
//! (`webgpu_skinning_instancing`, TRS4).
//!
//! `NodeMaterial.setupPosition()` runs `skinning( object )` and then
//! `instancedMesh( object )` whenever `object.isInstancedMesh &&
//! object.instanceMatrix` is set, whatever the object's class, and
//! `RenderObject.getInstanceCount()` reads `object.count`. The oracle is a
//! small skinned square whose one bone lifts it, drawn as two instances under
//! a pixel camera: both copies must appear at their instance offsets plus the
//! bone's lift, and nothing at the mesh's own origin.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::core::BufferAttribute;
use three_rs::geometries::plane_geometry;
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::math::Matrix4;
use three_rs::objects::{Bone, InstancedBufferAttribute, Skeleton, SkinnedMesh};
use three_rs::{Color, OrthographicCamera, Renderer, RendererParameters, Scene};

const W: usize = 64;
const H: usize = 64;
/// The square's side, in pixels.
const SIDE: f64 = 8.0;
/// The bone's lift, in pixels.
const LIFT: f64 = 8.0;
/// The two instances' offsets.
const OFFSETS: [(f64, f64); 2] = [(16.0, 32.0), (48.0, 32.0)];

/// The red channel at world `( x, y )`: the camera puts `y = 0` at the bottom
/// row.
fn red(pixels: &[u8], x: f64, y: f64) -> u8 {
    let column = x as usize;
    let row = H - 1 - y as usize;
    pixels[(row * W + column) * 4]
}

#[test]
fn an_instanced_skinned_mesh_draws_every_instance_after_skinning() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(W as f64, H as f64);

    let mut geometry = plane_geometry(SIDE, SIDE, 1, 1);
    let count = geometry.position().unwrap().count();
    geometry.set_attribute("skinIndex", BufferAttribute::new(vec![0.0; count * 4], 4));
    geometry.set_attribute(
        "skinWeight",
        BufferAttribute::new([1.0, 0.0, 0.0, 0.0].repeat(count), 4),
    );
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(0xffffff);
    let mesh = SkinnedMesh::new(Rc::new(geometry), material);
    let bone = Bone::new();
    mesh.add(&bone);
    let skeleton = Rc::new(RefCell::new(Skeleton::new(vec![bone.clone()], None)));
    SkinnedMesh::bind(&mesh, skeleton, None);

    // The page's traverse: `child.isInstancedMesh = true; child.instanceMatrix
    // = new InstancedBufferAttribute( new Float32Array( n * 16 ), 16 );
    // child.count = n;` then one `dummy.matrix.toArray()` per instance.
    {
        let mut node = mesh.borrow_mut();
        let skin = node.skinned_mesh_mut().unwrap();
        let mut matrices = Vec::with_capacity(OFFSETS.len() * 16);
        for (x, y) in OFFSETS {
            let mut matrix = Matrix4::identity();
            matrix.make_translation(x, y, 0.0);
            matrices.extend(matrix.to_array().map(|e| e as f32));
        }
        skin.instance_matrix = Some(InstancedBufferAttribute::new(matrices, 16));
        skin.mesh.count = Some(OFFSETS.len());
    }
    // Skinning first: the bone lifts the square in the mesh's own space, and
    // the instance matrices move the lifted square.
    bone.borrow_mut().position.y = LIFT;

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&mesh);

    let mut camera = OrthographicCamera::new(0.0, W as f64, H as f64, 0.0, -1.0, 1.0);
    renderer.render(&scene, &mut camera);
    let (width, height, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((width as usize, height as usize), (W, H));

    for (i, (x, y)) in OFFSETS.into_iter().enumerate() {
        assert_eq!(
            red(&pixels, x, y + LIFT),
            255,
            "instance {i}: the lifted square is drawn at its instance offset"
        );
        assert_eq!(
            red(&pixels, x, y - LIFT),
            0,
            "instance {i}: nothing is drawn where the unlifted square would be"
        );
    }
    assert_eq!(
        red(&pixels, 2.0, 2.0 + LIFT),
        0,
        "nothing is drawn at the mesh's own origin"
    );
}
