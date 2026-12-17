//! Port of `three.js/examples/webgpu_lightprobes_complex.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! Two rooms side by side in one box (seen from inside, `BackSide`), a red
//! wall at the left end and a blue one at the right, split by a dividing
//! wall with a doorway. The left room holds four columns, a table with a
//! golden sphere and three stepped blocks, lit by a warm shadow-casting point
//! light; the right room four columns, a pedestal with a torus knot and a
//! five-sided cone, lit by a cool one. Two [`LightProbeGrid`]s of 6 x 6 x 6
//! probes, one per room, are baked with `falloff` 1, so each fades out past
//! its room and the two blend through the doorway without bleeding into each
//! other. Both are out of the scene while either bakes (the page removes
//! them "to prevent feedback") and go in after. The GUI starts with the grids
//! on, resolution 6 and the probe spheres hidden; the
//! [`LightProbeGridHelper`]s are built but not shown.
//!
//! The page draws from `Math.random()` not at all. `bake()` is synchronous
//! natively, as in `webgpu_lightprobes`; a browser awaits each probe's faces
//! ([`LightProbeGrid::bake_async`]), and the web shell awaits `init()`.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::helpers::LightProbeGridHelper;
use three_rs::addons::lighting::{BakeOptions, LightProbeGrid};
use three_rs::core::ObjectRef;
use three_rs::geometries::{cone_geometry, cylinder_geometry};
use three_rs::materials::Side;
use three_rs::{
    box_geometry, plane_geometry, sphere_geometry, torus_knot_geometry, Color, Mesh,
    MeshStandardNodeMaterial, PerspectiveCamera, PointLight, Renderer, RendererParameters, Scene,
    ToneMapping,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

/// `params` — the GUI's defaults, which is what the graded frame renders with.
#[derive(Clone, Copy, Debug)]
pub struct Params {
    /// `enabled` ("GI"): both grids' `visible`.
    pub enabled: bool,
    /// `showProbes`: both helpers' `visible`.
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
    /// The page's `probesLeft`.
    pub probes_left: LightProbeGrid,
    /// The page's `probesRight`.
    pub probes_right: LightProbeGrid,
    /// The page's `probesHelperLeft`.
    pub probes_helper_left: LightProbeGridHelper,
    /// The page's `probesHelperRight`.
    pub probes_helper_right: LightProbeGridHelper,
    pub params: Params,
}

/// One mesh at `position`, casting and receiving shadows as the page sets.
fn add_mesh(
    scene: &mut Scene,
    mesh: ObjectRef,
    position: (f64, f64, f64),
    cast_shadow: bool,
    receive_shadow: bool,
) -> ObjectRef {
    {
        let mut object = mesh.borrow_mut();
        object.position.set(position.0, position.1, position.2);
        object.cast_shadow = cast_shadow;
        object.receive_shadow = receive_shadow;
    }
    scene.add(&mesh);
    mesh
}

/// A warm or cool point light under the ceiling, as the page builds both.
fn point_light(scene: &mut Scene, color: u32, x: f64) {
    let light = PointLight::new(Color::from_hex(color), 30.0, 0.0);
    {
        let mut object = light.borrow_mut();
        object.position.set(x, 4.5, 0.0);
        object.cast_shadow = true;
        let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.map_size.x = 256.0;
        shadow.map_size.y = 256.0;
        shadow.radius = 12.0;
        shadow.bias = -0.002;
    }
    scene.add(&light);
}

/// The page's scene, renderer, camera and controls, everything `init()` builds
/// before its first `bake()`.
fn build() -> (Renderer, Scene, PerspectiveCamera, OrbitControls) {
    // Camera
    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 2.5, 16.0);

    // Scene
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x111111));

    // Materials
    let mut wall_material = MeshStandardNodeMaterial::standard(Color::from_hex(0xcccccc), 1.0, 0.0);
    wall_material.side = Side::Back;
    let white_mat = MeshStandardNodeMaterial::standard(Color::from_hex(0xeeeeee), 1.0, 0.0);

    // Room shell: x=-8 to 8, z=-4 to 4, y=0 to 5
    let room = Mesh::new(
        Rc::new(box_geometry(16.0, 5.0, 8.0, 1, 1, 1)),
        wall_material,
    );
    add_mesh(&mut scene, room, (0.0, 2.5, 0.0), false, true);

    let red_wall = Mesh::new(
        Rc::new(plane_geometry(8.0, 5.0, 1, 1)),
        MeshStandardNodeMaterial::standard(Color::from_hex(0xdd2200), 1.0, 0.0),
    );
    red_wall.borrow_mut().set_rotation(0.0, PI / 2.0, 0.0);
    add_mesh(&mut scene, red_wall, (-7.99, 2.5, 0.0), false, false);

    let blue_wall = Mesh::new(
        Rc::new(plane_geometry(8.0, 5.0, 1, 1)),
        MeshStandardNodeMaterial::standard(Color::from_hex(0x0044ff), 1.0, 0.0),
    );
    blue_wall.borrow_mut().set_rotation(0.0, -PI / 2.0, 0.0);
    add_mesh(&mut scene, blue_wall, (7.99, 2.5, 0.0), false, false);

    // Dividing wall at x=0 with doorway
    let divider_mat = MeshStandardNodeMaterial::standard(Color::from_hex(0xcccccc), 1.0, 0.0);
    let doorway_half_gap = 1.25;
    let side_depth = 4.0 - doorway_half_gap;
    let side_z = doorway_half_gap + side_depth / 2.0;

    // Left section of divider (z = -4 to -1.25)
    let divider_left = Mesh::new(
        Rc::new(box_geometry(0.3, 5.0, side_depth, 1, 1, 1)),
        divider_mat.clone(),
    );
    add_mesh(&mut scene, divider_left, (0.0, 2.5, -side_z), true, true);

    // Right section of divider (z = 1.25 to 4)
    let divider_right = Mesh::new(
        Rc::new(box_geometry(0.3, 5.0, side_depth, 1, 1, 1)),
        divider_mat.clone(),
    );
    add_mesh(&mut scene, divider_right, (0.0, 2.5, side_z), true, true);

    // Lintel above doorway
    let lintel = Mesh::new(
        Rc::new(box_geometry(0.3, 1.2, doorway_half_gap * 2.0, 1, 1, 1)),
        divider_mat,
    );
    add_mesh(&mut scene, lintel, (0.0, 4.4, 0.0), true, true);

    // Left room objects

    // Columns
    let column_geom = Rc::new(cylinder_geometry(0.3, 0.3, 4.0, 16));
    for x in [-6.0, -2.0] {
        for z in [-2.5, 2.5] {
            let col = Mesh::new(column_geom.clone(), white_mat.clone());
            add_mesh(&mut scene, col, (x, 2.0, z), true, true);
        }
    }

    // Table with golden sphere
    let table_material = MeshStandardNodeMaterial::standard(Color::from_hex(0x886644), 1.0, 0.0);
    let table_top = Mesh::new(
        Rc::new(box_geometry(2.4, 0.12, 1.4, 1, 1, 1)),
        table_material.clone(),
    );
    add_mesh(&mut scene, table_top, (-4.0, 1.0, 0.0), true, true);

    let leg_geom = Rc::new(box_geometry(0.1, 1.0, 0.1, 1, 1, 1));
    for x in [-5.05, -2.95] {
        for z in [-0.55, 0.55] {
            let leg = Mesh::new(leg_geom.clone(), table_material.clone());
            add_mesh(&mut scene, leg, (x, 0.5, z), true, false);
        }
    }

    let sphere = Mesh::new(
        Rc::new(sphere_geometry(0.35, 32, 32)),
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffd700), 0.4, 0.3),
    );
    add_mesh(&mut scene, sphere, (-4.0, 1.41, 0.0), true, true);

    // Stepped blocks near red wall
    let step1 = Mesh::new(
        Rc::new(box_geometry(1.5, 0.5, 1.0, 1, 1, 1)),
        white_mat.clone(),
    );
    add_mesh(&mut scene, step1, (-7.0, 0.25, 0.0), true, true);

    let step2 = Mesh::new(
        Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1)),
        white_mat.clone(),
    );
    add_mesh(&mut scene, step2, (-7.0, 0.5, 0.0), true, true);

    let step3 = Mesh::new(
        Rc::new(box_geometry(0.5, 1.5, 1.0, 1, 1, 1)),
        white_mat.clone(),
    );
    add_mesh(&mut scene, step3, (-7.0, 0.75, 0.0), true, true);

    // Right room objects

    // Columns
    for x in [2.0, 6.0] {
        for z in [-2.5, 2.5] {
            let col = Mesh::new(column_geom.clone(), white_mat.clone());
            add_mesh(&mut scene, col, (x, 2.0, z), true, true);
        }
    }

    // Pedestal with torus knot
    let pedestal = Mesh::new(
        Rc::new(box_geometry(0.8, 1.2, 0.8, 1, 1, 1)),
        white_mat.clone(),
    );
    add_mesh(&mut scene, pedestal, (4.0, 0.6, 0.0), true, true);

    let torus_knot = Mesh::new(
        Rc::new(torus_knot_geometry(0.3, 0.1, 64, 16, 2.0, 3.0)),
        MeshStandardNodeMaterial::standard(Color::from_hex(0xff44aa), 0.5, 0.2),
    );
    add_mesh(&mut scene, torus_knot, (4.0, 1.65, 0.0), true, true);

    // Tall cone sculpture
    let sculpture = Mesh::new(Rc::new(cone_geometry(0.4, 2.5, 5, 1)), white_mat);
    add_mesh(&mut scene, sculpture, (6.5, 1.25, -1.5), true, true);

    // Lights

    // Warm point light in left room
    point_light(&mut scene, 0xffaa44, -4.0);
    // Cool point light in right room
    point_light(&mut scene, 0x88bbff, 4.0);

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

