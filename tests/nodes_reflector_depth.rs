//! `reflector( { depth: true } )` and `reflectorNode.getDepthNode()` (TRS11):
//! the mirrored camera's render target carries a `DepthTexture`, and the
//! depth node — a second `ReflectorNode` over `_defaultRT.depthTexture` —
//! reads it, because `updateBefore()` points it at the target's:
//!
//! ```js
//! this.textureNode.value = renderTarget.texture;
//! if ( this.depth === true ) this.textureNode.getDepthNode().value = renderTarget.depthTexture;
//! ```
//!
//! The floor here is painted with nothing but the mirror's depth, over a red
//! box standing on it: where the mirror sees nothing the depth is the clear
//! value, 1 (white); where it sees the box it is nearer (grey). Read through
//! the default 1x1 target the floor would be one flat value.
//! `webgpu_reflection_blurred` is the page; it is graded in
//! `tests/e2e/main.rs`.

use std::rc::Rc;

use three_rs::geometries::box_geometry;
use three_rs::nodes::reflector_node::{reflector, ReflectorNode, ReflectorParameters};
use three_rs::nodes::tsl::{float, sample_at, vec3_join, vec4_join};
use three_rs::nodes::NodeRef;
use three_rs::{
    plane_geometry, Color, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, Renderer,
    RendererParameters, Scene, Vector3,
};

const SIZE: f64 = 96.0;

/// The frame: a red box on a floor whose colour is `floor( depth )`.
fn render(floor_color: impl Fn(&ReflectorNode) -> NodeRef) -> Vec<u8> {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));

    let mut parameters = ReflectorParameters::default();
    parameters.depth = true;
    let reflection = reflector(parameters);
    reflection
        .target()
        .borrow_mut()
        .rotate_x(-std::f64::consts::FRAC_PI_2);
    scene.add(&reflection.target());

    let mut floor_material = MeshBasicNodeMaterial::new();
    floor_material.color_node = Some(floor_color(&reflection));
    let floor = Mesh::new(Rc::new(plane_geometry(20.0, 20.0, 1, 1)), floor_material);
    floor.borrow_mut().rotate_x(-std::f64::consts::FRAC_PI_2);
    scene.add(&floor);

    let mut box_material = MeshBasicNodeMaterial::new();
    box_material.color = Color::from_hex(0xff0000);
    let red_box = Mesh::new(Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1)), box_material);
    red_box.borrow_mut().position.set(0.0, 0.5, 0.0);
    scene.add(&red_box);

    // near 1, far 10: the box's mirrored depth is well under 1.
    let mut camera = PerspectiveCamera::new(50.0, 1.0, 1.0, 10.0);
    camera.node.borrow_mut().position.set(0.0, 2.0, 4.0);
    camera.look_at(&Vector3::new(0.0, 0.0, 0.0));

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_size(SIZE, SIZE);
    renderer.render(&scene, &mut camera);
    renderer.read_canvas_pixels().unwrap().2
}

/// Grey pixels (red = green = blue) by value: (white, mid grey).
fn greys(pixels: &[u8]) -> (usize, usize) {
    let mut white = 0;
    let mut grey = 0;
    for px in pixels.chunks_exact(4) {
        if px[0] == px[1] && px[1] == px[2] {
            match px[0] {
                255 => white += 1,
                100..=249 => grey += 1,
                _ => {}
            }
        }
    }
    (white, grey)
}

#[test]
fn the_depth_node_reads_the_mirrored_cameras_depth() {
    let pixels = render(|reflection| {
        let depth = reflection
            .depth_node()
            .expect("made with depth: true")
            .node();
        vec4_join(vec![
            vec3_join(vec![depth.clone(), depth.clone(), depth]),
            float(1.0),
        ])
    });
    let (white, grey) = greys(&pixels);
    assert!(
        white > 500,
        "the mirror sees the clear depth round the box: {white} white"
    );
    assert!(grey > 50, "and the box nearer than that: {grey} grey");
}

#[test]
fn a_sample_node_masks_the_reflection_by_its_depth() {
    // `sample( ( uv ) => vec4( reflection.sample( uv ).rgb, reflection.sample( uv ).a.mul( depth.sample( uv ) ) ),
    // reflection.uvNode )`, at the node's own uv: the box's reflection is red
    // and keeps its alpha, so the frame shows red below the box.
    let pixels = render(|reflection| {
        let depth = reflection.depth_node().expect("made with depth: true");
        let colour = reflection.clone();
        let masked = sample_at(
            move |uv| {
                let texel = colour.sample(uv.clone());
                vec4_join(vec![texel.rgb(), texel.w().mul(depth.sample(uv).x())])
            },
            reflection.uv_node.clone(),
        );
        assert!(masked.uv_node().is_some());
        let at = masked.sample(reflection.uv_node.clone());
        vec4_join(vec![at.rgb(), float(1.0)])
    });
    let red = pixels
        .chunks_exact(4)
        .filter(|px| px[0] > 200 && px[1] == 0 && px[2] == 0)
        .count();
    // The box itself is red too; the reflection doubles it.
    let no_reflection = render(|_| {
        vec4_join(vec![
            vec3_join(vec![float(0.0), float(0.0), float(0.0)]),
            float(1.0),
        ])
    });
    let red_box_only = no_reflection
        .chunks_exact(4)
        .filter(|px| px[0] > 200 && px[1] == 0 && px[2] == 0)
        .count();
    assert!(
        red > red_box_only + 50,
        "the reflection adds red: {red} against {red_box_only}"
    );
}

#[test]
fn a_reflector_without_depth_has_no_depth_node() {
    let reflection = reflector(ReflectorParameters::default());
    assert!(reflection.depth_node().is_none());
}
