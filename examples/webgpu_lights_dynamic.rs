//! Port of `three.js/examples/webgpu_lights_dynamic.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. Time is pinned to 0, so
//! `animate()` puts each light at its starting angle on its orbit.
//!
//! The page sets `renderer.lighting = new DynamicLighting()`
//! ([`three_rs::addons::dynamic_lighting`]): its ambient light and its
//! shadowless point lights leave the materials' built-in light list, and every
//! lit material loops over a fixed-size uniform array per light type instead,
//! so the "add light" and "remove light" buttons change a count and never a
//! program. 100 meshes over five finely tessellated shapes share 50 unique
//! `MeshStandardMaterial`s, round a metal sphere, on a floor.
//!
//! `Math.random` is the harness's seeded sequence
//! ([`DeterministicRandom`]), drawn in the page's order: four per material
//! (saturation, lightness, roughness, metalness), three per mesh (height and
//! two rotations), then five per light (hue, angle, radius, height, speed).
//! `new Inspector()` is made after all of them, so its own draws do not reach
//! the graded frame; lights added later draw from the sequence after it.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::dynamic_lighting::DynamicLighting;
use three_rs::geometries::{
    box_geometry, cone_geometry, cylinder_geometry_full, plane_geometry, sphere_geometry,
    torus_geometry,
};
use three_rs::testing::DeterministicRandom;
use three_rs::{
    AmbientLight, Color, ColorSpace, Mesh, MeshBasicNodeMaterial, MeshStandardNodeMaterial,
    ObjectRef, PerspectiveCamera, PointLight, Renderer, RendererParameters, Scene, Timer,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `meshesPerRing`.
const MESHES_PER_RING: usize = 10;

/// `Math.random()` draws `new Inspector()` and its parameters panel make once
/// the scene is built — the five `List` ids of the inspector's tabs, as on
/// `webgpu_tsl_galaxy`. Only lights added after `init()` read past them.
const INSPECTOR_RANDOM_DRAWS: usize = 5;

/// The page's `params`.
pub struct Params {
    /// `dynamic` — `renderer.lighting = new DynamicLighting()` or three's
    /// default lighting.
    pub dynamic: bool,
    /// `autoAdd` — a light every 500 ms.
    pub auto_add: bool,
    /// `lightCount`.
    pub light_count: usize,
}

/// `light.userData`: the orbit `animate()` moves a light along.
pub struct Orbit {
    pub light: ObjectRef,
    pub angle: f64,
    pub radius: f64,
    pub speed: f64,
    pub base_y: f64,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    /// `renderer.lighting` while `params.dynamic` is on, kept for a host that
    /// reads the batched lights.
    pub lighting: Option<Rc<DynamicLighting>>,
    pub timer: Timer,
    pub params: Params,
    /// `pointLights`.
    pub point_lights: Vec<Orbit>,
    /// The page's shared `Math.random` sequence.
    pub random: DeterministicRandom,
    /// When `autoAdd`'s interval next fires, in the timer's seconds.
    next_auto_add: f64,
}

fn hsl(h: f64, s: f64, l: f64) -> Color {
    // `new THREE.Color().setHSL( h, s, l )` — in the working colour space.
    let mut color = Color::default();
    color.set_hsl(h, s, l, ColorSpace::LinearSrgb);
    color
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 200.0);
    camera.node.borrow_mut().position.set(0.0, 15.0, 30.0);

    let scene = Scene::new();

    let timer = Timer::new();
    let mut random = DeterministicRandom::new();

    // Floor

    let floor = Mesh::new(
        Rc::new(plane_geometry(120.0, 120.0, 1, 1)),
        MeshStandardNodeMaterial::standard(Color::from_hex(0x444444), 0.8, 0.0),
    );
    floor.borrow_mut().set_rotation(-PI / 2.0, 0.0, 0.0);
    scene.add(&floor);

    // Shared geometries

    let geometries = [
        sphere_geometry(0.8, 128, 128),
        box_geometry(1.2, 1.2, 1.2, 64, 64, 64),
        torus_geometry(0.6, 0.25, 128, 128),
        // `new THREE.CylinderGeometry( 0.5, 0.5, 1.4, 128, 64 )`: closed,
        // the full turn.
        cylinder_geometry_full(0.5, 0.5, 1.4, 128, 64, false, 0.0, 2.0 * PI),
        cone_geometry(0.6, 1.4, 128, 64),
    ]
    .map(Rc::new);

    // 100 meshes — first 50 with unique PBR materials, remaining 50 reuse them

    let mut unique_materials = Vec::with_capacity(50);
    for i in 0..50 {
        let color = hsl(
            i as f64 / 50.0,
            0.6 + random.next() * 0.4,
            0.35 + random.next() * 0.3,
        );
        let roughness = random.next();
        let metalness = random.next();
        // `material.name = 'Standard_' + i` names it for the inspector only.
        unique_materials.push(MeshStandardNodeMaterial::standard(
            color, roughness, metalness,
        ));
    }

    for i in 0..100 {
        let material = unique_materials[i % 50].clone();
        let geometry = geometries[i % geometries.len()].clone();
        let mesh = Mesh::new(geometry, material);

        let ring = (i / MESHES_PER_RING) as f64;
        let index_in_ring = (i % MESHES_PER_RING) as f64;
        let angle = (index_in_ring / MESHES_PER_RING as f64) * PI * 2.0 + ring * 0.3;
        let radius = 6.0 + ring * 4.0;

        let y = 0.7 + random.next() * 2.0;
        mesh.borrow_mut()
            .position
            .set(angle.cos() * radius, y, angle.sin() * radius);

        let (rx, ry) = (random.next() * PI, random.next() * PI);
        mesh.borrow_mut().set_rotation(rx, ry, 0.0);

        scene.add(&mesh);
    }

    // Center sphere

    let center_sphere = Mesh::new(
        Rc::new(sphere_geometry(2.0, 128, 128)),
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 0.1, 0.9),
    );
    center_sphere.borrow_mut().position.y = 2.0;
    scene.add(&center_sphere);

    // Ambient light

    scene.add(&AmbientLight::new(Color::from_hex(0x404040), 0.5));

    // Renderer — `createRenderer()`, after the two starting lights below in
    // the page; nothing in between reads it.

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let params = Params {
        dynamic: true,
        auto_add: false,
        light_count: 2,
    };
    let lighting = params.dynamic.then(|| Rc::new(DynamicLighting::new()));
    if let Some(lighting) = &lighting {
        renderer.lighting = Some(lighting.clone());
    }

    let mut controls = OrbitControls::new(&mut camera);
    // The renderer's canvas stands in for the element's size.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.enable_damping = true;
    controls.target.set(0.0, 2.0, 0.0);
    controls.update(&mut camera, None);

    let mut app = App {
        renderer,
        scene,
        camera,
        controls,
        lighting,
        timer,
        params,
        point_lights: Vec::new(),
        random,
        next_auto_add: 0.0,
    };

    // Start with a couple point lights

    add_light(&mut app);
    add_light(&mut app);

    // `renderer.inspector = new Inspector()`.
    app.random.skip(INSPECTOR_RANDOM_DRAWS);

    app
}

