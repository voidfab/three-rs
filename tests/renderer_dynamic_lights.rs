//! What `DynamicLighting` draws, on the GPU, against three's own lighting.
//!
//! The graded page holds two point lights and an ambient light; this holds the
//! rest of what the batched loops promise, on a small frame:
//!
//! - **the same light**: every batched type (two ambient, a directional, a
//!   hemisphere, two point lights and a spot light) over a
//!   `MeshStandardMaterial` and a `MeshPhongMaterial` draws the same pixels
//!   through the data nodes' loops as through the built-in, unrolled lights,
//!   to a level of rounding. The types come in two scenes: all five at once
//!   bind thirteen uniform arrays to the fragment stage, one more than
//!   WebGPU's default `maxUniformBuffersPerShaderStage` of twelve, as each
//!   of three's `uniformArray`s is a binding of its own (three in a browser
//!   meets the same limit);
//! - **no build for a light**: with `renderer.lighting = new
//!   DynamicLighting()`, adding a point light and removing it again leave every
//!   program and pipeline as it was while the frame changes; without it the
//!   same added light builds programs (the control).

use std::rc::Rc;

use three_rs::addons::dynamic_lighting::DynamicLighting;
use three_rs::{
    plane_geometry, AmbientLight, Color, DirectionalLight, HemisphereLight, Mesh,
    MeshBasicNodeMaterial, MeshStandardNodeMaterial, ObjectRef, PerspectiveCamera, PointLight,
    Renderer, RendererParameters, Scene, SpotLight,
};

const SIZE: f64 = 48.0;

struct Stage {
    renderer: Renderer,
    scene: Scene,
    camera: PerspectiveCamera,
}

fn stage() -> Stage {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_size(SIZE * 2.0, SIZE);

    let mut camera = PerspectiveCamera::new(50.0, 2.0, 0.1, 50.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 6.0);

    let scene = Scene::new();
    // A standard plane on the left, a Phong plane on the right.
    let standard = Mesh::new(
        Rc::new(plane_geometry(4.0, 4.0, 1, 1)),
        MeshStandardNodeMaterial::standard(Color::from_hex(0xc0c0c0), 0.45, 0.2),
    );
    standard.borrow_mut().position.x = -2.2;
    scene.add(&standard);
    let mut phong = MeshBasicNodeMaterial::phong(Color::from_hex(0xa0c0e0));
    phong.shininess = 40.0;
    let phong = Mesh::new(Rc::new(plane_geometry(4.0, 4.0, 1, 1)), phong);
    phong.borrow_mut().position.x = 2.2;
    scene.add(&phong);

    Stage {
        renderer,
        scene,
        camera,
    }
}

fn point(hex: u32, intensity: f64, distance: f64, x: f64, y: f64, z: f64) -> ObjectRef {
    let light = PointLight::new(Color::from_hex(hex), intensity, distance);
    light.borrow_mut().position.set(x, y, z);
    light
}

/// The two halves of the batched types, each under WebGPU's twelve uniform
/// buffers: ambient, directional, hemisphere and point lights (nine arrays),
/// then ambient, point and spot lights (eight).
#[derive(Clone, Copy, Debug)]
enum Set {
    Sky,
    Spot,
}

const SETS: [Set; 2] = [Set::Sky, Set::Spot];

fn sun_and_sky() -> Vec<ObjectRef> {
    vec![
        AmbientLight::new(Color::from_hex(0x301008), 0.4),
        {
            let sun = DirectionalLight::new(Color::from_hex(0xfff0d0), 1.2);
            sun.borrow_mut().position.set(3.0, 4.0, 5.0);
            sun
        },
        {
            let hemi =
                HemisphereLight::new(Color::from_hex(0x6080ff), Color::from_hex(0x402010), 0.5);
            hemi.borrow_mut().position.set(0.2, 1.0, 0.4);
            hemi
        },
    ]
}