/// `new LightProbeGrid( 7.8, 4.7, 7.6, resolution, resolution, resolution )`
/// at `x`, its `falloff` 1, and the bake's options.
fn new_grid(resolution: u32, x: f64) -> (LightProbeGrid, BakeOptions) {
    let probes = LightProbeGrid::new(
        7.8,
        4.7,
        7.6,
        Some(resolution),
        Some(resolution),
        Some(resolution),
    );
    probes.node.borrow_mut().position.set(x, 2.45, 0.0);
    probes.set_falloff(1.0);
    let options = BakeOptions {
        cubemap_size: 32,
        near: 0.05,
        far: 20.0,
        ..BakeOptions::default()
    };
    (probes, options)
}

/// After both bakes: each grid's `visible`, both into the scene, and the two
/// helpers (`showProbes` decides whether they show).
fn finish(
    renderer: Renderer,
    scene: Scene,
    camera: PerspectiveCamera,
    controls: OrbitControls,
    probes_left: LightProbeGrid,
    probes_right: LightProbeGrid,
) -> App {
    let params = PARAMS;
    probes_left.node.borrow_mut().visible = params.enabled;
    probes_right.node.borrow_mut().visible = params.enabled;

    // Add both after baking
    scene.add(&probes_left.node);
    scene.add(&probes_right.node);

    // Update debug visualization
    let probes_helper_left = LightProbeGridHelper::new(&probes_left, 0.12);
    probes_helper_left.node.borrow_mut().visible = params.show_probes;
    scene.add(&probes_helper_left.node);

    let probes_helper_right = LightProbeGridHelper::new(&probes_right, 0.12);
    probes_helper_right.node.borrow_mut().visible = params.show_probes;
    scene.add(&probes_helper_right.node);

    App {
        renderer,
        scene,
        camera,
        controls,
        probes_left,
        probes_right,
        probes_helper_left,
        probes_helper_right,
        params,
    }
}

