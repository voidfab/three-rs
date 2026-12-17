//! Port of `three.js/examples/webgpu_parallax_uv.html`, calling the three-rs
//! API in the same order the page's `init()` does.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! A disc of ice: the top layer's colour blended (`blendOverlay`) over a
//! second ice texture read at `parallaxUV()`, offset along the view
//! direction in tangent space by a displacement map, so the lower layer
//! appears to sit under the surface. Roughness and a normal map come from the
//! same set (ambientCG's Ice002), lit by `752-hdri-skies-com_1k.hdr` as the
//! environment and a 0.4-blurred background, through `ReinhardToneMapping`
//! at exposure 6.
//!
//! The camera auto-rotates: the page calls `controls.update()` with no delta,
//! once in `init()` and once per frame, and `autoRotateSpeed = -1` turns it
//! by `2π / 60 / 60 * -1` per call, so the graded frame is the camera after
//! those two updates.
//!
//! Differences from the page: the loads are synchronous (the page awaits
//! each before building the scene, so its first frame is whole too), and the
//! inspector GUI is not ported (background blurriness, parallax scale and UV
//! scale; the last two are the settable uniforms [`App::parallax_scale`] and
//! [`App::scale_uv`] hold, written between frames as the sliders would).

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::circle_geometry;
use three_rs::loaders::HdrLoader;
use three_rs::materials::ToneMapping;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    blend_overlay, normal_map, parallax_uv, texture_uv, uniform_settable, uv,
};
use three_rs::nodes::Type;
use three_rs::objects::Background;
use three_rs::textures::{Texture, Wrapping};
use three_rs::{
    Color, ColorSpace, Mesh, MeshStandardNodeMaterial, PerspectiveCamera, Renderer,
    RendererParameters, Scene, TextureLoader,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub environment: PmremEnvironment,
    /// The page's `controls`.
    pub controls: OrbitControls,
    /// `uniform( 3 )`, the page's `scaleUV`: `scale_uv.set( vec![ v ] )` is
    /// the slider's `scaleUV.value = v`.
    pub scale_uv: SettableValue,
    /// `uniform( 0.5 )`, the page's `parallaxScale`.
    pub parallax_scale: SettableValue,
}

/// `loader.loadAsync( path )` with `RepeatWrapping` on both axes and the
/// colour space the page gives it.
fn ice(loader: &TextureLoader, name: &str, color_space: ColorSpace) -> Texture {
    let texture = loader
        .load(examples_dir().join("textures/ambientcg").join(name))
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    texture.set_color_space(color_space);
    texture.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
    texture
}

pub fn init() -> App {
    let mut scene = Scene::new();

    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(15.0, 7.0, 15.0);

    // The renderer comes last on the page; the PMREM below needs it, so it
    // is first here, as in the other loader examples.
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Reinhard;
    renderer.tone_mapping_exposure = 6.0;

    // environment

    let environment_texture = HdrLoader::new()
        .load(examples_dir().join("textures/equirectangular/752-hdri-skies-com_1k.hdr"))
        .expect("752-hdri-skies-com_1k.hdr");
    let mut environment = PmremEnvironment::from_equirectangular(&environment_texture);
    environment.update(&mut renderer).unwrap();
    scene.environment = Some(environment.handle());
    // `scene.background = environmentTexture` blurred by 0.4: a cubeUV read
    // of the same PMREM.
    scene.background = Some(Background::Pmrem(environment.handle()));
    scene.background_blurriness = 0.4;

    // textures

    let loader = TextureLoader::new();
    let top_texture = ice(&loader, "Ice002_1K-JPG_Color.jpg", ColorSpace::Srgb);
    let roughness_texture = ice(
        &loader,
        "Ice002_1K-JPG_Roughness.jpg",
        ColorSpace::NoColorSpace,
    );
    let normal_texture = ice(
        &loader,
        "Ice002_1K-JPG_NormalGL.jpg",
        ColorSpace::NoColorSpace,
    );
    let displace_texture = ice(
        &loader,
        "Ice002_1K-JPG_Displacement.jpg",
        ColorSpace::NoColorSpace,
    );
    let bottom_texture = ice(&loader, "Ice003_1K-JPG_Color.jpg", ColorSpace::Srgb);

    // parallax effect

    let (scale_uv_node, scale_uv) = uniform_settable(Type::F32, vec![3.0]);
    let scaled_uv = uv().mul(scale_uv_node);

    let (parallax_scale_node, parallax_scale) = uniform_settable(Type::F32, vec![0.5]);
    let offset_uv = texture_uv(&displace_texture, scaled_uv.clone()).mul(parallax_scale_node);

    let parallax_uv_offset = parallax_uv(scaled_uv.clone(), offset_uv);
    let parallax_result = texture_uv(&bottom_texture, parallax_uv_offset);

    let ice_node = blend_overlay(texture_uv(&top_texture, scaled_uv.clone()), parallax_result);

    // material

    let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    material.color_node = Some(ice_node.mul(5.0));
    material.roughness_node = Some(texture_uv(&roughness_texture, scaled_uv.clone()));
    material.normal_node = Some(normal_map(texture_uv(&normal_texture, scaled_uv)));
    material.metalness = 0.0;

    let ground = Mesh::new(Rc::new(circle_geometry(25.0, 64)), material);
    ground.borrow_mut().rotate_x(-PI / 2.0);
    scene.add(&ground);

    // controls

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, 0.0, 0.0);
    controls.max_distance = 40.0;
    controls.min_distance = 10.0;
    controls.auto_rotate = true;
    controls.auto_rotate_speed = -1.0;
    controls.update(&mut camera, None);

    App {
        renderer,
        scene,
        camera,
        environment,
        controls,
        scale_uv,
        parallax_scale,
    }
}

/// The page's `animate()`: `controls.update()`, one render.
pub fn animate(app: &mut App) {
    app.controls.update(&mut app.camera, None);

    app.environment.update(&mut app.renderer).unwrap();
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();

    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, which every one of the controls'
/// event handlers needs.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_parallax_uv.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
