//! Port of `three.js/examples/webgpu_tonemapping.html`, calling the three-rs
//! API in the same order the page's `init()` does.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! The Venice mask (`venice_mask.glb`, every mesh Draco-compressed) under a
//! low sun, lit by `venice_sunset_1k.hdr` as both the environment and a
//! blurred background, through `NeutralToneMapping` at exposure 1, the page's
//! initial GUI state.
//!
//! Differences from the page:
//!
//! * `Promise.all( [ hdrLoader.loadAsync(), gltfLoader.loadAsync() ] )` is
//!   synchronous here, so the scene is whole before the first frame, as it
//!   is when three's grader fires its one `requestAnimationFrame`.
//! * The inspector GUI (tone mapping type, exposure, background blurriness
//!   and intensity) is not ported: the example runs in the page's initial
//!   state, and each control is the renderer or scene field it sets.

use three_rs::addons::controls::OrbitControls;
use three_rs::loaders::{GltfLoader, HdrLoader};
use three_rs::materials::ToneMapping;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::objects::Background;
use three_rs::{Color, DirectionalLight, PerspectiveCamera, Renderer, RendererParameters, Scene};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// The page's inspector choices for `renderer.toneMapping`, in its order
/// (from upstream #377, erkamyaman). A host sets `renderer.tone_mapping`,
/// `renderer.tone_mapping_exposure`, `scene.background_blurriness` and
/// `scene.background_intensity` between draws, as the GUI does.
pub const TONE_MAPPING_OPTIONS: [(&str, ToneMapping); 7] = [
    ("None", ToneMapping::None),
    ("Linear", ToneMapping::Linear),
    ("Reinhard", ToneMapping::Reinhard),
    ("Cineon", ToneMapping::Cineon),
    ("ACESFilmic", ToneMapping::AcesFilmic),
    ("AgX", ToneMapping::AgX),
    ("Neutral", ToneMapping::Neutral),
];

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
    // `new THREE.WebGPURenderer( { antialias: true } )`, `toneMapping` Neutral
    // and `toneMappingExposure` 1 (`params`).
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Neutral;
    renderer.tone_mapping_exposure = 1.0;

    let mut scene = Scene::new();
    scene.background_blurriness = 0.3;

    // `new THREE.DirectionalLight( 0xfff3ee, 3 )`: the sun, low on the horizon.
    let light = DirectionalLight::new(Color::from_hex(0xfff3ee), 3.0);
    light.borrow_mut().position.set(1.0, 0.05, 0.7);
    scene.add(&light);

    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 0.01, 10.0);
    camera.node.borrow_mut().position.set(-0.02, 0.03, 0.05);

    let mut controls = OrbitControls::new(&mut camera);
    // The canvas the example renders at, standing in for the element's
    // `clientWidth` / `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.enable_pan = false;
    controls.enable_damping = true;
    controls.min_distance = 0.03;
    controls.max_distance = 0.2;
    controls.target.set(0.0, 0.03, 0.0);
    controls.update(&mut camera, None);

    // `hdrLoader.loadAsync( 'venice_sunset_1k.hdr' )` and
    // `gltfLoader.loadAsync( 'venice_mask.glb' )`; the loader decodes
    // `KHR_draco_mesh_compression` itself (the page's `DRACOLoader`).
    let texture = HdrLoader::new()
        .load(examples_dir().join("textures/equirectangular/venice_sunset_1k.hdr"))
        .expect("venice_sunset_1k.hdr");
    let gltf = GltfLoader::load(examples_dir().join("models/gltf/venice_mask.glb"))
        .expect("venice_mask.glb");

    // `texture.mapping = THREE.EquirectangularReflectionMapping;
    // scene.background = texture; scene.environment = texture;` — with a
    // non-zero `backgroundBlurriness` the skybox is a cubeUV read of the same
    // PMREM the environment is.
    let mut environment = PmremEnvironment::from_equirectangular(&texture);
    environment.update(&mut renderer).unwrap();
    scene.background = Some(Background::Pmrem(environment.handle()));
    scene.environment = Some(environment.handle());

    scene.add(&gltf.scene);

    App {
        renderer,
        scene,
        camera,
        environment,
        controls,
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
        .unwrap_or_else(|| "target/webgpu_tonemapping.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
