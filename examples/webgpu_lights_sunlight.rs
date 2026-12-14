//! Port of `three.js/examples/webgpu_lights_sunlight.html`, calling the
//! three-rs API in the same order the page's `init()` and `animate()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. The page never calls
//! `Math.random()`: its towers come from `THREE.MathUtils.seededRandom( 6 )`.
//! The clock is pinned, so `timer.getDelta()` is 0 and `controls.update( 0 )`
//! only re-aims the camera along the orientation it already has.
//!
//! # What this page is
//!
//! An avenue in a low evening sun: a [`SunLight`] 10° above the horizon at
//! azimuth 135° casts Cascaded Shadow Maps (two cascades of 2048², fitted to
//! the view out to the page's `far` of 1000) over a 10 000-unit ground, 120
//! thin posts lining the avenue up to the shadow distance and 60 tall towers
//! in two colours beyond them. A [`SkyMesh`] with static clouds and no sun
//! disc fills the background, and `updateSun()` lights the scene with the
//! sky itself: a PMREM of the sky alone is `scene.environment` at intensity
//! 0.5. A `Fog( 500, 4000 )` whose colour, like the sun's, is mixed between
//! dusk and day by the sun's height hazes the far end, and the frame goes
//! through ACES Filmic at exposure 0.6.
//!
//! # Order
//!
//! `renderer.init().then( updateSun )`: the sun, the fog colour and the
//! environment are set after `init()`'s synchronous body has run, and
//! `updateSun()` moves the sky into `sceneEnv` for `fromScene()` and back
//! with `scene.add( sky )`, which puts it last among the scene's children.
//! [`update_sun`] runs at the end of [`init`] for both reasons; the
//! harness's first frame comes after the promise has resolved (three's own
//! screenshot shows the low sun's shadows and the hazy horizon).
//!
//! The inspector (`renderer.inspector`) and its GUI draw nothing into the
//! frame and are left out; the GUI's "show cascades" (off) tints the scene by
//! cascade through `reference( '_cascadeData', … )`, which is not ported.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::{FirstPersonControls, KeyCode, OrbitControls};
use three_rs::addons::lights::SunLight;
use three_rs::addons::objects::SkyMesh;
use three_rs::math::math_utils::{deg_to_rad, seeded_random};
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::{
    box_geometry, plane_geometry, Color, Fog, InstancedMesh, Mesh, MeshStandardNodeMaterial,
    Object3D, ObjectRef, PerspectiveCamera, Renderer, RendererParameters, Scene, Timer,
    ToneMapping,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// The page's `params`: the GUI's values, which the graded frame renders
/// with.
#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub show_cascades: bool,
    /// The maximum shadow distance, `sunLight.shadow.camera.far`.
    pub far: f64,
    /// One cascade's `shadow.mapSize`.
    pub resolution: f64,
    /// Degrees.
    pub azimuth: f64,
    /// Degrees above the horizon.
    pub elevation: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            show_cascades: false,
            far: 1000.0,
            resolution: 2048.0,
            azimuth: 135.0,
            elevation: 10.0,
        }
    }
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    /// The page's `controls`.
    pub controls: FirstPersonControls,
    /// The page's module-level `timer`.
    pub timer: Timer,
    /// The page's `sunLight`.
    pub sun_light: ObjectRef,
    pub sky: SkyMesh,
    /// `sceneEnv`, the sky's own scene for `fromScene()`.
    pub scene_env: Scene,
    /// `renderTarget`, the PMREM `updateSun()` last built.
    pub environment: Option<PmremEnvironment>,
    pub params: Params,
}

/// `_sunDay`, `_sunDusk`, `_fogDay`, `_fogDusk`.
fn palette() -> (Color, Color, Color, Color) {
    (
        Color::from_hex(0xfff2e3),
        Color::from_hex(0xff8a3d),
        Color::from_hex(0xd8e2ea),
        Color::from_hex(0xd9a273),
    )
}

