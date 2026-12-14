//! `material.geometryNode` holding something other than a `ComputeNode`
//! (TRS12). The port builds a geometry node only for a `ComputeNode`, the one
//! kind three's examples assign (`webgpu_compute_geometry`); any other node
//! used to panic at the material's build, inside `render()`. It is a typed
//! error now:
//!
//! - [`MeshBasicNodeMaterial::check_supported`] returns
//!   [`Error::UnsupportedNode`] before the first frame;
//! - the build itself ([`NodeBuilder::try_build`]) returns the same error
//!   instead of panicking;
//! - `render()` skips the draw of that material and draws the rest.

use std::rc::Rc;

use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::nodes::tsl::{compute, vec3};
use three_rs::nodes::{ComputeFlow, NodeBuilder};
use three_rs::{
    plane_geometry, Color, Error, Mesh, PerspectiveCamera, Renderer, RendererParameters, Scene,
};

const SIZE: f64 = 32.0;

fn with_geometry_node() -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(0xff0000);
    material.geometry_node = Some(vec3(1.0, 0.0, 0.0));
    material
}

fn is_geometry_node_error(error: &Error) -> bool {
    matches!(
        error,
        Error::UnsupportedNode {
            field: "geometryNode",
            expected: "ComputeNode",
        }
    )
}

#[test]
fn check_supported_refuses_a_geometry_node_that_is_not_a_compute_node() {
    let material = with_geometry_node();
    let error = material
        .check_supported()
        .expect_err("a vec3 geometryNode is not supported");
    assert!(is_geometry_node_error(&error), "{error:?}");
    assert_eq!(
        error.to_string(),
        "material.geometryNode is ported for a ComputeNode only"
    );

    // A compute node passes, and so does no geometry node at all.
    let mut kernel = MeshBasicNodeMaterial::new();
    kernel.geometry_node = Some(compute(ComputeFlow::new(Vec::new(), 1)));
    assert!(kernel.check_supported().is_ok());
    assert!(MeshBasicNodeMaterial::new().check_supported().is_ok());
}

#[test]
fn the_build_returns_the_error_instead_of_panicking() {
    let material = with_geometry_node();
    let flow = setup(&material, &SetupContext::default(), None);
    match NodeBuilder::new().try_build(&flow) {
        Ok(_) => panic!("the build should refuse a vec3 geometryNode"),
        Err(error) => assert!(is_geometry_node_error(&error), "{error:?}"),
    }
}

#[test]
fn render_skips_the_unsupported_draw_and_draws_the_rest() {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));

    // Left half: the refused material; right half: plain green.
    let refused = Mesh::new(
        Rc::new(plane_geometry(1.0, 2.0, 1, 1)),
        with_geometry_node(),
    );
    refused.borrow_mut().position.x = -0.5;
    scene.add(&refused);
    let mut green = MeshBasicNodeMaterial::new();
    green.color = Color::from_hex(0x00ff00);
    let drawn = Mesh::new(Rc::new(plane_geometry(1.0, 2.0, 1, 1)), green);
    drawn.borrow_mut().position.x = 0.5;
    scene.add(&drawn);

    // 90° at a distance of 1: the view spans [ -1, 1 ] both ways.
    let mut camera = PerspectiveCamera::new(90.0, 1.0, 0.1, 10.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 1.0);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_size(SIZE, SIZE);
    renderer.render(&scene, &mut camera);
    renderer.render(&scene, &mut camera);
    let pixels = renderer.read_canvas_pixels().unwrap().2;

    let at = |x: usize, y: usize| {
        let i = (y * SIZE as usize + x) * 4;
        [pixels[i], pixels[i + 1], pixels[i + 2]]
    };
    let row = SIZE as usize / 2;
    assert_eq!(
        at(SIZE as usize / 4, row),
        [0, 0, 0],
        "the refused draw is skipped"
    );
    assert_eq!(
        at(3 * SIZE as usize / 4, row),
        [0, 255, 0],
        "the other draw is drawn"
    );
}