/// `createRenderer()`'s `dynamic mode` toggle: three disposes the renderer and
/// makes a new one; the port swaps the lighting system, which is what the
/// toggle changes, and turns `autoAdd` off as the page does.
pub fn set_dynamic(app: &mut App, dynamic: bool) {
    app.params.dynamic = dynamic;
    app.params.auto_add = false;
    app.lighting = dynamic.then(|| Rc::new(DynamicLighting::new()));
    app.renderer.lighting = app
        .lighting
        .clone()
        .map(|lighting| lighting as Rc<dyn three_rs::renderer::lighting::Lighting>);
}

/// `addLight()`.
pub fn add_light(app: &mut App) {
    let color = hsl(app.random.next(), 0.8, 0.5);
    let light = PointLight::new(color, 1000.0, 0.0);

    let angle = app.random.next() * PI * 2.0;
    let radius = 5.0 + app.random.next() * 20.0;
    let y = 1.0 + app.random.next() * 6.0;
    light
        .borrow_mut()
        .position
        .set(angle.cos() * radius, y, angle.sin() * radius);

    let speed = 0.2 + app.random.next() * 0.8;
    let base_y = light.borrow().position.y;

    // Visual indicator
    let mut indicator = MeshBasicNodeMaterial::new();
    indicator.color = color;
    let sphere = Mesh::new(Rc::new(sphere_geometry(0.15, 8, 8)), indicator);
    light.add(&sphere);

    app.scene.add(&light);
    app.point_lights.push(Orbit {
        light,
        angle,
        radius,
        speed,
        base_y,
    });

    app.params.light_count = app.point_lights.len();
}

/// `removeLight()`.
pub fn remove_light(app: &mut App) {
    if let Some(orbit) = app.point_lights.pop() {
        app.scene.remove(&orbit.light);
    }
    app.params.light_count = app.point_lights.len();
}

/// `removeAllLights()`.
pub fn remove_all_lights(app: &mut App) {
    while let Some(orbit) = app.point_lights.pop() {
        app.scene.remove(&orbit.light);
    }
    app.params.light_count = 0;
}

/// `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.timer.update();

    let time = app.timer.get_elapsed();

    app.controls.update(&mut app.camera, None);

    // `autoAdd`'s `setInterval( addLight, 500 )`, on the page's clock.
    if app.params.auto_add {
        while time >= app.next_auto_add {
            add_light(app);
            app.next_auto_add += 0.5;
        }
    } else {
        app.next_auto_add = time + 0.5;
    }

    // Animate lights

    for orbit in &app.point_lights {
        let t = time * orbit.speed + orbit.angle;
        let mut light = orbit.light.borrow_mut();
        light.position.x = t.cos() * orbit.radius;
        light.position.z = t.sin() * orbit.radius;
        light.position.y = orbit.base_y + (t * 2.0).sin() * 0.5;
    }

    app.renderer.render(&app.scene, &mut app.camera);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, for a host delivering pointer events.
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
        .unwrap_or_else(|| "target/webgpu_lights_dynamic.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
