//! Port of `three.js/examples/webgpu_particles_soft.html`, calling the
//! three-rs API in the same order the page's `init()`, its `PLYLoader`
//! callback and `render()` do.
//!
//! Under the e2e harness the viewport is 800 x 500 at a pixel ratio of 1, and
//! `performance.now()` is pinned, so `time` is 0 on the graded frame and
//! `scaledTime = ( 0 + 20 ) * 0.2 = 4`: each of the fifty sprites stands at
//! `lifeTime = 4 * lifeRange mod 1` of its rise, its own random distance up
//! the column.
//!
//! # What this page is
//!
//! Fifty smoke sprites — one `Sprite` with `count = 50`, its
//! `SpriteNodeMaterial` reading four `range()` buffers — rise around Lucy
//! (`models/ply/binary/Lucy100k.ply`, through `PLYLoader`) on a dark ground
//! under one `SpotLight`, in `FogExp2`. Their opacity is `softParticles()`:
//! the gap between each fragment's view depth and the opaque scene's
//! (`viewportDepthTexture()`, the depth buffer before the transparent pass),
//! over a world-space `distance`, through `contrastCurve`, so a sprite fades
//! where it meets the ground or the statue instead of cutting a hard line.
//!
//! Graded on Metal (TRS7, `metal_rung!`): 0 of 100000 off three's reference,
//! where three's own frame is 0. In TRS6 it was 250, the smoke's puffs the
//! wrong size and turned the wrong way: the renderer filled the four
//! `range()` buffers in the order their bindings were generated, fragment
//! stage first, so the fragment-only `rotateRange` drew the values three
//! gives `scaleRange`, and the other way round. They are now filled in
//! `RangeNode.setup()` order, the vertex flow before the fragment flow
//! (`NodeProgram::range_fill`). With hard particles (`softEnabled = 0`) the
//! TRS6 port was 694, and 4404 before the viewport depth copy kept the pass's
//! sample count (no smoke at all: the copy was skipped under MSAA and read
//! zeros).
//!
//! `new Inspector()` is ported only as the five `Math.random()` draws its
//! `List`s make before the first render fills the `range()` buffers, as in
//! `webgpu_particles` and `webgpu_tsl_galaxy`; its `mode`, `soft distance`
//! and `soft contrast` controls are hidden by `clean-page.js`.