/// `updateSun()`: place the sun by `params`, warm and dim it towards the
/// horizon, tint the fog the same way, point the sky's sun at it and rebuild
/// `scene.environment` from the sky alone.
pub fn update_sun(app: &mut App) {
    let (sun_day, sun_dusk, fog_day, fog_dusk) = palette();

    let mut position = three_rs::Vector3::default();
    position.set_from_spherical_coords(
        1.0,
        deg_to_rad(90.0 - app.params.elevation),
        deg_to_rad(app.params.azimuth),
    );

    // the sun light warms up and fades towards the horizon

    let daylight = (app.params.elevation / 30.0).min(1.0);

    {
        let mut object = app.sun_light.borrow_mut();
        object.position = position;
        let light = object.light_mut().expect("the sun is a light");
        light.light.color.lerp_colors(&sun_dusk, &sun_day, daylight);
        light.light.intensity = 3.0 + daylight * 2.0;
    }

    if let Some(three_rs::SceneFog::Linear(fog)) = app.scene.fog.as_mut() {
        fog.color.lerp_colors(&fog_dusk, &fog_day, daylight);
    }

    app.sky
        .sun_position
        .set(vec![position.x, position.y, position.z]);

    // light the scene with the sky itself

    // `if ( renderTarget !== undefined ) renderTarget.dispose()` — dropping
    // the old environment releases it.
    app.environment = None;

    app.scene_env.add(&app.sky.mesh);
    let environment = PmremEnvironment::from_scene(&mut app.renderer, &mut app.scene_env, 0.0)
        .expect("three-rs: the sky's PMREM");
    app.scene.add(&app.sky.mesh);

    app.scene.environment = Some(environment.handle());
    app.environment = Some(environment);
}