/// The page's `bake( resolution )` up to adding the grids: the left grid
/// baked, then the right, neither in the scene while the other bakes.
#[cfg(not(target_arch = "wasm32"))]
fn bake(
    renderer: &mut Renderer,
    scene: &mut Scene,
    resolution: u32,
) -> (LightProbeGrid, LightProbeGrid) {
    let (probes_left, options) = new_grid(resolution, -3.9);
    probes_left
        .bake(renderer, scene, &options)
        .expect("three-rs: the page's bake");
    let (probes_right, options) = new_grid(resolution, 3.9);
    probes_right
        .bake(renderer, scene, &options)
        .expect("three-rs: the page's bake");
    (probes_left, probes_right)
}

/// The page's `init()`, its one `bake( 6 )` blocking.
#[cfg(not(target_arch = "wasm32"))]
pub fn init() -> App {
    let (mut renderer, mut scene, camera, controls) = build();
    let (probes_left, probes_right) = bake(&mut renderer, &mut scene, PARAMS.resolution);
    finish(renderer, scene, camera, controls, probes_left, probes_right)
}

/// The page's `init()` in a browser, its one `bake( 6 )` awaited.
#[cfg(target_arch = "wasm32")]
pub async fn init() -> App {
    let (mut renderer, mut scene, camera, controls) = build();
    let (probes_left, options) = new_grid(PARAMS.resolution, -3.9);
    probes_left
        .bake_async(&mut renderer, &mut scene, &options)
        .await
        .expect("three-rs: the page's bake");
    let (probes_right, options) = new_grid(PARAMS.resolution, 3.9);
    probes_right
        .bake_async(&mut renderer, &mut scene, &options)
        .await
        .expect("three-rs: the page's bake");
    finish(renderer, scene, camera, controls, probes_left, probes_right)
}

/// The page's GUI `resolution` change: `bake( value )` — both old grids out
/// of the scene, two new ones baked and added, the helpers pointed at them.
#[cfg(not(target_arch = "wasm32"))]
pub fn set_resolution(app: &mut App, resolution: u32) {
    app.scene.remove(&app.probes_left.node);
    app.probes_left.dispose();
    app.scene.remove(&app.probes_right.node);
    app.probes_right.dispose();
    let (probes_left, probes_right) = bake(&mut app.renderer, &mut app.scene, resolution);
    probes_left.node.borrow_mut().visible = app.params.enabled;
    probes_right.node.borrow_mut().visible = app.params.enabled;
    app.scene.add(&probes_left.node);
    app.scene.add(&probes_right.node);
    app.probes_helper_left.probes = probes_left.clone();
    app.probes_helper_left.update();
    app.probes_helper_right.probes = probes_right.clone();
    app.probes_helper_right.update();
    app.probes_left = probes_left;
    app.probes_right = probes_right;
    app.params.resolution = resolution;
}

/// The page's GUI toggles: "GI" (both grids' `visible`) and "Show Probes"
/// (both helpers').
pub fn set_toggles(app: &mut App, enabled: bool, show_probes: bool) {
    app.params.enabled = enabled;
    app.params.show_probes = show_probes;
    app.probes_left.node.borrow_mut().visible = enabled;
    app.probes_right.node.borrow_mut().visible = enabled;
    app.probes_helper_left.node.borrow_mut().visible = show_probes;
    app.probes_helper_right.node.borrow_mut().visible = show_probes;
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
        .unwrap_or_else(|| "target/webgpu_lightprobes_complex.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
