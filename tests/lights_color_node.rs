//! `light.colorNode` (TRS11): `AnalyticLightNode`'s constructor takes it in
//! place of `uniform( color )`,
//!
//! ```js
//! this.colorNode = ( light && light.colorNode ) || uniform( this.color ).setGroup( renderGroup );
//! ```
//!
//! so the node stands for the colour and the intensity together, and it is
//! evaluated per fragment. `webgpu_reflection_blurred` paints its floor light
//! with rings over `positionWorld`; the page is graded in `tests/e2e/main.rs`.
//!
//! Each case lights a white lambert plane with a light whose own colour and
//! intensity give black, and whose `colorNode` gives blue: the frame is blue
//! only where the node is read.

use std::rc::Rc;

use three_rs::nodes::tsl::{position_world, vec3};
use three_rs::{
    plane_geometry, AmbientLight, Color, DirectionalLight, Mesh, MeshBasicNodeMaterial, ObjectRef,
    PerspectiveCamera, PointLight, Renderer, RendererParameters, Scene,
};

const SIZE: f64 = 64.0;

fn render(light: &ObjectRef) -> Vec<u8> {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    let plane = Mesh::new(
        Rc::new(plane_geometry(4.0, 4.0, 1, 1)),
        MeshBasicNodeMaterial::lambert(Color::from_hex(0xffffff)),
    );
    scene.add(&plane);
    scene.add(light);

    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 10.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 3.0);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_size(SIZE, SIZE);
    renderer.render(&scene, &mut camera);
    renderer.read_canvas_pixels().unwrap().2
}

/// The centre pixel's red, green and blue.
fn centre(pixels: &[u8]) -> [u8; 3] {
    let i = ((SIZE as usize / 2) * SIZE as usize + SIZE as usize / 2) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

fn with_color_node(light: &ObjectRef, node: three_rs::nodes::NodeRef) {
    light.borrow_mut().light_mut().unwrap().color_node = Some(node);
}

#[test]
fn a_point_light_reads_its_color_node_in_place_of_color_and_intensity() {
    let light = PointLight::new(Color::from_hex(0xffffff), 0.0, 0.0);
    light.borrow_mut().position.set(0.0, 0.0, 1.0);
    let dark = centre(&render(&light));
    assert_eq!(dark, [0, 0, 0], "intensity 0 and no colorNode: black");

    with_color_node(&light, vec3(0.0, 0.0, 4.0));
    let [r, g, b] = centre(&render(&light));
    assert!(
        r == 0 && g == 0 && b > 100,
        "the colorNode's blue: {r} {g} {b}"
    );
}

#[test]
fn a_point_light_color_node_is_evaluated_per_fragment() {
    // Blue on the right half of the plane, black on the left: the node reads
    // the lit fragment's world position.
    let light = PointLight::new(Color::from_hex(0xffffff), 0.0, 0.0);
    light.borrow_mut().position.set(0.0, 0.0, 1.0);
    let right = position_world().x().greater_than(0.0);
    with_color_node(
        &light,
        right.select(vec3(0.0, 0.0, 4.0), vec3(0.0, 0.0, 0.0)),
    );
    let pixels = render(&light);
    let at = |x: usize| {
        let i = ((SIZE as usize / 2) * SIZE as usize + x) * 4;
        pixels[i + 2]
    };
    assert_eq!(at(SIZE as usize / 2 - 8), 0, "left of centre is unlit");
    assert!(at(SIZE as usize / 2 + 8) > 100, "right of centre is blue");
}

#[test]
fn directional_and_ambient_lights_read_their_color_node() {
    let directional = DirectionalLight::new(Color::from_hex(0xffffff), 0.0);
    directional.borrow_mut().position.set(0.0, 0.0, 1.0);
    with_color_node(&directional, vec3(0.0, 0.0, 1.0));
    let [r, g, b] = centre(&render(&directional));
    assert!(r == 0 && g == 0 && b > 100, "directional: {r} {g} {b}");

    let ambient = AmbientLight::new(Color::from_hex(0xffffff), 0.0);
    with_color_node(&ambient, vec3(0.0, 0.0, 1.0));
    let [r, g, b] = centre(&render(&ambient));
    assert!(r == 0 && g == 0 && b > 100, "ambient: {r} {g} {b}");
}
