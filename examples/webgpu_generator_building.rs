//! Port of `three.js/examples/webgpu_generator_building.html`, calling the
//! three-rs API in the same order the page's `init()` and `animate()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. The page never calls
//! `Math.random()`: the tower comes from the generator's own mulberry32 on
//! seed 7.
//!
//! # What this page is
//!
//! One procedural skyscraper from [`SkyscraperGenerator`] — 100 m tall on a
//! 34 x 28 m chamfered footprint, 4 m floors, 2.6 m bays and a 1.5 m setback
//! — dressed by [`create_skyscraper_material`]: one
//! `MeshStandardNodeMaterial` reading the baked per-vertex `partId`, with
//! running-bond brickwork, dressed-stone frames and ornament, interior-mapped
//! rooms and shops behind grimy glass, AC units, storefronts and awnings, all
//! weathered from world position. Its masonry colour is a `uniform( Color )`
//! set to `pickBuildingColor( 7 )`.
//!
//! A [`SkyMesh`] (turbidity 8, Rayleigh 3) is both the backdrop and, baked
//! without its sun disc through `PMREMGenerator.fromScene()`, the scene's
//! environment at intensity 0.25. `updateSun()` puts the sun at 17:00 — 36°
//! up, warm — and aims a `DirectionalLight` (2048² shadow map, bias
//! −0.0004) along it; `fitShadowCamera()` fits the light's frustum to the
//! tower and its long ground shadow, which a 2000-unit plane under a
//! [`ShadowNodeMaterial`] (black at 0.35) catches. ACES Filmic at exposure
//! 0.25; `OrbitControls` with damping turn the view slowly about the tower
//! (`autoRotateSpeed` 0.3).
//!
//! The inspector (`renderer.inspector`) and its GUI draw nothing into the
//! frame and are left out; [`generate`] and [`update_sun`] are what its
//! sliders call.
//!
//! [`ShadowNodeMaterial`]: three_rs::ShadowNodeMaterial

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::generators::{
    create_skyscraper_material, pick_building_color, Footprint, SkyscraperGenerator,
    SkyscraperParameters,
};
use three_rs::addons::objects::SkyMesh;
use three_rs::math::math_utils::deg_to_rad;
use three_rs::nodes::node::{SettableValue, Type};
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::uniform_settable;
use three_rs::{
    plane_geometry, Color, DirectionalLight, Mesh, MeshBasicNodeMaterial, ObjectRef,
    PerspectiveCamera, Renderer, RendererParameters, Scene, ShadowNodeMaterial, ToneMapping,
    Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// The page's `parameters`: the GUI's values, which the graded frame renders
/// with.
#[derive(Clone, Copy, Debug)]
pub struct Parameters {
    pub seed: f64,
    pub height: f64,
    pub width: f64,
    pub depth: f64,
    pub floor_height: f64,
    pub bay_width: f64,
    pub chamfer: f64,
    pub setback: f64,
    /// Hours: 6 sunrise, 12 noon, 18 sunset.
    pub time_of_day: f64,
}

impl Default for Parameters {
    fn default() -> Self {
        Self {
            seed: 7.0,
            height: 100.0,
            width: 34.0,
            depth: 28.0,
            floor_height: 4.0,
            bay_width: 2.6,
            chamfer: 5.0,
            setback: 1.5,
            time_of_day: 17.0,
        }
    }
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    /// The page's `generator`, the last [`generate`]'s.
    pub generator: Option<SkyscraperGenerator>,
    /// The page's `building`, the generator's mesh.
    pub building: Option<ObjectRef>,
    /// The page's `material`, shared by every tower `generate()` builds.
    pub material: Option<MeshBasicNodeMaterial>,
    /// `baseColor`, the `uniform( Color )` the material's masonry reads.
    pub base_color: SettableValue,
    pub sky: SkyMesh,
    /// The page's `sunLight`.
    pub sun_light: ObjectRef,
    /// `envScene`, the sky's own scene for `fromScene()`.
    pub env_scene: Scene,
    /// The PMREM `updateSun()` last built, `scene.environment`.
    pub environment: Option<PmremEnvironment>,
    /// `sun`, the current sun direction.
    pub sun: Vector3,
    pub parameters: Parameters,
}

/// `uniform( color )`'s value: the colour's working-space components.
fn rgb(color: &Color) -> Vec<f64> {
    vec![color.r, color.g, color.b]
}

/// `generate()`: drop the old tower, repick the masonry colour from the
/// seed, build a new tower from `parameters` and refit the shadow.
pub fn generate(app: &mut App) {
    if let Some(building) = app.building.take() {
        app.scene.remove(&building);
        // `building.geometry.dispose()` — dropping the mesh releases it.
    }

    // `baseColor.value.setHex( pickBuildingColor( parameters.seed ) )`.
    app.base_color.set(rgb(&Color::from_hex(pick_building_color(
        app.parameters.seed,
    ))));

    let p = app.parameters;
    let mut generator = SkyscraperGenerator::new(
        SkyscraperParameters {
            seed: Some(p.seed),
            total_height: Some(p.height),
            footprint: Some(Footprint {
                width: p.width,
                depth: p.depth,
            }),
            floor_height: Some(p.floor_height),
            bay_width: Some(p.bay_width),
            chamfer_width: Some(p.chamfer),
            setback_depth: Some(p.setback),
            ..SkyscraperParameters::default()
        },
        app.material.clone(),
    );
    let building = generator.build();
    {
        let mut object = building.borrow_mut();
        object.cast_shadow = true;
        object.receive_shadow = true;
    }
    app.scene.add(&building);
    app.building = Some(building);
    app.generator = Some(generator);

    fit_shadow_camera(app);
}

/// `updateSun()`: map the time of day to a sun arc, colour and dim the key
/// light by the air path, re-bake the sky (without its sun disc) into the
/// environment, and refit the shadow.
pub fn update_sun(app: &mut App) {
    // map the time of day to a sun arc: low and warm at dawn / dusk, high and
    // bright at noon, sweeping east → west across the day

    let t = app.parameters.time_of_day;
    let u = (t - 12.0) / 6.0; // -1 at sunrise, 0 at noon, +1 at sunset
    let elevation = (1.0 - u * u).max(0.0) * 72.0; // degrees above the horizon, peaks at noon
    let azimuth = 90.0 - u * 55.0; // the sun swings east → west across the day

    app.sun
        .set_from_spherical_coords(1.0, deg_to_rad(90.0 - elevation), deg_to_rad(azimuth));
    app.sky
        .sun_position
        .set(vec![app.sun.x, app.sun.y, app.sun.z]);

    // physically-motivated key light: the longer air path near the horizon
    // dims and warms it ( the fill dims with it, as the environment is
    // re-baked below )

    let sin_elevation = deg_to_rad(elevation).sin();
    let transmittance = sin_elevation.max(0.0).sqrt(); // 0 at the horizon → 1 at the zenith
    {
        let mut object = app.sun_light.borrow_mut();
        let light = object.light_mut().expect("the sun is a light");
        light
            .light
            .color
            .copy(&Color::from_hex(0xffb072))
            .lerp(&Color::from_hex(0xfff4e8), transmittance);
        light.light.intensity = 6.0 * transmittance; // illuminance perpendicular to the rays
    }

    // re-bake the sky ( without the sun disc ) into the environment map for IBL

    app.sky.show_sun_disc.set(vec![0.0]);
    app.env_scene.add(&app.sky.mesh);
    let environment = PmremEnvironment::from_scene(&mut app.renderer, &mut app.env_scene, 0.0)
        .expect("three-rs: the sky's PMREM");
    // `if ( scene.environment ) scene.environment.dispose()` — dropping the
    // old environment releases it.
    app.scene.environment = Some(environment.handle());
    app.environment = Some(environment);
    app.sky.show_sun_disc.set(vec![1.0]);
    app.scene.add(&app.sky.mesh);

    fit_shadow_camera(app);
}

/// `fitShadowCamera()`: fit the directional light's shadow frustum to the
/// tower and the full ground shadow it casts, so a low sun's long shadow
/// isn't clipped.
pub fn fit_shadow_camera(app: &mut App) {
    let sun = app.sun;
    let height = app.parameters.height;
    let tip_distance = height / sun.y.max(0.05); // shadow tip on the ground
    let center_x = -sun.x * tip_distance * 0.5;
    let center_z = -sun.z * tip_distance * 0.5;

    let radius = js_hypot(app.parameters.width, app.parameters.depth) * 0.5;
    let half = js_hypot(center_x, center_z) + radius + 20.0;
    let distance = half + height; // place the light clear of the whole scene

    let target = {
        let object = app.sun_light.borrow();
        let light = object.light().expect("the sun is a light");
        light.target.clone().expect("a directional light's target")
    };
    target.borrow_mut().position.set(center_x, 0.0, center_z);
    target.update_matrix_world(false);

    let mut object = app.sun_light.borrow_mut();
    object.position.set(
        center_x + sun.x * distance,
        sun.y * distance,
        center_z + sun.z * distance,
    );
    let light = object.light_mut().expect("the sun is a light");
    let shadow = light.shadow.as_mut().expect("a directional light's shadow");
    shadow.camera.set_bounds(-half, half, half, -half);
    shadow.camera.set_near(1.0);
    shadow.camera.set_far(distance * 2.0);
    shadow.camera.update_projection_matrix();
}

/// `Math.hypot()` of two numbers, as V8 computes it: scaled by the larger
/// magnitude, the scaled squares summed with Kahan compensation.
fn js_hypot(a: f64, b: f64) -> f64 {
    let (a, b) = (a.abs(), b.abs());
    let max = a.max(b);
    if max == 0.0 {
        return 0.0;
    }
    let mut sum = 0.0;
    let mut compensation = 0.0;
    for v in [a, b] {
        let r = v / max;
        let summand = r * r - compensation;
        let preliminary = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * max
}

pub fn init() -> App {
    let parameters = Parameters::default();

    let mut renderer_parameters = RendererParameters::default();
    renderer_parameters.antialias = true;
    let mut renderer = Renderer::new(renderer_parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = 0.25;
    renderer.shadow_map_enabled = true;

    // `pmremGenerator = new THREE.PMREMGenerator( renderer )` — the port's
    // `PmremEnvironment::from_scene` owns its generator.

    let mut scene = Scene::new();
    scene.environment_intensity = 0.25; // sky as a soft fill; the sun is the key

    // a physical sky drives both the backdrop and the image-based lighting;
    // updateSun() positions the sun and bakes it into the IBL environment

    let sky = SkyMesh::new();
    sky.mesh.borrow_mut().scale.set_scalar(10000.0);
    sky.turbidity.set(vec![8.0]);
    sky.rayleigh.set(vec![3.0]);
    sky.mie_coefficient.set(vec![0.008]);
    sky.mie_directional_g.set(vec![0.88]);

    // the sky is baked into the environment map from this scene, then moved
    // to the main scene as the backdrop ( see updateSun )
    let env_scene = Scene::new();

    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 20000.0);
    camera.node.borrow_mut().position.set(120.0, 95.0, 155.0);

    let mut controls = OrbitControls::new(&mut camera);
    controls.enable_damping = true;
    controls.target.set(0.0, 58.0, 0.0);
    controls.max_polar_angle = PI * 0.495;
    controls.min_distance = 30.0;
    controls.max_distance = 600.0;
    controls.auto_rotate = true;
    controls.auto_rotate_speed = 0.3;
    controls.update(&mut camera, None);

    // a single directional key aligned with the sky's sun, for the crisp
    // relief shadows the IBL alone can't give

    let sun_light = DirectionalLight::new(Color::from_hex(0xffffff), 1.0);
    let target = {
        let mut object = sun_light.borrow_mut();
        object.cast_shadow = true;
        let light = object.light_mut().expect("the sun is a light");
        let shadow = light.shadow.as_mut().expect("a directional light's shadow");
        shadow.map_size.x = 2048.0;
        shadow.map_size.y = 2048.0;
        shadow.bias = -0.0004;
        light.target.clone().expect("a directional light's target")
    };
    scene.add(&sun_light);
    scene.add(&target);

    let base_color_hex = Color::from_hex(0xc6c0b2);
    // every building takes one flat masonry colour; a uniform lets the seed
    // repick it without recompiling the shared material
    let (base_color_node, base_color) = uniform_settable(Type::Vec3, rgb(&base_color_hex));

    let mut app = App {
        renderer,
        scene,
        camera,
        controls,
        generator: None,
        building: None,
        material: None,
        base_color,
        sky,
        sun_light,
        env_scene,
        environment: None,
        sun: Vector3::default(),
        parameters,
    };

    // place the sun ( sky, IBL, key light and shadow ) for the current time
    update_sun(&mut app);

    // an invisible ground that only catches the tower's shadow, large enough
    // to hold the long shadow the low sun casts
    let mut ground_geometry = plane_geometry(2000.0, 2000.0, 1, 1);
    ground_geometry.rotate_x(-PI / 2.0);
    let ground: ObjectRef = Mesh::new(
        Rc::new(ground_geometry),
        ShadowNodeMaterial::shadow(Color::from_hex(0x000000), 0.35),
    );
    ground.borrow_mut().receive_shadow = true;
    app.scene.add(&ground);

    app.material = Some(create_skyscraper_material(Some(base_color_node)));
    generate(&mut app);

    app
}

/// The page's `animate()`: `controls.update()`, then `renderer.render(
/// scene, camera )`.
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
        .unwrap_or_else(|| "target/webgpu_generator_building.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
