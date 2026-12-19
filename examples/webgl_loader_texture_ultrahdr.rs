//! Port of `three.js/examples/webgl_loader_texture_ultrahdr.html`, calling the
//! three-rs API in the order the page's `init()` and its loader callback do.
//!
//! The page is a `webgl_*` page: three draws it with `WebGLRenderer` and has
//! no WebGPU version of it. The port draws it under WebGL's raster convention
//! (`Renderer::set_webgl_raster`, as ANGLE draws a WebGL canvas on Metal) and
//! is graded by `webgl_rung!` (`docs/grader.md`, "WebGL pages graded on
//! Metal"): against three's reference screenshot, on the Mac where three's
//! own WebGL frame passes it (`rung0/METAL-WEBGL.md`, 3 of 100000), never
//! counted in the headline.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! # What this page is
//!
//! `textures/equirectangular/spruit_sunrise_2k.hdr.jpg`, an UltraHDR JPEG
//! (an SDR JPEG with a gain map), decoded by `UltraHdrLoader` into a
//! half-float equirectangular texture that is both the scene's background and
//! its environment, reflected by a mirror-like torus knot (`metalness` 1,
//! `roughness` 0) under ACES filmic tone mapping, through a 4x multisampled
//! canvas (`antialias: true`).
//!
//! - **The background.** `WebGLBackground` draws an equirectangular
//!   background through `WebGLCubeMaps`, which converts it once to a cube
//!   render target half the image's height on a side
//!   (`WebGLCubeRenderTarget.fromEquirectangularTexture`); the port converts
//!   it the same way (`cube_render_target::from_equirectangular_texture`), as
//!   `webgl_loader_gltf_instancing` does.
//! - **The environment.** `WebGLRenderer` PMREM-filters an equirectangular
//!   `scene.environment` (`WebGLCubeUVMaps`); the port's `PmremEnvironment`
//!   is the same generator's WebGPU twin.
//!
//! # The frame
//!
//! The page starts its animation loop in `init()`, before the texture loads;
//! three's e2e runner waits for the network to go idle, so the frame it
//! grabs is the loop's first with the texture in place: `render()` has turned
//! the knot by 0.005 once and `controls.update()` (no damping) left the
//! camera at `( 0, 0, -6 )` looking at the origin. The port's loader resolves
//! synchronously, so [`init`] builds the scene and [`animate`] is that
//! `render()`.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::loaders::UltraHdrLoader;
use three_rs::materials::ToneMapping;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::objects::Background;
use three_rs::renderer::cube_render_target;
use three_rs::{
    torus_knot_geometry, Color, Mesh, MeshStandardNodeMaterial, ObjectRef, PerspectiveCamera,
    Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `params.roughness` and `params.metalness`, which the page's GUI sets.
pub const ROUGHNESS: f64 = 0.0;
pub const METALNESS: f64 = 1.0;
/// `params.exposure`.
pub const EXPOSURE: f64 = 1.0;
/// `torusMesh.rotation.y += 0.005`, once per frame while `params.autoRotate`.
pub const TURN_PER_FRAME: f64 = 0.005;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub environment: PmremEnvironment,
    pub controls: OrbitControls,
    pub torus: ObjectRef,
}

pub fn init() -> App {
    // `renderer = new THREE.WebGLRenderer( { antialias: true } );`, drawn under
    // WebGL's raster convention.
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_webgl_raster(true);
    // ... and tone mapped and encoded per fragment, as `WebGLRenderer` draws
    // its canvas (`outputBufferType` `UnsignedByteType`).
    renderer.set_webgl_output(true);
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    // `renderer.toneMapping = THREE.ACESFilmicToneMapping;
    // renderer.toneMappingExposure = params.exposure;`
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = EXPOSURE;

    let mut scene = Scene::new();

    // `torusMesh = new THREE.Mesh( new THREE.TorusKnotGeometry( 1, 0.4, 128,
    // 128, 1, 3 ), new THREE.MeshStandardMaterial( { roughness:
    // params.roughness, metalness: params.metalness } ) );`
    let material =
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), ROUGHNESS, METALNESS);
    let geometry = Rc::new(torus_knot_geometry(1.0, 0.4, 128, 128, 1.0, 3.0));
    let torus = Mesh::new(geometry, material);
    scene.add(&torus);

    // `camera = new THREE.PerspectiveCamera( 50, aspect, 1, 500 );
    // camera.position.set( 0.0, 0.0, - 6.0 );`
    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 500.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, -6.0);

    // `controls = new OrbitControls( camera, renderer.domElement );`
    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);

    // `loader = new UltraHDRLoader(); loader.setDataType( THREE.FloatType );`
    // then `loadEnvironment( '2k', 'HalfFloatType' )` sets it to half float
    // before it loads, the loader's default.
    let mut loader = UltraHdrLoader::new();
    loader
        .set_data_type(three_rs::textures::TextureType::HalfFloat)
        .expect("half float is an UltraHDR type");
    let texture = loader
        .load(examples_dir().join("textures/equirectangular/spruit_sunrise_2k.hdr.jpg"))
        .expect("spruit_sunrise_2k.hdr.jpg decodes");

    // `texture.mapping = THREE.EquirectangularReflectionMapping;
    // scene.background = texture; scene.environment = texture;`
    let background = cube_render_target::from_equirectangular_texture(&mut renderer, &texture)
        .expect("the equirectangular background converts to a cube");
    scene.background = Some(Background::CubeTexture(background));

    let mut environment = PmremEnvironment::from_equirectangular(&texture);
    environment.update(&mut renderer).unwrap();
    scene.environment = Some(environment.handle());

    App {
        renderer,
        scene,
        camera,
        environment,
        controls,
        torus,
    }
}

/// The page's `render()`: the knot turns by [`TURN_PER_FRAME`], the controls
/// update, one render.
pub fn animate(app: &mut App) {
    {
        // `torusMesh.rotation.y += 0.005`, through the setter so the quaternion follows.
        let mut torus = app.torus.borrow_mut();
        let r = torus.rotation;
        torus.set_rotation(r.x, r.y + TURN_PER_FRAME, r.z);
    }
    app.renderer.tone_mapping_exposure = EXPOSURE;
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

pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgl_loader_texture_ultrahdr.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
