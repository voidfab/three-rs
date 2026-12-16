//! Port of `three.js/examples/webgpu_gaussian_splat.html`, calling the
//! three-rs API in the same order the page's `init()`, `loadSplatSource()`
//! and `fitCameraToSplats()` do, for the page's default source, the lion.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! # What this page is
//!
//! 195 099 Gaussian splats from `models/spz/lion.v3.spz` (SPZ v3, gzip,
//! spherical harmonics of degree 2), drawn as instanced screen-space
//! ellipses by [`GaussianSplat`]: a [`CountingSort`] kernel orders them back
//! to front once (`autoSort: false`, and the page calls `updateSort()` each
//! frame, which sorts again only when the view turns), a compute pass adds
//! each splat's view-dependent harmonics, and the vertex stage projects each
//! covariance to the ellipse it draws.
//!
//! Three things are easy to lose:
//!
//! * **`ColorManagement.workingColorSpace = SRGBColorSpace`.** The page
//!   works in sRGB, so its output space is its working space: three's
//!   `needsFrameBufferTarget` is false and the splats' bytes go to the
//!   canvas as the shader writes them, with no colour transform. The port's
//!   working space is linear sRGB and fixed, so the page sets the output
//!   space to the working one (`set_output_color_space( LinearSrgb )`, as
//!   `webgpu_tsl_interoperability` does), which draws into the canvas with
//!   no transform too; and the background's `0x07080f`, stored as given in
//!   an sRGB working space, is stored as given here (`set_hex` with the
//!   working space named, no conversion).
//! * **The camera is fitted, not placed.** `camera.position.set( 0, 0.35,
//!   3.2 )` is thrown away: `fitCameraToSplats()` puts the camera along the
//!   source's `cameraPosition` direction at `1.15 * radius / sin( fov / 2 )`
//!   from the centre of the splat geometry's own bounding sphere (positions
//!   only), turned by the source's rotation, and resets `near` and `far`.
//! * **`onBeforeRender` is called by hand.** The port's objects have no
//!   hook, so `animate()` runs what three's `onBeforeRender` would before
//!   the render: the harmonics pass (and no sort, `autoSort` being false).
//!
//! Not ported: the inspector's source picker (the graded frame is the lion,
//! its default), the click-to-mark raycast and its red hit marker (hidden
//! until a click), and the licence line, which is HTML outside the canvas.
//!
//! # The model
//!
//! "Lion" by Renaud (<https://superspl.at/user?id=rohls>), via superspl.at
//! (<https://superspl.at/scene/56155c3f>), licensed CC BY 4.0
//! (<http://creativecommons.org/licenses/by/4.0/>), read from the three.js
//! checkout and not redistributed by this crate.
//!
//! [`CountingSort`]: three_rs::addons::counting_sort::CountingSort

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::objects::GaussianSplat;
use three_rs::loaders::SpzLoader;
use three_rs::math::{Color, ColorSpace, Sphere, Vector3};
use three_rs::objects::Background;
use three_rs::{PerspectiveCamera, Renderer, RendererParameters, Scene};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

/// The page's `sources.lion`, the fields the graded frame reads.
struct Source {
    url: &'static str,
    /// `rotation: new THREE.Euler( Math.PI, 0, 0 )`.
    rotation: [f64; 3],
    /// `cameraPosition`: only its direction is kept.
    camera_position: Vector3,
}

const LION: Source = Source {
    url: "models/spz/lion.v3.spz",
    rotation: [std::f64::consts::PI, 0.0, 0.0],
    camera_position: Vector3::new(0.0, 0.2, 1.0),
};

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    /// The page's `controls`.
    pub controls: OrbitControls,
    /// The page's `splats`.
    pub splats: GaussianSplat,
}

/// `getWorldBoundingSphere( mesh )`: the splat geometry's own bounding
/// sphere (computed by `GaussianSplat`'s constructor from the positions
/// alone) in world space.
fn world_bounding_sphere(splats: &GaussianSplat) -> Sphere {
    splats.update_world_matrix(true, false);
    let bounds = splats
        .splat_geometry
        .compute_bounding_sphere()
        .expect("the splat geometry has positions");
    let mut sphere = Sphere::new(bounds.center, bounds.radius);
    sphere.apply_matrix4(&splats.borrow().matrix_world);
    sphere
}

