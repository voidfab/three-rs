//! Port of `three.js/examples/webgl_loader_texture_exr.html`, calling the
//! three-rs API in the order the page's `init()` and its loader callback do.
//!
//! The page is a `webgl_*` page: three draws it with `WebGLRenderer` and has
//! no WebGPU version of it. The port draws it under WebGL's raster convention
//! (`Renderer::set_webgl_raster`, as ANGLE draws a WebGL canvas on Metal) and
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
//! `textures/memorial.exr`, Paul Debevec's Memorial Church probe as a
//! PIZ-compressed OpenEXR of `HALF` channels (`memorial.exr is NPOT`, the
//! page says: 512 x 768), decoded by `ExrLoader` into a half-float RGBA
//! `DataTexture` (bottom row first, `flipY` false, linear, no mip chain),
//! shown unlit on a plane 1.5 high at the image's own aspect, through an
//! orthographic camera two units high, under `ReinhardToneMapping` at the
//! page's exposure of 2. The page's GUI only changes that exposure. It is
//! `webgl_loader_texture_hdr` with the probe in another file format.
//!
//! # The frame
//!
//! The page has no animation loop: it renders once, from the loader's
//! callback, and again when the GUI or the window changes. Three's e2e runner
//! screenshots that frame after its render timeout. The port's loader
//! resolves synchronously, so [`init`] builds the scene and [`animate`] draws
//! it.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::cameras::OrthographicCamera;
use three_rs::loaders::ExrLoader;
use three_rs::materials::ToneMapping;
use three_rs::{
    plane_geometry, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, Renderer, RendererParameters,
    Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `const params = { exposure: 2.0 };`
pub const EXPOSURE: f64 = 2.0;

/// The film's exposure sweep, exposure units a second: the GUI slider's
/// range, `gui.add( params, 'exposure', 0, 4, 0.01 )`, in four seconds.
pub const FILM_EXPOSURE_SPEED: f64 = 1.0;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: OrthographicCamera,
    /// `params.exposure`, which the page's GUI sets.
    pub exposure: f64,
    /// Which way the film's sweep of [`App::exposure`] runs, `1` or `-1`.
    pub film_direction: f64,
}

pub fn init() -> App {
    // `renderer = new THREE.WebGLRenderer();` (no antialias), drawn under
    // WebGL's raster convention: the plane's edges fall on pixel centres,
    // and WebGL on Metal gives that tie to the bottom row.
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_webgl_raster(true);
    // ... and tone mapped and encoded per fragment, as `WebGLRenderer` draws
    // its canvas (`outputBufferType` `UnsignedByteType`).
    renderer.set_webgl_output(true);
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    // `renderer.toneMapping = THREE.ReinhardToneMapping;
    // renderer.toneMappingExposure = params.exposure;`
    renderer.tone_mapping = ToneMapping::Reinhard;
    renderer.tone_mapping_exposure = EXPOSURE;

    let scene = Scene::new();

    // `const aspect = window.innerWidth / window.innerHeight; camera = new
    // THREE.OrthographicCamera( - aspect, aspect, 1, - 1, 0, 1 );`
    let aspect = INNER_WIDTH / INNER_HEIGHT;
    let mut camera = OrthographicCamera::new(-aspect, aspect, 1.0, -1.0, 0.0, 1.0);
    camera.update_matrix_world();

    // `new EXRLoader().load( 'textures/memorial.exr', function ( texture,
    // textureData ) { … } )`, resolved synchronously: the callback's body
    // follows inline. `EXRLoader sets these default settings`: no mips,
    // `LinearFilter` both ways, which `ExrLoader::load` sets too.
    let texture = ExrLoader::new()
        .load(examples_dir().join("textures/memorial.exr"))
        .expect("memorial.exr decodes");
    let (width, height) = texture.size();

    // `const material = new THREE.MeshBasicMaterial( { map: texture } );`
    let mut material = MeshBasicNodeMaterial::new();
    material.map = Some(texture);

    // `const quad = new THREE.PlaneGeometry( 1.5 * textureData.width /
    // textureData.height, 1.5 ); scene.add( new THREE.Mesh( quad, material ) );`
    let quad = plane_geometry(1.5 * width as f64 / height as f64, 1.5, 1, 1);
    let mesh = Mesh::new(Rc::new(quad), material);
    scene.add(&mesh);

    App {
        renderer,
        scene,
        camera,
        exposure: EXPOSURE,
        film_direction: 1.0,
    }
}

/// The page's `render()`: `renderer.toneMappingExposure = params.exposure;
/// renderer.render( scene, camera );`
pub fn animate(app: &mut App) {
    app.renderer.tone_mapping_exposure = app.exposure;
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`: the frustum keeps its height of 2 and
/// widens to the new aspect.
pub fn resize(app: &mut App, width: f64, height: f64) {
    let aspect = width / height;
    let frustum_height = app.camera.top - app.camera.bottom;
    app.camera.left = -frustum_height * aspect / 2.0;
    app.camera.right = frustum_height * aspect / 2.0;
    app.camera.update_projection_matrix();

    app.renderer.set_size(width, height);
}

/// The film's step, never the graded frame: the page changes only when the
/// user moves its GUI's exposure slider, so the film sweeps `params.exposure`
/// up to the slider's 4, down to its 0 and back, at [`FILM_EXPOSURE_SPEED`].
pub fn film(app: &mut App, delta: f64) -> bool {
    app.exposure += app.film_direction * FILM_EXPOSURE_SPEED * delta;
    if app.exposure >= 4.0 {
        app.exposure = 4.0;
        app.film_direction = -1.0;
    } else if app.exposure <= 0.0 {
        app.exposure = 0.0;
        app.film_direction = 1.0;
    }
    true
}

/// The example's controls, for a host that has a pointer. `None` here:
/// the page creates none.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// The controls and the camera at once, for a host delivering pointer
/// events. `None`: the page has no controls.
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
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
        .unwrap_or_else(|| "target/webgl_loader_texture_exr.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
