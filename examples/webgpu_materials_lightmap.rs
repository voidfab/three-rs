//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_materials_lightmap.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! A rock garden baked to a light map: `models/json/lightmap/lightmap.json`,
//! loaded through [`ObjectLoader`], is one mesh scaled by 100 with three
//! `MeshPhongMaterial`s (`redstone`, `floor`, `stone`), each with the same
//! `lightmap-ao-shadow.png` on `uv1` at `lightMapIntensity` 2.5 and a
//! `rocks.jpg` or `stone.jpg` bump and specular map. Around it, a sky dome:
//! a back-faced sphere whose colour mixes white into the light's blue by the
//! height of `positionLocal + 400`.
//!
//! The GUI's `Light Map Intensity` slider starts at 1 but only writes the
//! materials from its `onChange`, which never runs, so the graded frame has
//! the file's 2.5. `OrbitControls`' constructor aims the camera at the
//! origin; with no pointer events nothing else moves.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::sphere_geometry;
use three_rs::materials::Side;
use three_rs::nodes::tsl::{mix, position_local, vec4_join};
use three_rs::nodes::NodeRef;
use three_rs::{
    Color, DirectionalLight, Mesh, MeshBasicNodeMaterial, ObjectLoader, PerspectiveCamera,
    Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    /// The page's `controls`.
    pub controls: OrbitControls,
}

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub fn init() -> App {
    // CAMERA

    let mut camera = PerspectiveCamera::new(40.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 10000.0);
    camera.node.borrow_mut().position.set(700.0, 200.0, -500.0);

    // SCENE

    let scene = Scene::new();

    // LIGHTS

    let light = DirectionalLight::new(Color::from_hex(0xd5deff), 1.0);
    let light_color = {
        let mut object = light.borrow_mut();
        object.position.x = 300.0;
        object.position.y = 250.0;
        object.position.z = -500.0;
        object.light_mut().unwrap().light.color
    };
    scene.add(&light);

    // SKYDOME

    let top_color = light_color;
    let bottom_color = Color::from_hex(0xffffff);
    let offset = 400.0;
    let exponent = 0.6;

    let h = position_local().add(offset).normalize().y();

    let mut sky_mat = MeshBasicNodeMaterial::new();
    let bottom: NodeRef = bottom_color.into();
    let top: NodeRef = top_color.into();
    sky_mat.color_node = Some(vec4_join(vec![
        mix(bottom, top, h.max(0.0).pow(exponent)),
        1.0.into(),
    ]));
    sky_mat.side = Side::Back;

    let sky = Mesh::new(Rc::new(sphere_geometry(4000.0, 32, 15)), sky_mat);
    scene.add(&sky);

    // MODEL

    let object = ObjectLoader::new()
        .load(examples_dir().join("models/json/lightmap/lightmap.json"))
        .expect("lightmap.json");
    scene.add(&object);

    // RENDERER

    // `new THREE.WebGPURenderer( { antialias: true } )`: four-sample MSAA,
    // which is what three's silhouettes against the sky are resolved with.
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // CONTROLS

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.max_polar_angle = 0.9 * std::f64::consts::PI / 2.0;
    controls.enable_zoom = false;

    App {
        renderer,
        scene,
        camera,
        controls,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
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

/// The controls and the camera at once (see `webgpu_materials_envmaps`).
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
        .unwrap_or_else(|| "target/webgpu_materials_lightmap.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
