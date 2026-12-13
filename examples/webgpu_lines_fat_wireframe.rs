//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_lines_fat_wireframe.html`, calling the
//! three-rs API in the same order the page's `init()` / `onWindowResize()` /
//! `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. `insetWidth` and `insetHeight` are
//! `innerHeight / 4`, 125 each.
//!
//! An icosahedron of radius 20 and detail 1 drawn as a fat wireframe:
//! `WireframeGeometry2` takes its 120 unique edges (core `WireframeGeometry`,
//! then `LineSegmentsGeometry.fromWireframeGeometry()`), and the WebGPU
//! `Wireframe` draws each as one instance of the fat-line quad, 5 screen
//! pixels wide in `0x4080ff`, with `Line2NodeMaterial`'s default alpha to
//! coverage. Then the inset, as in `webgpu_lines_fat`: the scene again into a
//! 125 x 125 scissor box 20 pixels from the top left, after `clearDepth()`,
//! over a `0x222222` background node.
//!
//! The page also builds a `LineSegments` of the same `WireframeGeometry` with
//! a `LineBasicMaterial`, which its GUI switches to; it is invisible on the
//! graded frame and here only because the render list walks it.
//! `wireframe1.computeLineDistances()` and the dashed material are left out
//! (nothing visible reads them), and so are the GUI and the inspector.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::lines::{Wireframe, WireframeGeometry2};
use three_rs::geometries::{icosahedron_geometry, wireframe_geometry};
use three_rs::{
    Background, Color, Line2NodeMaterial, LineBasicNodeMaterial, LineSegments, PerspectiveCamera,
    Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `insetWidth = insetHeight = window.innerHeight / 4` (square), first
/// written by the `onWindowResize()` call at the end of `init()`.
pub const INSET: f64 = INNER_HEIGHT / 4.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub camera2: PerspectiveCamera,
    pub background_node: three_rs::nodes::NodeRef,
    /// The page's `controls`.
    pub controls: OrbitControls,
    /// The page's `wireframe`.
    pub wireframe: three_rs::ObjectRef,
    /// `window.innerWidth` / `window.innerHeight`, which `animate()` reads.
    pub inner_width: f64,
    pub inner_height: f64,
    /// The page's module-level `insetWidth` / `insetHeight`.
    pub inset_width: f64,
    pub inset_height: f64,
}

pub fn init() -> App {
    // `new THREE.WebGPURenderer( { antialias: true } )`, cleared to black.
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.set_clear_color(Color::from_hex(0x000000), 1.0);

    let scene = Scene::new();

    let mut camera = PerspectiveCamera::new(40.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 1000.0);
    camera.node.borrow_mut().position.set(-50.0, 0.0, 50.0);

    // `camera2.position.copy( camera.position )`; `onWindowResize()` sets its
    // aspect to `insetWidth / insetHeight`, 1.
    let camera2 = PerspectiveCamera::new(40.0, 1.0, 1.0, 1000.0);
    camera2.node.borrow_mut().position.set(-50.0, 0.0, 50.0);

    // `new OrbitControls( camera, renderer.domElement )`: its constructor's
    // `update()` turns the camera to the origin.
    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.update(&mut camera, None);
    controls.min_distance = 10.0;
    controls.max_distance = 500.0;

    let background_node: three_rs::nodes::NodeRef = Color::from_hex(0x222222).into();

    // Wireframe ( WireframeGeometry2, Line2NodeMaterial )
    let geo = icosahedron_geometry(20.0, 1);
    let geometry = WireframeGeometry2::new(&geo);

    let mut mat_line = Line2NodeMaterial::line2(Color::from_hex(0x4080ff));
    // "in world units with size attenuation, pixels otherwise"
    mat_line.linewidth = 5.0;

    let wireframe = Wireframe::new(geometry.as_segments(), mat_line);
    Wireframe::compute_line_distances(&wireframe);
    // `wireframe.scale.set( 1, 1, 1 )` is the identity.
    scene.add(&wireframe);

    // Line ( THREE.WireframeGeometry, THREE.LineBasicMaterial ), invisible.
    let geo = wireframe_geometry(&geo);
    let mat_line_basic = LineBasicNodeMaterial::line(Color::from_hex(0x4080ff));
    let wireframe1 = LineSegments::new(Rc::new(geo), mat_line_basic);
    wireframe1.borrow_mut().visible = false;
    scene.add(&wireframe1);

    App {
        renderer,
        scene,
        camera,
        camera2,
        background_node,
        controls,
        wireframe,
        inner_width: INNER_WIDTH,
        inner_height: INNER_HEIGHT,
        inset_width: INSET,
        inset_height: INSET,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    // main scene
    app.renderer
        .set_viewport(0.0, 0.0, app.inner_width, app.inner_height);

    app.renderer.auto_clear = true;
    app.scene.background = None;
    app.renderer.render(&app.scene, &mut app.camera);

    // inset scene
    let pos_y = app.inner_height - app.inset_height - 20.0;

    app.renderer.clear_depth(); // important!
    app.renderer.set_scissor_test(true);
    app.renderer
        .set_scissor(20.0, pos_y, app.inset_width, app.inset_height);
    app.renderer
        .set_viewport(20.0, pos_y, app.inset_width, app.inset_height);

    {
        let camera = app.camera.node.borrow();
        let mut camera2 = app.camera2.node.borrow_mut();
        camera2.position = camera.position;
        camera2.quaternion = camera.quaternion;
    }

    app.renderer.auto_clear = false;
    app.scene.background = Some(Background::Node(app.background_node.clone()));
    app.renderer.render(&app.scene, &mut app.camera2);

    app.renderer.set_scissor_test(false);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.inner_width = width;
    app.inner_height = height;

    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();

    app.renderer.set_size(width, height);

    app.inset_width = height / 4.0; // square
    app.inset_height = height / 4.0;

    app.camera2.aspect = app.inset_width / app.inset_height;
    app.camera2.update_projection_matrix();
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
        .unwrap_or_else(|| "target/webgpu_lines_fat_wireframe.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
