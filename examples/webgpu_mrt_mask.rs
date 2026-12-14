//! Port of `three.js/examples/webgpu_mrt_mask.html`, calling the three-rs API
//! in the same order the page's `init()` does.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! A glow by MRT mask: the scene pass writes `output` and a second target,
//! `mask`, which is `vec4( 0 )` unless a material's own `mrtNode` says
//! otherwise. Michelle's material writes `output + 1` there and the blue
//! sphere its `output`; the mask is Gaussian-blurred (sigma 20) and added
//! back over the colour at 0.3, under `NeutralToneMapping` at exposure 0.4,
//! with the transform in the graph (`outputColorTransform = false`,
//! `.renderOutput()`).
//!
//! **The graded frame is time zero.** The `Timer`'s first delta is 0 under
//! the pinned clock, so Michelle is at her clip's first keyframe and the
//! spheres' `rotation.y += delta * 0.5` leaves them where they were placed.
//!
//! Differences from the page: the model loads synchronously (the page adds
//! it in the loader's callback, which has run by the time three's grader
//! fires its one `requestAnimationFrame`); the controls' `start` / `end`
//! listeners, which stop and restart the spin while dragging, are a host's
//! business ([`App::rotate`]).

use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::animation::AnimationMixer;
use three_rs::geometries::sphere_geometry;
use three_rs::loaders::GltfLoader;
use three_rs::materials::render_output;
use three_rs::nodes::display::{gaussian_blur, GaussianBlurNode, GaussianBlurOptions};
use three_rs::nodes::mrt;
use three_rs::nodes::tsl::{
    float, output_property, premultiply_alpha, screen_uv, unpremultiply_alpha, vec2, vec4,
    vec4_join,
};
use three_rs::nodes::NodeRef;
use three_rs::{
    pass, Background, Color, Group, Mesh, MeshStandardNodeMaterial, ObjectRef, PassNode,
    PerspectiveCamera, RenderPipeline, Renderer, RendererParameters, Scene, SpotLight, Timer,
    ToneMapping, Vector3,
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
    pub scene: Rc<RefCell<Scene>>,
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    /// The page's `controls`.
    pub controls: OrbitControls,
    /// The page's `spheres` group.
    pub spheres: ObjectRef,
    /// The page's `rotate`: false while the controls are dragged.
    pub rotate: bool,
    pub mixer: AnimationMixer,
    pub timer: Timer,
    pub scene_pass: PassNode,
    pub blur: GaussianBlurNode,
    pub render_pipeline: RenderPipeline,
}

