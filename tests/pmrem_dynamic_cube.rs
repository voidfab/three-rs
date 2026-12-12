//! A PMREM of a cube a `CubeCamera` renders into follows every render
//! (`webgpu_cubemap_dynamic`, TRS3).
//!
//! `CubeCamera.update()` ends with `renderTarget.texture.needsPMREMUpdate =
//! true`, which moves the texture's `pmremVersion`, and `PMREMNode.updateBefore()`
//! regenerates its PMREM whenever that version is not the one it last built
//! from. So the environment a material reads off a dynamic cube is this
//! frame's, not the first frame's.
//!
//! The oracle is a scene that is nothing but its background colour: the
//! PMREM's level 0 is then that colour everywhere. Red first, then green;
//! the second update must read green.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::objects::Background;
use three_rs::{
    Color, CubeCamera, CubeRenderTarget, Renderer, RendererParameters, Scene, TextureType,
};

/// The mean rgb of face 0, level 0 of the PMREM.
fn mean_rgb(renderer: &mut Renderer, environment: &PmremEnvironment) -> [f32; 3] {
    let (width, height, pixels) = renderer
        .read_cube_pixels_rgba16f(environment.texture(), 0, 0)
        .expect("the PMREM is a half-float cube");
    let count = (width * height) as f32;
    let mut sum = [0.0f32; 3];
    for texel in pixels.chunks_exact(4) {
        for (channel, value) in sum.iter_mut().zip(texel) {
            *channel += value;
        }
    }
    sum.map(|channel| channel / count)
}

#[test]
fn the_pmrem_of_a_cube_camera_target_follows_each_update() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::new(1.0, 0.0, 0.0)));

    let target = CubeRenderTarget::new(64, TextureType::HalfFloat).unwrap();
    let mut cube_camera = CubeCamera::new(0.1, 10.0, target);
    let mut environment = PmremEnvironment::new(&cube_camera.render_target.texture);

    let version = cube_camera.render_target.texture.pmrem_version();
    cube_camera.update(&mut renderer, &mut scene);
    assert_eq!(
        cube_camera.render_target.texture.pmrem_version(),
        version + 1,
        "CubeCamera.update() sets needsPMREMUpdate"
    );
    environment.update(&mut renderer).unwrap();
    let red = mean_rgb(&mut renderer, &environment);
    assert!(
        red[0] > 0.9 && red[1] < 0.05,
        "the first PMREM is the red background: {red:?}"
    );

    scene.background = Some(Background::Color(Color::new(0.0, 1.0, 0.0)));
    cube_camera.update(&mut renderer, &mut scene);
    environment.update(&mut renderer).unwrap();
    let green = mean_rgb(&mut renderer, &environment);
    assert!(
        green[1] > 0.9 && green[0] < 0.05,
        "the second PMREM is the green background, not the first frame's red: {green:?}"
    );

    // Nothing rendered in between: the PMREM is not rebuilt.
    environment.update(&mut renderer).unwrap();
    assert_eq!(mean_rgb(&mut renderer, &environment), green);
}
