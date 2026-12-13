//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_lensflares.html`, calling the three-rs
//! API in the same order the page's `init()`, `addLight()` and `animate()`
//! do.
//!
//! Three thousand white Phong boxes scattered through a cube 16000 units
//! wide, in a dark teal fog, lit by a dim directional light and three point
//! lights, each carrying a [`LensflareMesh`]: one big `lensflare0.png` glow
//! in the light's colour and four `lensflare3.png` rings along the line
//! through the centre of the screen. From the camera at `z = 250` only the
//! middle light, straight ahead at `( 0, 0, -1000 )`, is on screen; the
//! other two flares are culled by their valid area.
//!
//! # The light's colour after the first frame
//!
//! `LensflareMesh` converts each element's colour from sRGB to linear in
//! place the first time it draws it, and the big glow's colour *is*
//! `light.color` (`new LensflareElement( textureFlare0, 700, 0, light.color
//! )` hands over the light's own `Color`). The flare draws last, so the frame
//! that converts it is still lit by the colour as given; from the next frame
//! on, the middle light lights the boxes with the converted colour.
//! [`animate`] copies each glow's colour back into its light after each
//! render, since the port's [`Color`] is a value.
//!
//! The grader's frame is the page's first render: `renderer.init()`'s
//! `update()` runs before `setAnimationLoop( animate )` has a loop to call
//! (`docs/grader.md`), so it draws nothing, and the boxes there are lit by
//! the unconverted colour.
//!
//! `FlyControls` and the `Timer` run as on the page; under the pinned clock
//! `timer.getDelta()` is 0, so the camera does not move. `new Inspector()`
//! comes after the boxes, so its five `Math.random()` draws shift nothing.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::{FlyControls, OrbitControls};
use three_rs::addons::objects::{LensflareElement, LensflareMesh};
use three_rs::geometries::box_geometry;
use three_rs::loaders::TextureLoader;
use three_rs::testing::DeterministicRandom;
use three_rs::{
    Color, ColorSpace, DirectionalLight, Fog, Mesh, MeshPhongNodeMaterial, ObjectRef,
    PerspectiveCamera, PointLight, Renderer, RendererParameters, Scene, Timer,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: FlyControls,
    pub timer: Timer,
    /// The three lights and their flares, in `addLight()` order.
    pub lights: Vec<(ObjectRef, LensflareMesh)>,
}

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub fn init() -> App {
    // `const timer = new THREE.Timer(); timer.connect( document );` — the
    // connection only listens for visibility changes.
    let timer = Timer::new();

    // camera

    let camera = PerspectiveCamera::new(40.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 15000.0);
    camera.node.borrow_mut().position.z = 250.0;

    // scene

    let mut scene = Scene::new();
    let mut background = Color::default();
    background.set_hsl(0.51, 0.4, 0.01, ColorSpace::Srgb);
    scene.set_background(background);
    scene.fog = Some(Fog::new(background, 3500.0, 15000.0).into());

    // world

    let s = 250.0;

    let geometry = Rc::new(box_geometry(s, s, s, 1, 1, 1));
    let mut material = MeshPhongNodeMaterial::phong(Color::from_hex(0xffffff));
    material.specular = Color::from_hex(0xffffff);
    material.shininess = 50.0;

    let mut random = DeterministicRandom::new();
    for _ in 0..3000 {
        let mesh = Mesh::new(geometry.clone(), material.clone());
        {
            let mut object = mesh.borrow_mut();
            object.position.x = 8000.0 * (2.0 * random.next() - 1.0);
            object.position.y = 8000.0 * (2.0 * random.next() - 1.0);
            object.position.z = 8000.0 * (2.0 * random.next() - 1.0);

            let x = random.next() * PI;
            let y = random.next() * PI;
            let z = random.next() * PI;
            object.set_rotation(x, y, z);

            object.matrix_auto_update = false;
            object.update_matrix();
        }
        scene.add(&mesh);
    }

    // lights

    let dir_light = DirectionalLight::new(Color::from_hex(0xffffff), 0.15);
    {
        let mut object = dir_light.borrow_mut();
        object.position.set(0.0, -1.0, 0.0);
        object.position.normalize();
        object
            .light_mut()
            .unwrap()
            .light
            .color
            .set_hsl(0.1, 0.7, 0.5, ColorSpace::LinearSrgb);
    }
    scene.add(&dir_light);

    // lensflares
    let texture_loader = TextureLoader::new();

    let texture_flare0 = texture_loader
        .load(examples_dir().join("textures/lensflare/lensflare0.png"))
        .expect("lensflare0.png");
    let texture_flare3 = texture_loader
        .load(examples_dir().join("textures/lensflare/lensflare3.png"))
        .expect("lensflare3.png");

    texture_flare0.set_color_space(ColorSpace::Srgb);
    texture_flare3.set_color_space(ColorSpace::Srgb);

    let add_light = |h: f64, s: f64, l: f64, x: f64, y: f64, z: f64| {
        let light = PointLight::new(Color::from_hex(0xffffff), 1.5, 2000.0);
        let color = {
            let mut object = light.borrow_mut();
            let light = object.light_mut().unwrap();
            light.decay = 0.0;
            light.light.color.set_hsl(h, s, l, ColorSpace::LinearSrgb);
            let color = light.light.color;
            object.position.set(x, y, z);
            color
        };
        scene.add(&light);

        let lensflare = LensflareMesh::new();
        lensflare.add_element(LensflareElement::new(&texture_flare0, 700.0, 0.0, color));
        let white = Color::from_hex(0xffffff);
        lensflare.add_element(LensflareElement::new(&texture_flare3, 60.0, 0.6, white));
        lensflare.add_element(LensflareElement::new(&texture_flare3, 70.0, 0.7, white));
        lensflare.add_element(LensflareElement::new(&texture_flare3, 120.0, 0.9, white));
        lensflare.add_element(LensflareElement::new(&texture_flare3, 70.0, 1.0, white));
        light.add(&lensflare.mesh);

        (light, lensflare)
    };

    let lights = vec![
        add_light(0.55, 0.95, 0.6, 5000.0, 0.0, -1000.0),
        add_light(0.1, 0.85, 0.65, 0.0, 0.0, -1000.0),
        add_light(0.995, 0.5, 0.95, 5000.0, 5000.0, -1000.0),
    ];

    // renderer

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    //

    let mut controls = FlyControls::new();
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);

    controls.movement_speed = 2500.0;
    controls.roll_speed = PI / 6.0;
    controls.auto_forward = false;
    controls.drag_to_look = false;

    App {
        renderer,
        scene,
        camera,
        controls,
        timer,
        lights,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.timer.update();

    render(app);
}