// `resize()` and the controls hooks are for the hosts (`three-rs-pages`, the
// viewer, the web shell).
#![allow(dead_code)]

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::soft_particles::{soft_particles, SoftParticles};
use three_rs::loaders::{PlyLoader, TextureLoader};
use three_rs::materials::{instanced_range, MeshBasicNodeMaterial};
use three_rs::nodes::tsl::{
    float, mix, mod_float, position_local, rotate_uv, texture_uv, time, uniform_value, uv, vec3,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::{
    plane_geometry, AmbientLight, Color, ColorSpace, FogExp2, Mesh, PerspectiveCamera, Renderer,
    RendererParameters, Scene, SpotLight, Sprite, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

/// `smoke.count = 50;`
pub const SMOKE_COUNT: usize = 50;

/// `new Inspector()`'s `Math.random()` draws — see `webgpu_tsl_galaxy`'s
/// `INSPECTOR_RANDOM_DRAWS`: the same five `List`s.
pub const INSPECTOR_RANDOM_DRAWS: usize = 5;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
}

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

/// `color( hex )` — a linear-sRGB `vec3` constant.
fn color(hex: u32) -> NodeRef {
    let c = Color::from_hex(hex);
    vec3(c.r, c.g, c.b)
}

/// The page's `SpriteNodeMaterial`, from `const lifeRange = range( 0.1, 1 );`
/// down to `smokeMaterial.depthWrite = false`.
pub fn smoke_material(map: &three_rs::textures::Texture) -> MeshBasicNodeMaterial {
    // simple smoke particle system

    let count = SMOKE_COUNT;
    let life_range = instanced_range(0.1, 1.0, count);
    let offset_range = instanced_range(
        Vector3::new(-2.0, 0.0, -2.0),
        Vector3::new(2.0, 7.0, 2.0),
        count,
    );

    let speed = float(0.2);
    let scaled_time = time().add(float(20.0)).mul(speed);

    let life_time = mod_float(scaled_time.mul(life_range.clone()), float(1.0));
    let scale_range = instanced_range(6.0, 8.0, count);
    let rotate_range = instanced_range(0.1, 2.0, count);

    let life = life_time.div(life_range);

    let texture_node = texture_uv(map, rotate_uv(uv(), scaled_time.mul(rotate_range)));

    let fade = life
        .smoothstep(float(0.0), float(0.3))
        .mul(life.smoothstep(float(1.0), float(0.7)));

    // soft particles

    let soft_enabled = uniform_value(Type::F32, vec![1.0]); // 0 = hard particles, 1 = soft particles
    let soft_distance = uniform_value(Type::F32, vec![1.0]); // world-space fade distance
    let soft_contrast = uniform_value(Type::F32, vec![2.0]);

    let base_opacity = texture_node.w().mul(fade);

    let smoke_opacity = mix(
        base_opacity.clone(),
        soft_particles(SoftParticles {
            opacity: base_opacity,
            distance: soft_distance,
            contrast: soft_contrast,
            ..SoftParticles::default()
        }),
        soft_enabled,
    );

    let smoke_color = mix(
        color(0x6f6f6f),
        color(0x303030),
        position_local()
            .y()
            .mul(float(0.1))
            .clamp(float(0.0), float(1.0)),
    );

    // instanced sprites

    let mut material = MeshBasicNodeMaterial::sprite();
    material.color_node = Some(smoke_color);
    material.opacity_node = Some(smoke_opacity);
    material.position_node = Some(offset_range.mul(life_time.clone()));
    material.scale_node = Some(scale_range.mul(life_time.max(float(0.3))));
    material.depth_write = false;
    material
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(60.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(6.0, 8.0, 8.0);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.fog = Some(FogExp2::new(Color::from_hex(0x000000), 0.025).into());

    // lights

    scene.add(&AmbientLight::new(Color::from_hex(0xffffff), 0.25));

    let spot_light = SpotLight::new(Color::from_hex(0xffffff), 800.0);
    {
        let mut object = spot_light.borrow_mut();
        object.position.set(10.0, 15.0, 8.0);
        let light = object.light_mut().unwrap();
        // `spotLight.target.position.set( 0, 4, 0 )`: the target is not added
        // to the scene, so its `matrixWorld` is never refreshed from it.
        if let Some(target) = &light.target {
            target.borrow_mut().position.set(0.0, 4.0, 0.0);
        }
        light.angle = 0.5;
        light.penumbra = 0.7;
        light.distance = 0.0;
    }
    scene.add(&spot_light);

    //

    // `loader.load( './models/ply/binary/Lucy100k.ply', function ( geometry ) { … } )`,
    // synchronous here, so the callback's body follows.
    let mut geometry = PlyLoader::new()
        .load(examples_dir().join("models/ply/binary/Lucy100k.ply"))
        .expect("Lucy100k.ply");
    geometry.compute_vertex_normals();

    // `new THREE.MeshStandardMaterial( )`: white, roughness 1, metalness 0.
    let material = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    let mesh = Mesh::new(Rc::new(geometry), material);
    {
        let mut object = mesh.borrow_mut();
        object.position.y = 4.0;
        object.set_rotation(0.0, PI, 0.0);
        object.scale.multiply_scalar(0.005);
    }
    scene.add(&mesh);

    let ground_material = MeshBasicNodeMaterial::standard(Color::from_hex(0x444444), 1.0, 0.0);
    let ground = Mesh::new(Rc::new(plane_geometry(100.0, 100.0, 1, 1)), ground_material);
    ground.borrow_mut().set_rotation(-PI / 2.0, 0.0, 0.0);
    scene.add(&ground);

    // smoke texture

    let map = TextureLoader::new()
        .load(examples_dir().join("textures/opengameart/smoke1.png"))
        .expect("smoke1.png");
    map.set_color_space(ColorSpace::Srgb);

    let smoke = Sprite::new(smoke_material(&map));
    {
        let mut object = smoke.borrow_mut();
        object
            .payload
            .sprite_mut()
            .expect("a Sprite's payload is a sprite")
            .count = SMOKE_COUNT;
        object.frustum_culled = false;
    }
    scene.add(&smoke);

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    // `renderer.inspector = new Inspector();`
    renderer.skip_random_draws(INSPECTOR_RANDOM_DRAWS);

    // controls

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 6.0;
    controls.max_distance = 20.0;
    controls.target.set(0.0, 4.0, 0.0);
    controls.enable_damping = true;
    controls.update(&mut camera, None);

    App {
        renderer,
        scene,
        camera,
        controls,
    }
}

/// The page's `render()`.
pub fn animate(app: &mut App) {
    app.controls.update(&mut app.camera, None);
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

/// The controls and the camera at once, for a host delivering pointer events.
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
        .unwrap_or_else(|| "target/webgpu_particles_soft.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
