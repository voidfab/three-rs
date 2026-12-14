//! Port of `three.js/examples/webgpu_lightprobes.html`, calling the three-rs
//! API in the same order the page's `init()` / `animate()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! A Cornell box (a red wall on the left, a green one on the right, white
//! elsewhere) with a tall box, a short box and a sphere, lit by one
//! shadow-casting point light under the ceiling, through
//! `ACESFilmicToneMapping`. A [`LightProbeGrid`] of 6 x 6 x 6 probes filling
//! the box is baked once (`cubemapSize: 32`, `near: 0.05`, `far: 20`): each
//! probe captures the direct light around it, and the grid adds that
//! irradiance back to every standard material, so the walls bleed their
//! colour onto the boxes and the floor. The page's GUI starts with the grid
//! on, resolution 6 and the probe spheres hidden; the
//! [`LightProbeGridHelper`] is built but not shown.
//!
//! The page draws from `Math.random()` not at all. `bake()` is synchronous on
//! the page (its `await` is of a value); here it is too, natively, because
//! every readback finishes before it returns. A browser cannot block on
//! `mapAsync()`, so there `init()` is `async` and awaits each probe's faces
//! ([`LightProbeGrid::bake_async`]); the web shell awaits it (its row ends in
//! `await`).

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::helpers::LightProbeGridHelper;
use three_rs::addons::lighting::{BakeOptions, LightProbeGrid};
use three_rs::{
    box_geometry, plane_geometry, sphere_geometry, Color, Mesh, MeshStandardNodeMaterial,
    PerspectiveCamera, PointLight, Renderer, RendererParameters, Scene, ToneMapping,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

/// `params` — the GUI's defaults, which is what the graded frame renders with.
#[derive(Clone, Copy, Debug)]
pub struct Params {
    /// `enabled` ("GI"): the grid's `visible`.
    pub enabled: bool,
    /// `showProbes`: the helper's `visible`.
    pub show_probes: bool,
    /// `resolution`: probes along each axis, 2 to 12.
    pub resolution: u32,
}

pub const PARAMS: Params = Params {
    enabled: true,
    show_probes: false,
    resolution: 6,
};

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    /// The page's `controls`.
    pub controls: OrbitControls,
    /// The page's `probes`.
    pub probes: LightProbeGrid,
    /// The page's `probesHelper`.
    pub probes_helper: LightProbeGridHelper,
    pub params: Params,
}

/// The page's scene, renderer, camera and controls, everything `init()` builds
/// before its first `bake()`.
fn build() -> (Renderer, Scene, PerspectiveCamera, OrbitControls) {
    // Camera
    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 2.5, 8.0);

    // Scene
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x111111));

    // Cornell box
    let wall_material = MeshStandardNodeMaterial::standard(Color::from_hex(0xcccccc), 1.0, 0.0);
    let red_material = MeshStandardNodeMaterial::standard(Color::from_hex(0xff0000), 1.0, 0.0);
    let green_material = MeshStandardNodeMaterial::standard(Color::from_hex(0x00ff00), 1.0, 0.0);

    let half_pi = std::f64::consts::FRAC_PI_2;

    // Floor
    let floor = Mesh::new(
        Rc::new(plane_geometry(6.0, 6.0, 1, 1)),
        wall_material.clone(),
    );
    {
        let mut object = floor.borrow_mut();
        object.set_rotation(-half_pi, 0.0, 0.0);
        object.receive_shadow = true;
    }
    scene.add(&floor);

    // Ceiling
    let ceiling = Mesh::new(
        Rc::new(plane_geometry(6.0, 6.0, 1, 1)),
        wall_material.clone(),
    );
    {
        let mut object = ceiling.borrow_mut();
        object.set_rotation(half_pi, 0.0, 0.0);
        object.position.y = 5.0;
        object.receive_shadow = true;
    }
    scene.add(&ceiling);

    // Back wall
    let back_wall = Mesh::new(
        Rc::new(plane_geometry(6.0, 5.0, 1, 1)),
        wall_material.clone(),
    );
    {
        let mut object = back_wall.borrow_mut();
        object.position.set(0.0, 2.5, -3.0);
        object.receive_shadow = true;
    }
    scene.add(&back_wall);

    // Front wall
    let front_wall = Mesh::new(Rc::new(plane_geometry(6.0, 5.0, 1, 1)), wall_material);
    {
        let mut object = front_wall.borrow_mut();
        object.set_rotation(0.0, std::f64::consts::PI, 0.0);
        object.position.set(0.0, 2.5, 3.0);
        object.receive_shadow = true;
    }
    scene.add(&front_wall);

    // Left wall (red)
    let left_wall = Mesh::new(Rc::new(plane_geometry(6.0, 5.0, 1, 1)), red_material);
    {
        let mut object = left_wall.borrow_mut();
        object.set_rotation(0.0, half_pi, 0.0);
        object.position.set(-3.0, 2.5, 0.0);
        object.receive_shadow = true;
    }
    scene.add(&left_wall);

    // Right wall (green)
    let right_wall = Mesh::new(Rc::new(plane_geometry(6.0, 5.0, 1, 1)), green_material);
    {
        let mut object = right_wall.borrow_mut();
        object.set_rotation(0.0, -half_pi, 0.0);
        object.position.set(3.0, 2.5, 0.0);
        object.receive_shadow = true;
    }
    scene.add(&right_wall);

    // Objects inside the box
    let object_material = MeshStandardNodeMaterial::standard(Color::from_hex(0xeeeeee), 1.0, 0.0);

    // Tall box
    let tall_box = Mesh::new(
        Rc::new(box_geometry(1.2, 2.5, 1.2, 1, 1, 1)),
        object_material.clone(),
    );
    {
        let mut object = tall_box.borrow_mut();
        object.position.set(-0.8, 1.25, -0.8);
        object.set_rotation(0.0, std::f64::consts::PI / 8.0, 0.0);
        object.cast_shadow = true;
        object.receive_shadow = true;
    }
    scene.add(&tall_box);

    // Short box
    let short_box = Mesh::new(
        Rc::new(box_geometry(1.2, 1.2, 1.2, 1, 1, 1)),
        object_material.clone(),
    );
    {
        let mut object = short_box.borrow_mut();
        object.position.set(1.0, 0.6, 0.5);
        object.set_rotation(0.0, -std::f64::consts::PI / 6.0, 0.0);
        object.cast_shadow = true;
        object.receive_shadow = true;
    }
    scene.add(&short_box);

    // Sphere (to show smooth GI variation)
    let sphere = Mesh::new(Rc::new(sphere_geometry(0.5, 32, 32)), object_material);
    {
        let mut object = sphere.borrow_mut();
        object.position.set(1.0, 1.9, 0.5);
        object.cast_shadow = true;
        object.receive_shadow = true;
    }
    scene.add(&sphere);

    // Light
    let light = PointLight::new(Color::from_hex(0xffffff), 40.0, 0.0);
    {
        let mut object = light.borrow_mut();
        object.position.set(0.0, 4.5, 0.0);
        object.cast_shadow = true;
        let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.map_size.x = 256.0;
        shadow.map_size.y = 256.0;
        shadow.radius = 10.0;
        shadow.normal_bias = -0.02;
    }
    scene.add(&light);

    // Renderer
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.shadow_map_enabled = true;
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = 1.0;

    // Controls
    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, 2.5, 0.0);
    let _ = controls.update(&mut camera, None);

    (renderer, scene, camera, controls)
}