/// The page's `render()`.
pub fn render(app: &mut App) {
    let delta = app.timer.get_delta();

    app.controls.update(&app.camera.node, delta);
    app.renderer.render(&app.scene, &mut app.camera);

    // The flares' first draw converted their glow's colour — the light's own
    // `Color` in three — to linear (see the module docs).
    for (light, lensflare) in &app.lights {
        if let Some(color) = lensflare.element_color(0) {
            light.borrow_mut().light_mut().unwrap().light.color = color;
        }
    }
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.renderer.set_size(width, height);

    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
}

/// The page drives the camera with `FlyControls`, which the hosts' pointer
/// handling does not speak; they get no orbit controls.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// See [`controls`].
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
}

/// A host's film, never the graded frame: one `delta` step of the page's own
/// `FlyControls` with the pointer resting 60 px right of the centre, which
/// (with `dragToLook` off, as here) yaws the camera slowly right; the pointer
/// goes back to the centre after it, so the page's own `update()` adds
/// nothing.
pub fn film(app: &mut App, delta: f64) -> bool {
    app.controls
        .pointer_move(INNER_WIDTH / 2.0 + 60.0, INNER_HEIGHT / 2.0);
    app.controls.update(&app.camera.node, delta);
    app.controls
        .pointer_move(INNER_WIDTH / 2.0, INNER_HEIGHT / 2.0);
    true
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
        .unwrap_or_else(|| "target/webgpu_lensflares.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