/// One light of each batched type in the set, two of some.
fn lights(scene: &Scene, set: Set) -> Vec<ObjectRef> {
    let mut lights = vec![
        AmbientLight::new(Color::from_hex(0x202830), 0.6),
        point(0xff4020, 8.0, 0.0, -2.5, 1.0, 1.2),
        point(0x20ff60, 6.0, 5.0, 2.0, -1.0, 1.0),
    ];
    match set {
        Set::Sky => lights.extend(sun_and_sky()),
        Set::Spot => lights.push({
            let spot = SpotLight::new(Color::from_hex(0xffffff), 30.0);
            {
                let mut object = spot.borrow_mut();
                object.position.set(0.0, 2.5, 3.0);
                let light = object.light_mut().unwrap();
                light.angle = 0.5;
                light.penumbra = 0.4;
                light.distance = 12.0;
                light.decay = 1.5;
            }
            spot
        }),
    }
    for light in &lights {
        scene.add(light);
    }
    lights
}

fn frame(stage: &mut Stage) -> Vec<u8> {
    stage.renderer.render(&stage.scene, &mut stage.camera);
    let (_, _, pixels) = stage.renderer.read_canvas_pixels().unwrap();
    pixels
}

/// The largest per-channel difference between two frames, and how many
/// channels differ at all.
fn difference(a: &[u8], b: &[u8]) -> (u8, usize) {
    assert_eq!(a.len(), b.len());
    a.iter().zip(b).fold((0, 0), |(max, count), (x, y)| {
        let d = x.abs_diff(*y);
        (max.max(d), count + usize::from(d > 0))
    })
}

#[test]
fn dynamic_lights_draw_what_the_built_in_lights_draw() {
    for set in SETS {
        let mut built_in = stage();
        lights(&built_in.scene, set);
        let want = frame(&mut built_in);

        let mut dynamic = stage();
        dynamic.renderer.lighting = Some(Rc::new(DynamicLighting::new()));
        lights(&dynamic.scene, set);
        let got = frame(&mut dynamic);

        // Something is lit: a frame of the clear colour would match trivially.
        let lit = want.chunks_exact(4).filter(|p| p[..3] != [0, 0, 0]).count();
        assert!(
            lit > (SIZE * SIZE) as usize,
            "{set:?}: only {lit} lit pixels"
        );

        let (max, count) = difference(&want, &got);
        assert!(
            max <= 2,
            "{set:?}: the batched loops drew a different frame: {count} channels differ, by up to {max}"
        );
    }
}

#[test]
fn a_light_more_or_less_builds_nothing() {
    let mut dynamic = stage();
    dynamic.renderer.lighting = Some(Rc::new(DynamicLighting::new()));
    lights(&dynamic.scene, Set::Sky);
    let first = frame(&mut dynamic);
    assert!(dynamic.renderer.info().build.programs_compiled > 0);

    // A warm frame builds nothing.
    let warm = frame(&mut dynamic);
    assert_eq!(dynamic.renderer.info().build.programs_compiled, 0);
    assert_eq!(first, warm);

    // A third point light: a new count, the same programs.
    let extra = point(0x4060ff, 12.0, 0.0, 0.0, 0.0, 1.5);
    dynamic.scene.add(&extra);
    let more = frame(&mut dynamic);
    let build = dynamic.renderer.info().build;
    assert_eq!(
        build.programs_compiled, 0,
        "adding a point light built programs"
    );
    assert_eq!(
        build.pipelines_built, 0,
        "adding a point light built pipelines"
    );
    let (max, _) = difference(&warm, &more);
    assert!(max > 8, "the added light changed nothing (by up to {max})");

    // Back to the two it started with: the frame it started with.
    dynamic.scene.remove(&extra);
    let back = frame(&mut dynamic);
    assert_eq!(dynamic.renderer.info().build.programs_compiled, 0);
    let (max, _) = difference(&warm, &back);
    assert!(
        max <= 1,
        "removing the light did not restore the frame (by up to {max})"
    );

    // The control: the built-in lights build a program for the same light.
    let mut built_in = stage();
    lights(&built_in.scene, Set::Sky);
    frame(&mut built_in);
    frame(&mut built_in);
    built_in
        .scene
        .add(&point(0x4060ff, 12.0, 0.0, 0.0, 0.0, 1.5));
    frame(&mut built_in);
    assert!(
        built_in.renderer.info().build.programs_compiled > 0,
        "the built-in path should rebuild for a new light"
    );
}
