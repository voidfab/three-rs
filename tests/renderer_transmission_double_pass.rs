//! `RenderList.transparentDoublePass` and `Renderer._renderTransparents()`:
//! a transmissive `DoubleSide` material is drawn twice, **every** back side in
//! the list before **any** front side.
//!
//! The order matters because a transmissive front side does not see the
//! scene: it samples `viewportFrontSideTexture`, a copy of the frame taken
//! once per `render()`, before the first front side that transmits. three
//! draws all the back sides first, so that copy holds each object's own back
//! side, and a glass ball tinted by its volume is tinted twice: once through
//! the back half, once through the front. A port that splits each object in
//! turn (back, front, back, front, … in list order, which is what
//! `renderObject()` does for a transparent `DoubleSide` material without
//! transmission) takes the copy after the first object's back side only, so
//! every later ball's front side samples the frame without its own back
//! side, and comes out lighter. That was most of what kept
//! `webgpu_loader_materialx` one pixel over the grader's limit against three's
//! frame (the honey ball and the clear one, TRS47).
//!
//! The scene below draws two tinted balls, each alone and then both together,
//! one further away than the other. The two do not overlap on screen and the
//! balls are smooth (the transmission samples mip 0), so whatever order three
//! draws them in, each ball's pixels are the same together as alone. In the
//! split order the ball drawn second loses its own back side from its copy,
//! whichever of the two the sort puts second. Nothing here comes from an
//! image.

use std::rc::Rc;

use three_rs::materials::Side;
use three_rs::{
    sphere_geometry, AmbientLight, Color, Mesh, MeshPhysicalNodeMaterial, ObjectRef,
    OrthographicCamera, Renderer, RendererParameters, Scene,
};

const W: u32 = 96;
const H: u32 = 64;

/// `new OrthographicCamera( -1.5, 1.5, 1, -1, 0.1, 100 )` at `z = 10`.
fn camera() -> OrthographicCamera {
    let mut camera = OrthographicCamera::new(-1.5, 1.5, 1.0, -1.0, 0.1, 100.0);
    camera.object.position.z = 10.0;
    camera.update_matrix_world();
    camera
}

/// A clear ball tinted by its volume: `transmission = 1`, a slab one unit
/// thick that keeps a quarter of the light (`attenuationColor` 0.5 over an
/// `attenuationDistance` of 0.5), `DoubleSide` and transparent, as
/// `MaterialXLoader` sets every transmissive surface.
fn glass_ball(x: f64, z: f64) -> ObjectRef {
    let mut material = MeshPhysicalNodeMaterial::physical(Color::new(1.0, 1.0, 1.0), 0.0, 0.0);
    material.transmission = 1.0;
    material.thickness = 1.0;
    material.attenuation_color = Color::new(0.5, 0.5, 0.5);
    material.attenuation_distance = 0.5;
    material.side = Side::Double;
    material.transparent = true;
    let ball = Mesh::new(Rc::new(sphere_geometry(0.4, 32, 16)), material);
    {
        let mut ball = ball.borrow_mut();
        ball.position.x = x;
        ball.position.z = z;
    }
    ball
}

fn renderer() -> Renderer {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(W as f64, H as f64);
    renderer
}

/// The canvas after one `render()` of `balls` over a flat orange background,
/// under a white ambient light: with no light and no environment three's
/// `setupLighting()` builds no lighting chain, so there would be no
/// transmission, only the balls' unlit white.
fn frame(balls: &[ObjectRef]) -> Vec<u8> {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0xff8020));
    scene.add(&AmbientLight::new(Color::from_hex(0xffffff), 1.0));
    for ball in balls {
        scene.add(ball);
    }
    let mut renderer = renderer();
    renderer.render(&scene, &mut camera());
    let (w, h, pixels) = renderer.read_canvas_pixels().expect("canvas readback");
    assert_eq!((w, h), (W, H));
    pixels
}

fn rgb(pixels: &[u8], column: u32, row: u32) -> [u8; 3] {
    let at = ((row * W + column) * 4) as usize;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

/// The near ball sits at `x = 0.75` (column 72 of 96), the far one at
/// `x = -0.75` (column 24), both on the middle row.
#[test]
fn every_back_side_is_drawn_before_any_front_side() {
    let near = || glass_ball(0.75, 0.0);
    let far = || glass_ball(-0.75, -2.0);
    let near_alone = frame(&[near()]);
    let far_alone = frame(&[far()]);
    let together = frame(&[far(), near()]);

    let background = [0xff, 0x80, 0x20];
    for (ball, alone, centre) in [("near", &near_alone, 72), ("far", &far_alone, 24)] {
        for (column, row) in [(centre, 32), (centre - 4, 30), (centre + 4, 34)] {
            let want = rgb(alone, column, row);
            // The ball is there, and tinted: not the background, and not
            // the unlit white of a material with no lighting chain.
            assert_ne!(want, background, "the {ball} ball at ( {column}, {row} )");
            assert_ne!(
                want,
                [255, 255, 255],
                "the {ball} ball at ( {column}, {row} ) is lit"
            );
            let got = rgb(&together, column, row);
            println!("{ball} ball ( {column}, {row} ): alone {want:?}, together {got:?}");
            let off = want
                .iter()
                .zip(got)
                .map(|(a, b)| (i32::from(*a) - i32::from(b)).abs())
                .max()
                .unwrap();
            assert!(
                off <= 1,
                "the {ball} ball at ( {column}, {row} ) is {got:?} beside the other glass ball and \
                 {want:?} alone: its front side must see its own back side whatever transmits \
                 before it (three draws every back side first)"
            );
        }
    }
}