/// `fitCameraToSplats( mesh, source )`, transcribed. The source sets no
/// `minDistance`, `maxDistance` or `cameraTarget`.
fn fit_camera_to_splats(
    camera: &mut PerspectiveCamera,
    controls: &mut OrbitControls,
    splats: &GaussianSplat,
    source: &Source,
) {
    let sphere = world_bounding_sphere(splats);
    let radius = sphere.radius.max(0.01);
    let distance = radius / (camera.fov.to_radians() * 0.5).sin();

    controls.min_distance = radius * 1.1;
    controls.max_distance = radius * 8.0;
    // `controls.target.copy( sphere.center ).add( source.cameraTarget ||
    // zeroVector )`.
    controls.target = sphere.center;
    // `camera.position.copy( source.cameraPosition ).normalize()
    // .multiplyScalar( distance * 1.15 ).add( sphere.center )`.
    let mut position = source.camera_position;
    position
        .normalize()
        .multiply_scalar(distance * 1.15)
        .add(&sphere.center);
    camera.node.borrow_mut().position = position;
    camera.near = (distance / 1000.0).max(0.001);
    camera.far = (distance * 10.0).max(10.0);

    camera.update_projection_matrix();
    controls.update(camera, None);
}

pub fn init() -> App {
    // `new THREE.PerspectiveCamera( 50, window.innerWidth / window.innerHeight,
    // 0.01, 100 )`, then `camera.position.set( 0, 0.35, 3.2 )`.
    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.01, 100.0);
    camera.node.borrow_mut().position.set(0.0, 0.35, 3.2);

    let mut scene = Scene::new();
    // `scene.background = new THREE.Color( 0x07080f )` in an sRGB working
    // space: the components as given (module docs).
    let mut background = Color::new(0.0, 0.0, 0.0);
    background.set_hex(0x07080f, ColorSpace::LinearSrgb);
    scene.background = Some(Background::Color(background));

    // `renderer = new THREE.WebGPURenderer()`.
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    // The sRGB working space's output (module docs).
    renderer.set_output_color_space(ColorSpace::LinearSrgb);

    // `controls = new OrbitControls( camera, renderer.domElement )`.
    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.enable_damping = true;
    controls.min_distance = 1.2;
    controls.max_distance = 8.0;
    controls.target.set(0.0, 0.0, 0.0);
    controls.update(&mut camera, None);

    // `loadSplatSource( 'lion' )`: `new SPZLoader().loadAsync( url )`, then
    // `new GaussianSplat( splatData, { autoSort: false } )`.
    let source = &LION;
    let geometry = SpzLoader::new()
        .load(examples_dir().join(source.url))
        .expect("lion.v3.spz");
    let splats =
        GaussianSplat::new(Rc::new(geometry), false).expect("the lion is a splat geometry");
    // `splatRoot.rotation.copy( source.rotation )`.
    {
        let [x, y, z] = source.rotation;
        splats.borrow_mut().set_rotation(x, y, z);
    }
    scene.add(&splats);

    fit_camera_to_splats(&mut camera, &mut controls, &splats, source);

    App {
        renderer,
        scene,
        camera,
        controls,
        splats,
    }
}

/// The page's `animate()`: `controls.update()`, `splats.updateSort()`, and
/// the render, with what three's `onBeforeRender` would run first (module
/// docs).
pub fn animate(app: &mut App) {
    app.controls.update(&mut app.camera, None);
    app.camera.update_matrix_world();

    app.splats
        .update_sort(&mut app.renderer, &app.camera)
        .expect("the sort dispatches");
    // `onBeforeRender`: the harmonics; `autoSort` is false.
    app.splats
        .before_render(&mut app.renderer, &app.camera)
        .expect("the harmonics dispatch");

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

/// The controls and the camera at once (`webgpu_loader_gltf` says why).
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
        .unwrap_or_else(|| "target/webgpu_gaussian_splat.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
