//! Port of `three.js/examples/webgpu_loader_gltf_dispersion.html`, calling the
//! three-rs API in the same order the page's `init()` does.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. Nothing on the page draws from
//! `Math.random()`.
//!
//! # What this page is
//!
//! Khronos' `DispersionTest.glb`: a row of glass prisms over a striped card,
//! each prism `KHR_materials_transmission` and `_volume` with a different
//! `KHR_materials_dispersion`. Dispersion splits the refracted read of the
//! frame behind the glass into three: the red, green and blue channels are
//! each read along the ray `getVolumeTransmissionRay` bends by their own IOR,
//! `ior - ( ior - 1 ) * dispersion * 0.025`, `ior` and the same plus, so the
//! card's stripes come apart into colour fringes behind the prisms with the
//! most dispersion (`getIBLVolumeRefraction`'s `Loop`).
//!
//! `pedestrian_overpass_1k.hdr` is both the environment (PMREM-filtered) and
//! the background, blurred by 0.5 (a cubeUV read of the same PMREM), under
//! `ReinhardToneMapping` at exposure 1. `OrbitControls` is built after the
//! model and only its `update()` turns the camera at `( 0.1, 0.05, 0.15 )` to
//! look at the origin.

use three_rs::addons::controls::OrbitControls;
use three_rs::loaders::{GltfLoader, HdrLoader};
use three_rs::materials::ToneMapping;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::objects::Background;
use three_rs::{PerspectiveCamera, Renderer, RendererParameters, Scene};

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
    // `new THREE.PerspectiveCamera( 45, window.innerWidth /
    // window.innerHeight, 0.01, 5 )`, `camera.position.set( 0.1, 0.05, 0.15 )`.
    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 0.01, 5.0);
    camera.node.borrow_mut().position.set(0.1, 0.05, 0.15);

    // `new THREE.WebGPURenderer( { antialias: true } )`,
    // `ReinhardToneMapping` at exposure 1.
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Reinhard;
    renderer.tone_mapping_exposure = 1.0;

    // `await new HDRLoader().setPath( 'textures/equirectangular/' ).loadAsync(
    // 'pedestrian_overpass_1k.hdr' )`, `EquirectangularReflectionMapping`.
    let hdr_texture = HdrLoader::new()
        .load(examples_dir().join("textures/equirectangular/pedestrian_overpass_1k.hdr"))
        .expect("pedestrian_overpass_1k.hdr");

    // The page builds a second `new THREE.Scene()` here, and that is the one
    // it renders: `backgroundBlurriness = 0.5`, `environment` and
    // `background` both the HDR. A blurred equirectangular background is a
    // cubeUV read of the environment's PMREM.
    let mut scene = Scene::new();
    let mut environment = PmremEnvironment::from_equirectangular(&hdr_texture);
    environment.update(&mut renderer).unwrap();
    scene.background_blurriness = 0.5;
    scene.environment = Some(environment.handle());
    scene.background = Some(Background::Pmrem(environment.handle()));

    // `await loader.loadAsync( 'models/gltf/DispersionTest.glb' )`.
    let gltf = GltfLoader::load(examples_dir().join("models/gltf/DispersionTest.glb"))
        .expect("DispersionTest.glb");
    scene.add(&gltf.scene);

    let mut controls = OrbitControls::new(&mut camera);
    // The canvas the example renders at, standing in for the element's
    // `clientWidth` / `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 0.1;
    controls.max_distance = 10.0;
    controls.target.set(0.0, 0.0, 0.0);
    controls.update(&mut camera, None);

    App {
        renderer,
        scene,
        camera,
        environment,
        controls,
    }
}

/// The page's `render()`: one render, nothing animated.
pub fn animate(app: &mut App) {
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
        .unwrap_or_else(|| "target/webgpu_loader_gltf_dispersion.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
