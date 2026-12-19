//! `builtinGIContext( aoNode, giNode )` (`src/nodes/core/ContextNode.js`), a
//! prerequisite of `webgpu_vxgi` (`scenePass.contextNode = builtinGIContext(
//! ao.sample( screenUV ).r, gi.sample( screenUV ).rgb )`), installed with
//! `PassNode::set_context_gi`. Read back from the canvas:
//!
//! * a lit, opaque material with no light and no environment is black
//!   without the context (`setupLighting()` builds the lighting chain only for
//!   a light or a material lighting, and `setupOutgoingLight()` is `vec3( 0 )`
//!   for a material whose `lights` is true: three's own frame of it is in
//!   `tests/materials_no_lights.rs`) and lit by `gi` alone with it
//!   (`IrradianceNode( getGI() )` is a material lighting that adds to its
//!   `irradiance`);
//! * the AO does not occlude the GI a second time: `getGI` divides `gi` by
//!   `ao.max( 1e-3 )` and `getAO` multiplies the indirect diffuse by the same,
//!   so the frame under `ao = 0.5` is the frame under `ao = 1`;
//! * a transparent material takes neither (`if ( material.transparent ===
//!   true ) return inputNode;`), so it has no material lighting and stays
//!   black;
//! * Lambert (`PhongLightingModel`'s indirect tail) is lit by it too, and is
//!   black without it like the Standard. (TRS49 recorded three's unlit
//!   Lambert as white; three's dump and frame say black, TRS54.)
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::geometries::plane_geometry;
use three_rs::nodes::tsl::{float, vec3};
use three_rs::{
    pass, Color, Mesh, MeshLambertNodeMaterial, MeshStandardNodeMaterial, OrthographicCamera,
    RenderPipeline, Renderer, RendererParameters, Scene,
};

const W: u32 = 96;
const H: u32 = 32;

/// Three unit quads side by side, left to right: an opaque Standard, a
/// transparent Standard and an opaque Lambert, all white, under no light.
fn scene() -> (Rc<RefCell<Scene>>, Rc<RefCell<OrthographicCamera>>) {
    let scene = Scene::new();
    let standard = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    let mut transparent = standard.clone();
    transparent.transparent = true;
    let lambert = MeshLambertNodeMaterial::lambert(Color::from_hex(0xffffff));
    for (x, material) in [(-1.0, standard), (0.0, transparent), (1.0, lambert)] {
        let quad = Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), material);
        quad.borrow_mut().position.x = x;
        scene.add(&quad);
    }
    let mut camera = OrthographicCamera::new(-1.5, 1.5, 0.5, -0.5, 0.1, 10.0);
    camera.object.position.z = 5.0;
    camera.update_matrix_world();
    (Rc::new(RefCell::new(scene)), Rc::new(RefCell::new(camera)))
}

/// The RGB at the centre of each quad (columns 16, 48 and 80).
fn frame(gi: Option<(f64, [f64; 3])>) -> [[u8; 3]; 3] {
    let mut renderer = Renderer::new(RendererParameters::default()).expect("a wgpu adapter");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(W as f64, H as f64);
    let (scene, camera) = scene();
    let scene_pass = pass(scene, camera);
    if let Some((ao, [r, g, b])) = gi {
        scene_pass.set_context_gi(float(ao), vec3(r, g, b));
    }
    let mut pipeline = RenderPipeline::new();
    pipeline.output_node = Some(scene_pass.texture_node("output"));
    pipeline.render(&mut renderer);
    let (_, _, pixels) = renderer.read_canvas_pixels().expect("canvas readback");
    [16u32, 48, 80].map(|x| {
        let at = ((H / 2 * W + x) * 4) as usize;
        [pixels[at], pixels[at + 1], pixels[at + 2]]
    })
}

#[test]
fn builtin_gi_context_lights_what_it_should_and_is_occluded_once() {
    let black = [0u8, 0, 0];
    let without = frame(None);
    assert_eq!(
        without, [black; 3],
        "no light, no environment, no context: every lit quad is black, as three draws it"
    );

    let lit = frame(Some((1.0, [1.0, 0.25, 0.0])));
    let [standard, transparent, lambert] = lit;
    println!("gi, ao 1: standard {standard:?}, transparent {transparent:?}, lambert {lambert:?}");
    assert!(
        standard[0] > 60 && standard[0] > standard[1] && standard[2] == 0,
        "the opaque Standard quad is lit by the GI's colour: {standard:?}"
    );
    assert!(
        lambert[0] > 60 && lambert[0] > lambert[1] && lambert[2] == 0,
        "the Lambert quad is lit by the GI too: {lambert:?}"
    );
    assert_eq!(
        transparent, black,
        "a transparent material takes no GI and stays black"
    );

    let half = frame(Some((0.5, [1.0, 0.25, 0.0])));
    for (i, (a, b)) in lit.iter().zip(&half).enumerate() {
        let off = a
            .iter()
            .zip(b)
            .map(|(x, y)| (i32::from(*x) - i32::from(*y)).abs())
            .max()
            .unwrap();
        assert!(
            off <= 1,
            "quad {i}: {a:?} under ao 1, {b:?} under ao 0.5: the GI is occluded once, by the AO it \
             was divided by"
        );
    }
}
