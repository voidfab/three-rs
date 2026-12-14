//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_reflection_blurred.html`, calling the
//! three-rs API in the same order the page's `init()` and `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. Nothing on the page draws from
//! `Math.random()`.
//!
//! # What this page is
//!
//! Michelle (`models/gltf/Michelle.glb`, skinned, dancing on an
//! `AnimationMixer`) on a 50-wide floor that is a blurred mirror, under a
//! hemisphere light and a point light at the origin whose colour is a node:
//! animated rings over `positionWorld`, hue-shifted with `time`. The floor's
//! `colorNode` is the same rings plus its reflection, and the reflection is
//! read three ways:
//!
//! - **the reflector's depth**: `reflector( { resolutionScale: 0.5, depth:
//!   true, bounces: false } )`, so the mirrored camera renders into a
//!   half-size target with a `DepthTexture`, read through
//!   `reflection.getDepthNode()`;
//! - **a sample node**: `sample( ( uv ) => vec4( reflection.sample( uv ).rgb,
//!   reflection.sample( uv ).a * depth.sample( uv ).r ), reflection.uvNode )`
//!   — the reflection masked by its depth, as a function of a uv;
//! - **hashBlur over that node**: forty taps round the reflection's uv, each
//!   a call of the sample node, premultiplied.
//!
//! The floor fades with distance (`rangeFogFactor( 7, 25 ).oneMinus()`, the
//! material is transparent), the background is a hue-shifted blue gradient
//! over `normalWorld.y`, and the renderer tone-maps with
//! `NeutralToneMapping` at exposure 1.3.
//!
//! **The graded time is zero.** The mixer advances by a `Timer` whose first
//! delta is 0, and `time` is pinned at 0 (three's deterministic injection),
//! so Michelle stands at her clip's first frame and every `hue( …, time )`
//! is the identity.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::animation::AnimationMixer;
use three_rs::geometries::{box_geometry, plane_geometry};
use three_rs::loaders::GltfLoader;
use three_rs::materials::{Side, ToneMapping};
use three_rs::nodes::display::{hash_blur_node, HashBlurOptions};
use three_rs::nodes::reflector_node::{reflector, ReflectorParameters};
use three_rs::nodes::tsl::{
    abs, block, color, distance, float, fract, hue, length, max, mix, normal_world, position_world,
    range_fog_factor, sample_at, time, to_var, uniform_value, vec4_join,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::objects::Background;
use three_rs::{
    Color, ColorSpace, HemisphereLight, Mesh, MeshBasicNodeMaterial, ObjectRef, PerspectiveCamera,
    PointLight, Renderer, RendererParameters, Scene, TextureLoader, Timer,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub timer: Timer,
    pub mixer: AnimationMixer,
    /// The page's `model`.
    pub model: ObjectRef,
    /// The page's `floor`, whose material carries the reflector.
    pub floor: ObjectRef,
    /// The page's `floorLight`, whose `colorNode` is the rings.
    pub floor_light: ObjectRef,
    /// The page's `roughness` and `radius` uniforms (the GUI's two sliders).
    pub roughness: NodeRef,
    pub radius: NodeRef,
}

/// The page's `drawCircle` `Fn` (after shadertoy 3tdSRn), inlined as three
/// inlines a `Fn()` without a layout:
///
/// ```js
/// const dist1 = length( pos );
/// dist1.assign( fract( dist1.mul( 5.0 ).sub( fract( timer ) ) ) );
/// const dist2 = dist1.sub( radius );
/// const intensity = pow( radius.div( abs( dist2 ) ), width );
/// return color.rgb.mul( intensity ).mul( power ).mul( max( sub( 0.8, abs( dist2 ) ), 0.0 ) );
/// ```
///
/// `dist1` is assigned to, so it is a variable.
fn draw_circle(
    pos: NodeRef,
    radius: NodeRef,
    width: NodeRef,
    power: NodeRef,
    color: NodeRef,
    timer: NodeRef,
) -> NodeRef {
    let dist1 = to_var(None, length(pos));
    let assign = dist1.assign(fract(dist1.mul(5.0).sub(fract(timer))));
    let dist2 = dist1.sub(radius.clone());
    let intensity = radius.div(abs(dist2.clone())).pow(width);
    let col = color
        .rgb()
        .mul(intensity)
        .mul(power)
        .mul(max(float(0.8).sub(abs(dist2)), float(0.0)));
    block(vec![dist1.clone(), assign], col)
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.25, 30.0);
    camera.node.borrow_mut().position.set(-2.5, 2.0, 2.5);
    camera.look_at(&three_rs::Vector3::new(0.0, 0.4, 0.0));

    let mut scene = Scene::new();
    // `hue( normalWorld.y.mix( 0, color( 0x0066ff ) ).mul( .1 ), time )`
    scene.background = Some(Background::Node(hue(
        normal_world().y().mix(float(0.0), color(0x0066ff)).mul(0.1),
        time(),
    )));

    let water_ambient_light =
        HemisphereLight::new(Color::from_hex(0xffffff), Color::from_hex(0x0066ff), 10.0);
    scene.add(&water_ambient_light);

    // `const timer = new THREE.Timer(); timer.connect( document );`
    let timer = Timer::new();

    // animated model

    let gltf =
        GltfLoader::load(examples_dir().join("models/gltf/Michelle.glb")).expect("Michelle.glb");
    let model = gltf.scene.clone();
    model.children()[0].children()[0].borrow_mut().cast_shadow = true;

    let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver()));
    let action = mixer.clip_action(&gltf.animations[0], None, None);
    mixer.play(action);

    scene.add(&model);

    // textures

    let texture_loader = TextureLoader::new();

    let uv_map = texture_loader
        .load(examples_dir().join("textures/uv_grid_directx.jpg"))
        .expect("uv_grid_directx.jpg");
    uv_map.set_color_space(ColorSpace::Srgb);

    // uv map for debugging

    let mut uv_material = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    uv_material.map = Some(uv_map);
    uv_material.side = Side::Double;

    let uv_mesh = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), uv_material);
    uv_mesh.borrow_mut().position.set(0.0, 1.0, -3.0);
    scene.add(&uv_mesh);

    // circle effect

    let circle_fade_y = position_world().y().mul(0.7).one_minus().max(float(0.0));
    let animated_color = mix(
        color(0x74ccf4),
        color(0x7f00c5),
        distance(position_world().xz(), float(0.0))
            .div(10.0)
            .clamp(float(0.0), float(1.0)),
    );
    let animated_circle = hue(
        draw_circle(
            position_world().xz().mul(0.1),
            float(0.5),
            float(0.8),
            float(0.01),
            animated_color,
            time().mul(0.5),
        )
        .mul(circle_fade_y),
        time(),
    );

    let floor_light = PointLight::new(Color::from_hex(0xffffff), 1.0, 0.0);
    floor_light.borrow_mut().light_mut().unwrap().color_node = Some(animated_circle.mul(50.0));
    scene.add(&floor_light);

    // reflection

    let roughness = uniform_value(Type::F32, vec![0.9]);
    let radius = uniform_value(Type::F32, vec![0.2]);

    // "0.5 is half of the rendering view"
    let mut parameters = ReflectorParameters::default();
    parameters.resolution_scale = 0.5;
    parameters.depth = true;
    parameters.bounces = false;
    let reflection = reflector(parameters);
    let reflection_depth = reflection
        .depth_node()
        .expect("the reflector is made with depth: true");
    reflection
        .target()
        .borrow_mut()
        .rotate_x(-std::f64::consts::FRAC_PI_2);
    scene.add(&reflection.target());

    let mut floor_material = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    floor_material.transparent = true;
    floor_material.color_node = Some({
        // ranges adjustment

        let radius_range = mix(float(0.01), float(0.1), radius.clone()); // range [ 0.01, 0.1 ]
        let roughness_range = mix(float(0.3), float(0.03), roughness.clone()); // range [ 0.03, 0.3 ]

        // mask the sample

        let masked = {
            let uv_node = reflection.uv_node.clone();
            let reflection = reflection.clone();
            let reflection_depth = reflection_depth.clone();
            sample_at(
                move |uv| {
                    let sample = reflection.sample(uv.clone());
                    let mask = reflection_depth.sample(uv);

                    vec4_join(vec![sample.rgb(), sample.w().mul(mask.x())])
                },
                uv_node,
            )
        };

        // blur the reflection

        let mut options = HashBlurOptions::default();
        options.repeats = float(40.0);
        options.premultiplied_alpha = true;
        let reflection_blurred = hash_blur_node(&masked, radius_range, options);

        // reflection composite

        let reflection_mask = reflection_blurred
            .w()
            .mul(reflection_depth.node())
            .remap_clamp(float(0.0), roughness_range, float(0.0), float(1.0));
        let reflection_intensity = 0.1;
        let reflection_mix_factor = reflection_mask.mul(roughness.mul(2.0).min(float(1.0)));
        let reflection_final = mix(
            reflection.node().rgb(),
            reflection_blurred.rgb(),
            reflection_mix_factor,
        )
        .mul(reflection_intensity);

        // mix reflection with animated circle

        let output = animated_circle.add(reflection_final);

        // falloff opacity by distance like an opacity-fog

        let opacity = range_fog_factor(7.0, 25.0).one_minus();

        // final output

        vec4_join(vec![output, opacity])
    });

    let floor = Mesh::new(
        Rc::new(box_geometry(50.0, 0.001, 50.0, 1, 1, 1)),
        floor_material,
    );
    floor.borrow_mut().position.set(0.0, 0.0, 0.0);
    scene.add(&floor);

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Neutral;
    renderer.tone_mapping_exposure = 1.3;

    let mut controls = OrbitControls::new(&mut camera);
    // The canvas the example renders at, standing in for the element's
    // `clientWidth` / `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 1.0;
    controls.max_distance = 10.0;
    controls.max_polar_angle = std::f64::consts::FRAC_PI_2;
    //controls.auto_rotate = true;
    controls.auto_rotate_speed = -0.1;
    controls.target.set(0.0, 0.5, 0.0);
    controls.update(&mut camera, None);

    App {
        renderer,
        scene,
        camera,
        controls,
        timer,
        mixer,
        model,
        floor,
        floor_light,
        roughness,
        radius,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.timer.update();

    app.controls.update(&mut app.camera, None);

    let delta = app.timer.get_delta();

    app.mixer.update(delta);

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
    // does to the page, so that the frame this writes is the frame the rung
    // grades no matter how long `init()` took.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_reflection_blurred.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
