//! Port of `three.js/examples/webgpu_custom_fog.html`, calling the three-rs
//! API in the same order the page's `init()` and `animate()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. The page never calls
//! `Math.random()`: the terrain and the forest come from the generators' own
//! mulberry32 streams. The clock is pinned, so `timer.getDelta()` is 0,
//! `controls.update( 0 )` only re-aims the camera along the orientation
//! `lookAt()` gave it, and the fog's `time` (`uniform( 0 ).onFrameUpdate(
//! frame => frame.time )`, the page's spelling of a `TimerNode`) is 0.
//!
//! # What this page is
//!
//! A mountain valley in low golden-hour sun, a band of cloud lying in it:
//!
//! * **A [`TerrainGenerator`] range**, 900 units across on a 512² grid, its
//!   heights a domain-warped, erosion-damped fractal relaxed by thermal
//!   erosion, shaded grass, forest, rock and snow by altitude and slope.
//! * **A [`ForestGenerator`] of 500 000 trees** on it in one instanced draw,
//!   each a lumpy icosphere, culled stochastically past 300 units from the
//!   camera and gone by 620.
//! * **The fog** is the page's own node: a two-octave `triNoise3D` haze that
//!   is solid below `y = -20`, gone by about `y = 55`, its top lifted and
//!   dropped by the noise, times a `densityFogFactor` distance haze, in the
//!   ground colour; the background is the same ground colour blending to the
//!   sky colour up the view direction.
//! * **The light**: a [`SkyMesh`] with no sun disc, baked into a PMREM that is
//!   `scene.environment` at 0.16 (it is never drawn), and one
//!   `DirectionalLight` along the sky's sun, 11° high at azimuth 150°, warm
//!   and casting a 4096² shadow over 840 units. ACES Filmic at exposure 0.62.
//!
//! `sunLight.shadow.autoUpdate = false` with `needsUpdate = true` renders the
//! shadow map once, on the first frame; the port's shadow map renders every
//! frame, which for the one graded frame is the same map. The inspector
//! (`renderer.inspector`) and its GUI draw nothing into the frame and are
//! left out.

use three_rs::addons::controls::{FirstPersonControls, KeyCode, OrbitControls};
use three_rs::addons::generators::{
    ForestGenerator, ForestParameters, TerrainGenerator, TerrainParameters,
};
use three_rs::addons::objects::SkyMesh;
use three_rs::math::math_utils::deg_to_rad;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    color, density_fog_factor, fog, mix, normal_world, position_world, time, tri_noise_3d,
    uniform_settable,
};
use three_rs::nodes::Type;
use three_rs::objects::Background;
use three_rs::{
    Color, DirectionalLight, ObjectRef, PerspectiveCamera, Renderer, RendererParameters, Scene,
    Timer, ToneMapping, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// The page's `parameters`.
#[derive(Clone, Copy, Debug)]
pub struct Params {
    /// Sun height above the horizon, in degrees (low = golden hour).
    pub elevation: f64,
    /// Sun compass direction, in degrees.
    pub azimuth: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            elevation: 11.0,
            azimuth: 150.0,
        }
    }
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: FirstPersonControls,
    pub timer: Timer,
    pub terrain: TerrainGenerator,
    pub forest: ForestGenerator,
    pub terrain_group: ObjectRef,
    pub forest_group: ObjectRef,
    pub sky: SkyMesh,
    pub sun_light: ObjectRef,
    /// `envScene`, the sky alone, baked into the environment.
    pub env_scene: Scene,
    /// `envRenderTarget`.
    pub environment: Option<PmremEnvironment>,
    pub params: Params,
}

/// `updateSun()`: aligns the sky and the key light (warm and dim near the
/// horizon), then re-bakes the sky into the IBL environment.
pub fn update_sun(app: &mut App) {
    let elevation = app.params.elevation;

    let mut sun = Vector3::default();
    sun.set_from_spherical_coords(
        1.0,
        deg_to_rad(90.0 - elevation),
        deg_to_rad(app.params.azimuth),
    );
    app.sky.sun_position.set(vec![sun.x, sun.y, sun.z]);

    // the longer air path near the horizon dims and warms the sun. it stays
    // far brighter than the sky fill, so it reads as the key and casts firm
    // shadows
    let transmittance = deg_to_rad(elevation).sin().max(0.0).sqrt();
    {
        let mut object = app.sun_light.borrow_mut();
        let mut position = sun;
        position.multiply_scalar(900.0);
        object.position = position;
        let light = object.light_mut().expect("the sun is a light");
        // `sunLight.color.set( 0xff7a2f ).lerp( new THREE.Color( 0xfff2e0 ),
        // transmittance )`: deep orange → warm white.
        let mut sun_color = Color::from_hex(0xff7a2f);
        sun_color.lerp(&Color::from_hex(0xfff2e0), transmittance);
        light.light.color = sun_color;
        light.light.intensity = 11.0 * transmittance + 0.3;
    }

    // `pmremGenerator.fromScene( envScene, 0, 0.1, 100, { renderTarget } )`.
    app.environment = None;
    let environment = PmremEnvironment::from_scene(&mut app.renderer, &mut app.env_scene, 0.0)
        .expect("three-rs: the sky's PMREM");
    app.scene.environment = Some(environment.handle());
    app.environment = Some(environment);
}

