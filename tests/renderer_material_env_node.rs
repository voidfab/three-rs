//! A material's own `envNode`: a node graph over PMREMs that the material
//! reads its image-based lighting from instead of the scene's environment.
//!
//! `NodeMaterial.setupEnvironment()` is `this.envNode || ( this.envMap ?
//! pmremTexture( this.envMap ) : null ) || scene environment`, and
//! `EnvironmentNode` scales a graph that is not an `envMap` by the scene's
//! `environmentIntensity`. `webgpu_materials_envmaps_bpcem` sets
//! `boxProjectedMat.envNode = pmremTexture( renderTarget.texture,
//! getParallaxCorrectNormal( reflectVector, … ) )`, a PMREM read along a
//! direction of its own; the port had only `pmrem_env`, a PMREM read along
//! the material's reflection (TRS38).

use std::rc::Rc;

use three_rs::materials::environment::EnvironmentNode;
use three_rs::nodes::tsl::vec3;
use three_rs::{
    plane_geometry, Color, Mesh, MeshStandardNodeMaterial, PerspectiveCamera, Renderer,
    RendererParameters, Scene,
};

const SIZE: f64 = 32.0;

/// A mirror facing the camera, lit only by image-based light: the scene's
/// environment is pure red, the material's own (when `own` is set) pure
/// green. The material's `envMapIntensity` is 0, so a frame that scales the
/// graph by it rather than by the scene's `environmentIntensity` is black.
fn frame(own: bool, scene_intensity: f64) -> [u8; 3] {
    let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 0.0, 1.0);
    material.env_map_intensity = 0.0;
    if own {
        material.env_node = Some(EnvironmentNode::new(|_uv, _level| vec3(0.0, 1.0, 0.0)));
    }

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.environment_node = Some(EnvironmentNode::new(|_uv, _level| vec3(1.0, 0.0, 0.0)));
    scene.environment_intensity = scene_intensity;
    scene.add(&Mesh::new(
        Rc::new(plane_geometry(4.0, 4.0, 1, 1)),
        material,
    ));
    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 10.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 3.0);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_size(SIZE, SIZE);
    renderer.render(&scene, &mut camera);
    let pixels = renderer.read_canvas_pixels().unwrap().2;
    let i = ((SIZE as usize / 2) * SIZE as usize + SIZE as usize / 2) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

/// Without an `envNode` the mirror shows the scene's red environment.
#[test]
fn without_an_env_node_the_scene_environment_lights_the_material() {
    let [r, g, b] = frame(false, 1.0);
    assert!(
        r > 200 && g < 10 && b < 10,
        "the scene's red, got {r} {g} {b}"
    );
}

/// The material's own graph wins over the scene's environment, scaled by the
/// scene's `environmentIntensity` and not by the material's `envMapIntensity`
/// (0 here).
#[test]
fn the_materials_env_node_wins_over_the_scene_environment() {
    let [r, g, b] = frame(true, 1.0);
    assert!(
        r < 10 && g > 200 && b < 10,
        "the material's green, got {r} {g} {b}"
    );

    let [r, dim, b] = frame(true, 0.25);
    assert!(
        r < 10 && b < 10 && dim > 40 && dim + 40 < g,
        "the scene's environmentIntensity of 0.25 dims the green, got {r} {dim} {b} against {g}"
    );
}