/// The page's `bake( resolution )`: a fresh grid filling the box, its
/// options, and its `visible` from the GUI.
fn new_grid(resolution: u32) -> (LightProbeGrid, BakeOptions) {
    let probes = LightProbeGrid::new(
        5.6,
        4.7,
        5.6,
        Some(resolution),
        Some(resolution),
        Some(resolution),
    );
    probes.node.borrow_mut().position.set(0.0, 2.45, 0.0);
    let options = BakeOptions {
        cubemap_size: 32,
        near: 0.05,
        far: 20.0,
        ..BakeOptions::default()
    };
    (probes, options)
}

/// After the bake: the grid's `visible`, the grid into the scene, and the
/// helper (`showProbes` decides whether it shows).
fn finish(
    renderer: Renderer,
    scene: Scene,
    camera: PerspectiveCamera,
    controls: OrbitControls,
    probes: LightProbeGrid,
) -> App {
    let params = PARAMS;
    probes.node.borrow_mut().visible = params.enabled;
    scene.add(&probes.node);

    // Update debug visualization
    let probes_helper = LightProbeGridHelper::new(&probes, 0.12);
    probes_helper.node.borrow_mut().visible = params.show_probes;
    scene.add(&probes_helper.node);

    App {
        renderer,
        scene,
        camera,
        controls,
        probes,
        probes_helper,
        params,
    }
}

/// The page's `init()`, its one `bake( 6 )` blocking.
#[cfg(not(target_arch = "wasm32"))]
pub fn init() -> App {
    let (mut renderer, mut scene, camera, controls) = build();
    let (probes, options) = new_grid(PARAMS.resolution);
    probes
        .bake(&mut renderer, &mut scene, &options)
        .expect("three-rs: the page's bake");
    finish(renderer, scene, camera, controls, probes)
}

/// The page's `init()` in a browser, its one `bake( 6 )` awaited.
#[cfg(target_arch = "wasm32")]
pub async fn init() -> App {
    let (mut renderer, mut scene, camera, controls) = build();
    let (probes, options) = new_grid(PARAMS.resolution);
    probes
        .bake_async(&mut renderer, &mut scene, &options)
        .await
        .expect("three-rs: the page's bake");
    finish(renderer, scene, camera, controls, probes)
}

/// The page's GUI `resolution` change: `bake( value )` — the old grid out of
/// the scene, a new one baked and added, the helper pointed at it.
#[cfg(not(target_arch = "wasm32"))]
pub fn set_resolution(app: &mut App, resolution: u32) {
    app.scene.remove(&app.probes.node);
    app.probes.dispose();
    let (probes, options) = new_grid(resolution);
    probes
        .bake(&mut app.renderer, &mut app.scene, &options)
        .expect("three-rs: the page's bake");
    probes.node.borrow_mut().visible = app.params.enabled;
    app.scene.add(&probes.node);
    app.probes_helper.probes = probes.clone();
    app.probes_helper.update();
    app.probes = probes;
    app.params.resolution = resolution;
}

/// The page's GUI toggles: "GI" (the grid's `visible`) and "Show Probes"
/// (the helper's).
pub fn set_toggles(app: &mut App, enabled: bool, show_probes: bool) {
    app.params.enabled = enabled;
    app.params.show_probes = show_probes;
    app.probes.node.borrow_mut().visible = enabled;
    app.probes_helper.node.borrow_mut().visible = show_probes;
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

/// The controls and the camera at once, which every one of the controls'
/// event handlers needs.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    Some((&mut app.controls, &mut app.camera))
}

// Native only: the web shell includes this file as a module and awaits
// `init()` itself.
#[cfg(not(target_arch = "wasm32"))]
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
        .unwrap_or_else(|| "target/webgpu_lightprobes.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
