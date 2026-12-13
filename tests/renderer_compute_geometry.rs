//! `material.geometryNode` on `webgpu_compute_geometry`: what the kernel it
//! carries does to the frame, beyond the one graded picture.
//!
//! The graded frame is the head at rest, which a material with no kernel at
//! all would also draw if it read the model's own positions. So the frame is
//! checked against three controls:
//!
//! - **At rest the jelly is the head.** The page's first frame is the same
//!   bytes as the head drawn with a plain `MeshNormalNodeMaterial`: the
//!   `onInit` kernel copied every rest position into the storage positions
//!   and the first update moved none of them.
//! - **Without the geometry node there is no head.** The same material with
//!   no `geometryNode` reads storage positions nothing ever wrote, all zero,
//!   so every triangle is degenerate and the frame is the background alone:
//!   the geometry node is what dispatches the kernels.
//! - **The pointer pulls the jelly.** With the pointer on the face (a
//!   raycast hit sets `pointerPosition.w` to 1), a few frames of the update
//!   kernel move the vertices near it and the frame is no longer the head at
//!   rest.

use three_rs::objects::Payload;
use three_rs::MeshBasicNodeMaterial;

#[path = "../examples/webgpu_compute_geometry.rs"]
#[allow(dead_code)]
mod example;

use example::{App, INNER_HEIGHT, INNER_WIDTH};

fn frame(app: &mut App) -> Vec<u8> {
    example::animate(app);
    app.renderer.read_canvas_pixels().unwrap().2
}

fn with_material(app: &mut App, edit: impl FnOnce(&mut MeshBasicNodeMaterial)) {
    let mut node = app.mesh.borrow_mut();
    let Payload::Mesh(mesh) = &mut node.payload else {
        panic!("the head is a mesh");
    };
    edit(mesh.material.as_mut().expect("the head has its material"));
}

fn differing(a: &[u8], b: &[u8]) -> usize {
    a.chunks_exact(4)
        .zip(b.chunks_exact(4))
        .filter(|(x, y)| x != y)
        .count()
}

#[test]
fn at_rest_the_jelly_is_the_head() {
    three_rs::testing::pin_time(Some(0.0));
    let mut jelly = example::init();
    let jelly_frame = frame(&mut jelly);

    let mut plain = example::init();
    with_material(&mut plain, |material| {
        *material = MeshBasicNodeMaterial::normal();
    });
    let plain_frame = frame(&mut plain);

    let mut hidden = example::init();
    hidden.mesh.borrow_mut().visible = false;
    let hidden_frame = frame(&mut hidden);

    assert!(
        differing(&plain_frame, &hidden_frame) > 10_000,
        "the plain head covers the middle of the frame"
    );
    assert_eq!(
        differing(&jelly_frame, &plain_frame),
        0,
        "the jelly at rest is the head, pixel for pixel"
    );
}

#[test]
fn without_the_geometry_node_there_is_no_head() {
    three_rs::testing::pin_time(Some(0.0));
    let mut no_kernel = example::init();
    with_material(&mut no_kernel, |material| material.geometry_node = None);
    let no_kernel_frame = frame(&mut no_kernel);

    let mut hidden = example::init();
    hidden.mesh.borrow_mut().visible = false;
    let hidden_frame = frame(&mut hidden);

    assert_eq!(
        differing(&no_kernel_frame, &hidden_frame),
        0,
        "storage positions no kernel wrote are zero: nothing is drawn"
    );
    assert_eq!(no_kernel.renderer.info().compute.calls, 0);
}

#[test]
fn the_pointer_pulls_the_jelly() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = example::init();
    let rest = frame(&mut app);

    example::pointer_move(
        &mut app,
        INNER_WIDTH / 2.0,
        INNER_HEIGHT / 2.0,
        INNER_WIDTH,
        INNER_HEIGHT,
    );
    let pointer = app.uniforms.pointer_value.get();
    assert_eq!(pointer[3], 1.0, "the middle of the frame is on the face");

    let mut pulled = rest.clone();
    for _ in 0..10 {
        pulled = frame(&mut app);
    }
    assert!(
        differing(&rest, &pulled) > 100,
        "ten frames of the brush move the face: {} pixels changed",
        differing(&rest, &pulled)
    );
}
