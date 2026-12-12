//! Port of `three.js/examples/webgpu_reflection_roughness.html`, calling the
//! three-rs API in the same order the page's `init()` does.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. Nothing on the page draws from
//! `Math.random()`.
//!
//! # What this page is
//!
//! A uv-grid box over a 50-wide metal floor that is a rough mirror: the floor
//! carries a `reflector( { resolutionScale: 0.5, bounces: false,
//! generateMipmaps: true } )`, so the reflection is rendered at half the
//! canvas into a half-float target **with a full mip chain**, and the floor's
//! `colorNode` reads it through `textureBicubic( reflection, roughness * 0.9
//! )` — a B-spline filter at `lod = strength * maxMipLevel( reflection )`,
//! where `strength` is a Perlin noise (`rgb-256x256.png` at ten repeats,
//! scrolling with `time`) — so the reflection is sharp in some patches and
//! blurred through seven-odd mips in others. The floor's opacity falls off
//! with distance (`rangeFogFactor( 7, 25 ).oneMinus()`, the material is
//! transparent) so the far edge melts into `spruit_sunrise_2k.hdr.jpg`, the
//! UltraHDR equirectangular map that is both the background and the
//! environment. `NeutralToneMapping` at exposure 1.5; `OrbitControls` turns
//! slowly the other way round (`autoRotateSpeed -0.1`).
//!
//! # The two pieces this page is the evidence for
//!
//! - **The reflector's mips** (`generateMipmaps: true`): `getRenderTarget()`
//!   sets the target's `minFilter` to `LinearMipMapLinearFilter` and its
//!   `generateMipmaps`, and the backend's `finishRender()` rebuilds the chain
//!   after every reflection render.
//! - **`textureBicubic` over the reflection**: `maxMipLevel` is read off the
//!   reflector's texture, `log2( 400 )`, and the eight taps read the levels
//!   below and above `lod` through the reflector's `uvNode`
//!   (`screenUV.flipX()`).

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::box_geometry;
use three_rs::loaders::UltraHdrLoader;
use three_rs::materials::ToneMapping;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::reflector_node::{reflector, ReflectorParameters};
use three_rs::nodes::tsl::{
    float, range_fog_factor, texture_bicubic, texture_uv, time, uv, vec2_join, vec4_join,
};
use three_rs::objects::Background;
use three_rs::renderer::cube_render_target;
use three_rs::textures::Wrapping;
use three_rs::{
    Color, ColorSpace, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, Renderer,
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
}

pub fn init() -> App {
    // `new THREE.PerspectiveCamera( 50, window.innerWidth /
    // window.innerHeight, 0.25, 30 )`, `camera.position.set( - 4, 1, 4 )`.
    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.25, 30.0);
    camera.node.borrow_mut().position.set(-4.0, 1.0, 4.0);

    let mut scene = Scene::new();

    // The renderer is built at the end of the page's `init()`; it is first
    // here because the two environment conversions below take it.
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // `new UltraHDRLoader().load( 'textures/equirectangular/spruit_sunrise_2k.hdr.jpg',
    // … )`, synchronous here: `EquirectangularReflectionMapping`, then
    // `scene.background = texture` (converted to a cube once, the sharp
    // skybox) and `scene.environment = texture` (PMREM-filtered).
    let hdr = UltraHdrLoader::new()
        .load(examples_dir().join("textures/equirectangular/spruit_sunrise_2k.hdr.jpg"))
        .expect("spruit_sunrise_2k.hdr.jpg");
    let background = cube_render_target::from_equirectangular_texture(&mut renderer, &hdr)
        .expect("the equirectangular background converts to a cube");
    scene.background = Some(Background::CubeTexture(background));
    let mut environment = PmremEnvironment::from_equirectangular(&hdr);
    environment.update(&mut renderer).unwrap();
    scene.environment = Some(environment.handle());

    // textures

    let texture_loader = TextureLoader::new();

    let uv_map = texture_loader
        .load(examples_dir().join("textures/uv_grid_directx.jpg"))
        .expect("uv_grid_directx.jpg");
    uv_map.set_color_space(ColorSpace::Srgb);

    let perlin_map = texture_loader
        .load(examples_dir().join("textures/noises/perlin/rgb-256x256.png"))
        .expect("rgb-256x256.png");
    perlin_map.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
    perlin_map.set_color_space(ColorSpace::Srgb);

    // uv box for debugging

    let mut box_material = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    box_material.map = Some(uv_map.clone());
    box_material.roughness_map = Some(uv_map.clone());
    box_material.emissive_map = Some(uv_map);
    box_material.emissive = Color::from_hex(0xffffff);
    let mesh = Mesh::new(Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1)), box_material);
    {
        let mut object = mesh.borrow_mut();
        object.position.set(0.0, 1.25, 0.0);
        object.scale.set_scalar(2.0);
    }
    scene.add(&mesh);

    // reflection

    // "0.5 is half of the rendering view"
    let mut parameters = ReflectorParameters::default();
    parameters.resolution_scale = 0.5;
    parameters.bounces = false;
    parameters.generate_mipmaps = true;
    let reflection = reflector(parameters);
    reflection
        .target()
        .borrow_mut()
        .rotate_x(-std::f64::consts::FRAC_PI_2);
    scene.add(&reflection.target());

    let animated_uv = uv()
        .mul(10.0)
        .add(vec2_join(vec![time().mul(0.1), float(0.0)]));
    let roughness = texture_uv(&perlin_map, animated_uv).x().mul(2.0).saturate();

    let mut floor_material = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    floor_material.transparent = true;
    floor_material.metalness = 1.0;
    floor_material.roughness_node = Some(roughness.mul(0.2));
    floor_material.color_node = Some({
        // blur reflection using textureBicubic()
        let dirty_reflection = texture_bicubic(
            &reflection.texture(),
            reflection.uv_node.clone(),
            roughness.mul(0.9),
        );

        // falloff opacity by distance like an opacity-fog
        let opacity = range_fog_factor(7.0, 25.0).one_minus();

        vec4_join(vec![dirty_reflection.xyz(), opacity])
    });

    let floor = Mesh::new(
        Rc::new(box_geometry(50.0, 0.001, 50.0, 1, 1, 1)),
        floor_material,
    );
    floor.borrow_mut().position.set(0.0, 0.0, 0.0);
    scene.add(&floor);

    // renderer

    renderer.tone_mapping = ToneMapping::Neutral;
    renderer.tone_mapping_exposure = 1.5;

    let mut controls = OrbitControls::new(&mut camera);
    // The canvas the example renders at, standing in for the element's
    // `clientWidth` / `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 1.0;
    controls.max_distance = 10.0;
    controls.max_polar_angle = std::f64::consts::FRAC_PI_2;
    controls.auto_rotate = true;
    controls.auto_rotate_speed = -0.1;
    controls.target.set(0.0, 0.75, 0.0);
    controls.update(&mut camera, None);

    App {
        renderer,
        scene,
        camera,
        environment,
        controls,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.controls.update(&mut app.camera, None);

    app.environment.update(&mut app.renderer).unwrap();
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
///
/// The rung harness never calls this — the graded frame is always
/// 800 x 500 — but the viewer and the browser shell do, so the example
/// owns its own reaction to a resized canvas instead of the host
/// guessing at one.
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
/// event handlers needs: the JS holds the camera as `this.object` and Rust
/// cannot, so `pointer_move` and the rest take it as an argument.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    // Pin both clocks to zero, as three.js' `test/e2e/deterministic-injection.js`
    // does to the page, so that the frame this writes is the frame the rung
    // grades no matter how long `init()` took.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_reflection_roughness.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
