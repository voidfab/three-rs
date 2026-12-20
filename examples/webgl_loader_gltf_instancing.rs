//! Port of `three.js/examples/webgl_loader_gltf_instancing.html`, calling the
//! three-rs API in the order the page's `init()` and its two nested loader
//! callbacks do.
//!
//! The page is a `webgl_*` page: three draws it with `WebGLRenderer`, and has
//! no WebGPU version of it. The port draws it the one way it draws anything
//! (scene graph, node materials, WGSL from the `NodeBuilder` port, wgpu), and
//! is graded by `webgl_rung!` (`docs/grader.md`, "WebGL pages graded on
//! Metal"): against three's reference screenshot, on the Mac where three's
//! own WebGL frame passes it (`rung0/METAL-WEBGL.md`), never counted in the
//! headline.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! # What this page is
//!
//! `DamagedHelmetGpuInstancing.gltf`: the DamagedHelmet mesh, materials and
//! maps (`../glTF/`), on one node whose `EXT_mesh_gpu_instancing` places 64
//! copies on an 8 x 8 grid (TRANSLATION, ROTATION, SCALE accessors), so
//! `GLTFLoader` builds one `InstancedMesh` of 64 instances. One UltraHDR
//! equirectangular map is both the background (converted to a 512² cube, as
//! `WebGLCubeMaps` and the port's `CubeMapNode` both do) and the environment
//! (PMREM-filtered), under `ACESFilmicToneMapping` at exposure 1.
//!
//! # The frame
//!
//! The page has no animation loop: it calls `render()` once from `init()`
//! (an empty scene, nothing loaded yet), again when the HDR map lands, and
//! again when the model lands. Three's e2e runner waits for the network to
//! go idle, then its render timeout, and screenshots what the page drew last:
//! the helmets over the sky. The port's loaders resolve synchronously, so
//! [`init`] builds that final scene and [`animate`] draws it.
//!
//! The page's `OrbitControls` only `update()` once in `init()` (a `lookAt` at
//! `( 0, 0.25, 0 )`) and redraw on a user's drag; a film orbits through them.

use three_rs::addons::controls::OrbitControls;
use three_rs::loaders::{GltfLoader, UltraHdrLoader};
use three_rs::materials::ToneMapping;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::objects::Background;
use three_rs::renderer::cube_render_target;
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
    /// `gltf.scene`, the one node and its `InstancedMesh`.
    pub model: three_rs::ObjectRef,
}

pub fn init() -> App {
    // `camera = new THREE.PerspectiveCamera( 45, window.innerWidth /
    // window.innerHeight, 0.25, 20 ); camera.position.set( - 0.90, 0.41,
    // - 0.89 );`
    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 0.25, 20.0);
    camera.node.borrow_mut().position.set(-0.90, 0.41, -0.89);

    let mut scene = Scene::new();

    // `renderer = new THREE.WebGLRenderer( { antialias: true } )`, built after
    // the loader call in the page; first here, since the two environment
    // conversions below take it.
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    // A `webgl_*` page: drawn under WebGL's raster convention.
    renderer.set_webgl_raster(true);
    // ... and tone mapped and encoded per fragment, as `WebGLRenderer` draws
    // its canvas (`outputBufferType` `UnsignedByteType`), so the antialiased
    // helmets resolve tone-mapped samples (TRS58).
    renderer.set_webgl_output(true);
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    // `renderer.toneMapping = THREE.ACESFilmicToneMapping;
    // renderer.toneMappingExposure = 1;`
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = 1.0;

    // `new UltraHDRLoader().setPath( 'textures/equirectangular/' ).load(
    // 'royal_esplanade_2k.hdr.jpg', … )`, resolved synchronously: the
    // callback's body follows inline.
    let texture = UltraHdrLoader::new()
        .load(examples_dir().join("textures/equirectangular/royal_esplanade_2k.hdr.jpg"))
        .unwrap();

    // `texture.mapping = THREE.EquirectangularReflectionMapping;
    // scene.background = texture;`: the 2048×1024 map as a 512² cube.
    let background = cube_render_target::from_equirectangular_texture(&mut renderer, &texture)
        .expect("the equirectangular background converts to a cube");
    scene.background = Some(Background::CubeTexture(background));

    // `scene.environment = texture;`, PMREM-filtered.
    let mut environment = PmremEnvironment::from_equirectangular(&texture);
    environment.update(&mut renderer).unwrap();
    scene.environment = Some(environment.handle());

    // `new GLTFLoader().setPath( 'models/gltf/DamagedHelmet/glTF-instancing/'
    // ).load( 'DamagedHelmetGpuInstancing.gltf', … )`, then
    // `scene.add( gltf.scene )`.
    let gltf = GltfLoader::load(
        examples_dir()
            .join("models/gltf/DamagedHelmet/glTF-instancing/DamagedHelmetGpuInstancing.gltf"),
    )
    .expect("DamagedHelmetGpuInstancing.gltf loads");
    scene.add(&gltf.scene);

    // `const controls = new OrbitControls( camera, renderer.domElement );
    // controls.minDistance = 0.2; controls.maxDistance = 10;
    // controls.target.set( 0, 0.25, 0 ); controls.update();`
    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 0.2;
    controls.max_distance = 10.0;
    controls.target.set(0.0, 0.25, 0.0);
    controls.update(&mut camera, None);

    App {
        renderer,
        scene,
        camera,
        environment,
        controls,
        model: gltf.scene,
    }
}

/// The page's `render()`: `renderer.render( scene, camera )`, the last of
/// the three calls the page makes (module docs).
pub fn animate(app: &mut App) {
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
        .unwrap_or_else(|| "target/webgl_loader_gltf_instancing.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