pub fn init() -> App {
    let params = Params::default();

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.tone_mapping_exposure = 0.62;
    renderer.shadow_map_enabled = true;

    let camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 20000.0);
    camera.node.borrow_mut().position.set(-50.0, 88.0, 230.0);

    let mut scene = Scene::new();
    // a dim, cool sky fill so the warm sun stays the key and shadows read
    scene.environment_intensity = 0.16;

    // a physical sky, used only to bake the image-based lighting (it is not
    // the visible background — the fog gradient below is); elevation /
    // azimuth move the sun

    let sky = SkyMesh::new();
    sky.mesh.borrow_mut().scale.set_scalar(10000.0);
    sky.turbidity.set(vec![12.0]);
    sky.rayleigh.set(vec![2.0]);
    sky.mie_coefficient.set(vec![0.005]);
    sky.mie_directional_g.set(vec![0.88]);

    let env_scene = Scene::new();
    sky.show_sun_disc.set(vec![0.0]);
    env_scene.add(&sky.mesh);

    // custom fog. an animated, two-octave triNoise3D haze that settles into
    // the valley as a level band: solid below `fogBase` (down under the
    // mountains) and fading out by `fogTop` (around mid-height), so the peaks
    // rise clear above it. the band sits at a fixed altitude whatever the
    // distance, and the noise wobbles its top edge and drifts it through
    // world space, so it reads as slow-moving cloud. (the peaks reach ~130)

    let sky_color = color(0xf0f5f5);
    let ground_color = color(0xd0dee7);

    // world-y the fog is solid below (the valley floor)
    let (fog_base, _) = uniform_settable(Type::F32, vec![-20.0]);
    // world-y the fog fades out by (mid-mountain)
    let (fog_top, _) = uniform_settable(Type::F32, vec![55.0]);
    // distance haze, so the far peaks dissolve into the same grey
    let (haze, _) = uniform_settable(Type::F32, vec![0.0012]);

    // `uniform( 0 ).onFrameUpdate( ( frame ) => frame.time )`: the frame's
    // time, which is what `time` is.
    let frame_time = time();

    let fog_noise_a = tri_noise_3d(position_world().mul(0.005), 0.2, &frame_time);
    let fog_noise_b = tri_noise_3d(position_world().mul(0.01), 0.2, frame_time.mul(1.2));

    let fog_noise = fog_noise_a.add(fog_noise_b);

    // the noise lifts and drops the top of the band so it breaks into wisps
    let top = fog_top.add(fog_noise.sub(0.7).mul(22.0));
    let ground_fog_area = top
        .sub(position_world().y())
        .div(top.sub(&fog_base))
        .saturate()
        .mul(0.98);

    // the valley band plus a distance haze, so the far peaks dissolve into
    // the grey too
    let fog_area = ground_fog_area
        .one_minus()
        .mul(density_fog_factor(haze).one_minus())
        .one_minus();

    scene.fog_node = Some(fog(&ground_color, fog_area));
    // `normalWorld.y.max( 0 ).mix( groundColor, skyColor )`.
    scene.background = Some(Background::Node(mix(
        &ground_color,
        &sky_color,
        normal_world().y().max(0.0),
    )));

    // terrain + forest

    let mut terrain = TerrainGenerator::new(TerrainParameters {
        seed: 1,
        size: 900.0,
        segments: 512,
        frequency: 0.0065,
        height_scale: 150.0,
        erosion: 0.7,
        valley_bias: 1.2,
        ..TerrainParameters::default()
    });

    let mut forest = ForestGenerator::new(ForestParameters {
        count: 500_000,
        cast_shadow: true,
        ..ForestParameters::default()
    });

    // `generate()`.
    let terrain_group = terrain.build();
    let forest_group = forest.build(&terrain);
    scene.add(&terrain_group);
    scene.add(&forest_group);

    // a single directional key aligned with the sky's sun, for the crisp
    // relief shadows the sky fill alone can't give. its colour, intensity and
    // position — and the baked environment — are set by updateSun()

    let sun_light = DirectionalLight::new(Color::from_hex(0xffffff), 1.0);
    {
        let mut object = sun_light.borrow_mut();
        object.cast_shadow = true;
        let light = object.light_mut().expect("the sun is a light");
        let shadow = light.shadow.as_mut().expect("a DirectionalLightShadow");
        shadow.camera.set_bounds(-420.0, 420.0, 420.0, -420.0);
        shadow.camera.set_near(200.0);
        shadow.camera.set_far(1800.0);
        shadow.map_size.x = 4096.0;
        shadow.map_size.y = 4096.0;
        shadow.bias = -0.0004;
        shadow.normal_bias = 0.15;
    }
    scene.add(&sun_light);

    // controls

    let timer = Timer::new();

    let mut controls = FirstPersonControls::new(&camera.node);
    controls.movement_speed = 20.0;
    controls.look_speed = 0.2;
    // face across the valley
    controls.look_at(&camera.node, &Vector3::new(0.0, 5.0, -120.0));

    let mut app = App {
        renderer,
        scene,
        camera,
        controls,
        timer,
        terrain,
        forest,
        terrain_group,
        forest_group,
        sky,
        sun_light,
        env_scene,
        environment: None,
        params,
    };

    update_sun(&mut app);

    app
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.timer.update();
    let delta = app.timer.get_delta();
    app.controls.update(&app.camera.node, delta);

    // drives the forest cull
    let position = app.camera.node.borrow().position;
    app.forest.set_camera_position(&position);

    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `resize()`.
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
/// `FirstPersonControls` with W held — the page's "WASD to move" — a glide
/// across the valley over the cloud, the forest's cull band moving with the
/// camera; the key is let go after it, so the page's own `update()` only
/// eases the glide down.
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
        .unwrap_or_else(|| "target/webgpu_custom_fog.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