pub fn init() -> App {
    let params = Params::default();

    let mut scene = Scene::new();
    scene.fog = Some(Fog::new(Color::from_hex(0x000000), 500.0, 4000.0).into());
    scene.environment_intensity = 0.5;

    let mut camera = PerspectiveCamera::new(60.0, INNER_WIDTH / INNER_HEIGHT, 0.5, 5000.0);
    camera.node.borrow_mut().position.set(60.0, 8.0, 0.0);
    camera.look_at(&three_rs::Vector3::new(-60.0, 8.0, 0.0));

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    SunLight::register_node();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.shadow_map_enabled = true;
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = 0.6;

    let mut controls = FirstPersonControls::new(&camera.node);
    controls.movement_speed = 40.0;
    controls.look_speed = 0.2;

    let timer = Timer::new();
    // `const pmremGenerator = new THREE.PMREMGenerator( renderer )` — the
    // port's `PmremEnvironment::from_scene` owns its generator.
    let scene_env = Scene::new();

    // sky and sun

    let sky = SkyMesh::new();
    sky.mesh.borrow_mut().scale.set_scalar(9000.0);
    scene.add(&sky.mesh);

    sky.turbidity.set(vec![3.0]);
    sky.rayleigh.set(vec![2.0]);
    sky.cloud_speed.set(vec![0.0]); // keep the clouds static, like the WebGL version
    sky.show_sun_disc.set(vec![0.0]); // the sun is represented by the light

    let sun_light = SunLight::new(Color::from_hex(0xffffff), 1.0);
    {
        let mut object = sun_light.borrow_mut();
        object.cast_shadow = true;
        let light = object.light_mut().expect("the sun is a light");
        let shadow = light.shadow.as_mut().expect("a SunLightShadow");
        shadow.camera.set_far(params.far); // maximum shadow distance
        shadow.map_size.x = params.resolution;
        shadow.map_size.y = params.resolution;
        shadow.normal_bias = 0.05;
    }
    scene.add(&sun_light);

    // ground

    let ground_material = MeshStandardNodeMaterial::standard(Color::from_hex(0xa39f8e), 1.0, 0.0);
    let ground = Mesh::new(
        Rc::new(plane_geometry(10000.0, 10000.0, 1, 1)),
        ground_material,
    );
    {
        let mut object = ground.borrow_mut();
        object.set_rotation(-PI / 2.0, 0.0, 0.0);
        object.receive_shadow = true;
    }
    scene.add(&ground);

    let mut dummy = Object3D::default();

    // an avenue of thin posts shows the shadow resolution from up close
    // all the way down to the shadow distance

    let posts = InstancedMesh::new(
        Rc::new(box_geometry(1.0, 10.0, 1.0, 1, 1, 1)),
        MeshStandardNodeMaterial::standard(Color::from_hex(0x475161), 1.0, 0.0),
        120,
    );
    {
        let mut object = posts.borrow_mut();
        object.cast_shadow = true;
        object.receive_shadow = true;
    }
    scene.add(&posts);

    for i in 0..60 {
        for side in [-1.0, 1.0] {
            dummy
                .position
                .set(30.0 - f64::from(i) * 17.0, 5.0, side * 13.0);
            dummy.update_matrix();
            let index = i as usize * 2 + ((side + 1.0) / 2.0) as usize;
            posts.borrow_mut().set_matrix_at(index, &dummy.matrix);
        }
    }

    // towers for large shadows in the distance

    let towers = InstancedMesh::new(
        Rc::new(box_geometry(10.0, 1.0, 10.0, 1, 1, 1)),
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0),
        60,
    );
    {
        let mut object = towers.borrow_mut();
        object.cast_shadow = true;
        object.receive_shadow = true;
    }
    scene.add(&towers);

    let tower_colors = [Color::from_hex(0x08d9d6), Color::from_hex(0xff2e63)];

    // `THREE.MathUtils.seededRandom( 6 )` — reseeds, and its value is dropped.
    seeded_random(Some(6.0));
    let random = || seeded_random(None);

    for i in 0..30 {
        for side in [-1.0, 1.0] {
            let height = 20.0 + random() * 40.0;

            // The arguments are evaluated left to right, as in the JS.
            let x = -40.0 - f64::from(i) * 32.0 - random() * 10.0;
            let z = side * (38.0 + random() * 55.0);
            dummy.position.set(x, height / 2.0, z);
            dummy.scale.y = height;
            dummy.update_matrix();

            let index = i as usize * 2 + ((side + 1.0) / 2.0) as usize;
            let mut object = towers.borrow_mut();
            object.set_matrix_at(index, &dummy.matrix);
            object.set_color_at(
                index,
                &tower_colors[(i as usize + ((side + 1.0) / 2.0) as usize) % 2],
            );
        }
    }

    let mut app = App {
        renderer,
        scene,
        camera,
        controls,
        timer,
        sun_light,
        sky,
        scene_env,
        environment: None,
        params,
    };

    // `renderer.init().then( updateSun )` — after the rest of `init()`; see
    // the module comment.
    update_sun(&mut app);

    app
}

/// The page's `animate()`: the timer, `controls.update( delta )`, then
/// `renderer.render( scene, camera )`.
pub fn animate(app: &mut App) {
    app.timer.update();
    let delta = app.timer.get_delta();
    app.controls.update(&app.camera.node, delta);
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's resize handler.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// The example's orbit controls, for a host that has a pointer. `None`: the
/// page drives a `FirstPersonControls` ([`App::controls`]), which the hosts'
/// orbit hook does not take.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// The orbit controls and the camera at once. `None`, as [`controls`].
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
}

/// A host's film, never the graded frame: one `delta` step of the page's own
/// `FirstPersonControls` with W held — the page's "WASD to move" — a walk
/// down the avenue, the posts' and towers' shadows passing from the near
/// cascade into the far one; the key is let go after it, so the page's own
/// `update()` only eases the walk down.
pub fn film(app: &mut App, delta: f64) -> bool {
    app.controls.key_down(KeyCode::KeyW);
    app.controls.update(&app.camera.node, delta);
    app.controls.key_up(KeyCode::KeyW);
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
        .unwrap_or_else(|| "target/webgpu_lights_sunlight.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