/// `output.renderOutput()` inside the scene pass. With no tone mapping and no
/// colour space of its own, `RenderOutputNode.setup()` takes both from the
/// builder's context, and only the render pipeline's quad puts them there
/// (`outputColorTransform = false`): a scene pass's materials find neither,
/// so it is `NoToneMapping` and `NoColorSpace` — the alpha clamp and the
/// unpremultiply / premultiply pair, nothing else. The pipeline's own
/// `.renderOutput()` then tone-maps and encodes once.
fn pass_render_output(color: NodeRef) -> NodeRef {
    let clamped = vec4_join(vec![color.rgb(), color.a().clamp(float(0.0), float(1.0))]);
    premultiply_alpha(unpremultiply_alpha(clamped))
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.01, 100.0);
    camera.node.borrow_mut().position.set(1.0, 2.0, 3.0);

    let mut scene = Scene::new();
    // `scene.backgroundNode = screenUV.y.mix( color( 0x66bbff ), color(
    // 0x4466ff ) ).mul( .05 )`
    scene.background = Some(Background::Node(
        screen_uv()
            .y()
            .mix(Color::from_hex(0x66bbff), Color::from_hex(0x4466ff))
            .mul(0.05),
    ));
    camera.look_at(&Vector3::new(0.0, 1.0, 0.0));

    // `timer = new THREE.Timer(); timer.connect( document );`
    let timer = Timer::new();

    // lights: `new THREE.SpotLight( 0xffffff, 1 )`, `light.power = 2000`
    // (`SpotLight`'s setter is `intensity = power / PI`), on the camera.
    let light = SpotLight::new(Color::from_hex(0xffffff), 2000.0 / PI);
    camera.node.add(&light);
    scene.add(&camera.node);

    // `loader.load( 'models/gltf/Michelle.glb', … )`, synchronous here.
    let gltf =
        GltfLoader::load(examples_dir().join("models/gltf/Michelle.glb")).expect("Michelle.glb");
    let object = gltf.scene.clone();
    let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver()));

    // `const material = object.children[ 0 ].children[ 0 ].material;
    // material.mrtNode = mrt( { mask: output.add( 1 ) } );` — the glow.
    {
        let child = object.borrow().children[0].borrow().children[0].clone();
        let mut child = child.borrow_mut();
        let mesh = child.mesh_mut().expect("Michelle's first mesh");
        let material = mesh.material.as_mut().expect("its material");
        material.mrt_node = Some(mrt(vec![("mask", output_property().add(1.0))]));
    }

    let action = mixer.clip_action(&gltf.animations[0], None, None);
    mixer.play(action);
    scene.add(&object);

    // spheres

    let geometry = Rc::new(sphere_geometry(0.3, 32, 16));
    let spheres = Group::new();
    scene.add(&spheres);

    let add_sphere = |hex: u32, mask: bool| {
        let distance = 1.0;
        let id = spheres.borrow().children.len();
        let rotation = (id as f64 * 90.0).to_radians();

        let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(hex), 1.0, 0.0);
        if mask {
            material.mrt_node = Some(mrt(vec![("mask", output_property())]));
        }

        let mesh = Mesh::new(geometry.clone(), material);
        mesh.borrow_mut()
            .position
            .set(rotation.cos() * distance, 1.0, rotation.sin() * distance);
        spheres.add(&mesh);
    };
    add_sphere(0x0000ff, true);
    add_sphere(0x00ff00, false);
    add_sphere(0xff0000, false);
    add_sphere(0x00ffff, false);

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Neutral;
    renderer.tone_mapping_exposure = 0.4;

    // post processing

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));

    let scene_pass = pass(scene.clone(), camera.clone());
    scene_pass.set_mrt(mrt(vec![
        ("output", pass_render_output(output_property())),
        // empty as default, custom materials can set this
        ("mask", vec4(0.0, 0.0, 0.0, 0.0)),
    ]));

    let color_pass = scene_pass.texture_node("output");
    let _mask_pass = scene_pass.texture_node("mask");

    // `gaussianBlur( maskPass, 1, 20 )`: `vec2( 1 )` is the direction.
    let blur = gaussian_blur(
        &scene_pass.texture_named("mask"),
        Some(vec2(1.0, 1.0)),
        20,
        GaussianBlurOptions::default(),
    );

    let mut render_pipeline = RenderPipeline::new();
    render_pipeline.output_color_transform = false;
    render_pipeline.output_node = Some(render_output(
        color_pass.add(blur.node().mul(0.3)),
        renderer.tone_mapping,
    ));

    // controls

    let mut controls = OrbitControls::new(&mut camera.borrow_mut());
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, 1.0, 0.0);
    controls.update(&mut camera.borrow_mut(), None);

    App {
        renderer,
        scene,
        camera,
        controls,
        spheres,
        rotate: true,
        mixer,
        timer,
        scene_pass,
        blur,
        render_pipeline,
    }
}

/// The page's `animate()`: the timer, the mixer, the spheres' spin, the blur
/// and one render of the pipeline.
pub fn animate(app: &mut App) {
    app.timer.update();
    let delta = app.timer.get_delta();

    app.mixer.update(delta);

    if app.rotate {
        // `spheres.rotation.y += delta * 0.5`, through the Euler's `onChange`.
        let mut spheres = app.spheres.borrow_mut();
        let r = spheres.rotation;
        spheres.set_rotation(r.x, r.y + delta * 0.5, r.z);
    }

    // The blur first (three's `updateBefore()` order): its horizontal pass
    // samples the scene pass's `mask`, which renders the scene pass on its
    // way; then the pipeline, whose output quad finds both drawn this frame.
    app.blur.render(&mut app.renderer);
    app.render_pipeline.render(&mut app.renderer);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    let mut camera = app.camera.borrow_mut();
    camera.aspect = width / height;
    camera.update_projection_matrix();

    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, which every one of the controls'
/// event handlers needs.
pub fn controls_and_camera(
    app: &mut App,
) -> Option<(&mut OrbitControls, std::cell::RefMut<'_, PerspectiveCamera>)> {
    Some((&mut app.controls, app.camera.borrow_mut()))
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
        .unwrap_or_else(|| "target/webgpu_mrt_mask.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
