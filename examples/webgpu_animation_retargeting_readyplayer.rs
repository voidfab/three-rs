//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_animation_retargeting_readyplayer.html`,
//! calling the three-rs API in the same order the page's module body,
//! `getSource()`, `retargetModel()` and `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! # What this page is
//!
//! A Mixamo dance (`models/fbx/mixamo.fbx`, read by `FBXLoader`, in
//! centimetres, so scaled to 0.01) on the left and a Ready Player Me avatar
//! (`models/gltf/readyplayer.me.glb`) on the right, dancing the same dance:
//! `SkeletonUtils.retargetClip()` plays the Mixamo clip on the Mixamo
//! skeleton, poses the avatar's skeleton like it frame by frame (bone names
//! mapped by prefixing `mixamorig`), and returns the avatar's own clip of
//! `.bones[ name ]` tracks, which a second mixer plays on the avatar. Under
//! them a reflective floor (`reflector()`) fades out with distance from the
//! centre, over a screen-space gradient background.
//!
//! The page awaits both loads before anything else; here they are
//! synchronous, in the same order.
//!
//! **The graded time is zero.** Both mixers advance by a `Timer` connected to
//! `document` and updated inside the RAF; on the one frame the harness
//! renders, `timer.getDelta()` is the delta of the very first update, which
//! is 0. So both models are graded at the first frame of the clip: the
//! dancer at the clip's time 0 and the avatar at the first frame of the
//! retargeted clip, which `retargetClip` sampled at the same time.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::skeleton_utils::{retarget_clip, RetargetOptions, SkeletonSource};
use three_rs::animation::{AnimationClip, AnimationMixer, SceneResolver};
use three_rs::geometries::box_geometry;
use three_rs::helpers::SkeletonHelper;
use three_rs::loaders::{FbxLoader, GltfLoader};
use three_rs::materials::ToneMapping;
use three_rs::nodes::reflector_node::{reflector, ReflectorParameters};
use three_rs::nodes::tsl::{color, distance, float, position_world, screen_uv, vec2, vec4_join};
use three_rs::objects::{Background, Skeleton};
use three_rs::{
    Color, DirectionalLight, HemisphereLight, Mesh, MeshBasicNodeMaterial, ObjectRef,
    PerspectiveCamera, Renderer, RendererParameters, Scene, Timer,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

/// What the page's `getSource()` returns: the clip, the skeleton a
/// `SkeletonHelper` collects from the FBX, and the mixer playing the clip on
/// the FBX.
pub struct Source {
    pub clip: AnimationClip,
    pub skeleton: Rc<RefCell<Skeleton>>,
    pub mixer: AnimationMixer,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub timer: Timer,
    /// The page's `source`.
    pub source: Source,
    /// The page's `mixer`: the retargeted clip on the avatar.
    pub mixer: AnimationMixer,
    /// The dancer (the FBX group) and the avatar (the glTF scene).
    pub source_model: ObjectRef,
    pub target_model: ObjectRef,
}

pub fn init() -> App {
    let source_fbx = FbxLoader::new()
        .load(examples_dir().join("models/fbx/mixamo.fbx"))
        .expect("mixamo.fbx");
    let target_gltf = GltfLoader::load(examples_dir().join("models/gltf/readyplayer.me.glb"))
        .expect("readyplayer.me.glb");
    let source_model = source_fbx.group.clone();
    let target_model = target_gltf.scene.clone();

    //

    // `const timer = new THREE.Timer(); timer.connect( document );`
    let timer = Timer::new();

    // scene

    let mut scene = Scene::new();

    // background

    let horizontal_effect = screen_uv()
        .x()
        .mix(Color::from_hex(0x13172b), Color::from_hex(0x311649));
    let light_effect = distance(screen_uv(), vec2(0.5, 1.0))
        .one_minus()
        .mul(color(0x0c5d68));

    scene.background = Some(Background::Node(horizontal_effect.add(light_effect)));

    //

    let light = HemisphereLight::new(Color::from_hex(0x311649), Color::from_hex(0x0c5d68), 10.0);
    scene.add(&light);

    let back_light = DirectionalLight::new(Color::from_hex(0xffffff), 10.0);
    back_light.borrow_mut().position.set(0.0, 5.0, -5.0);
    scene.add(&back_light);

    let key_light = DirectionalLight::new(Color::from_hex(0xfff9ea), 4.0);
    key_light.borrow_mut().position.set(3.0, 5.0, 3.0);
    scene.add(&key_light);

    let mut camera = PerspectiveCamera::new(40.0, INNER_WIDTH / INNER_HEIGHT, 0.25, 50.0);
    camera.node.borrow_mut().position.set(0.0, 3.0, 5.0);

    // add models to scene
    scene.add(&source_model);
    scene.add(&target_model);

    // reposition models
    source_model.borrow_mut().position.x -= 0.9;
    target_model.borrow_mut().position.x += 0.9;

    // reajust model - mixamo use centimeters, readyplayer.me use meters
    // (three.js scale is meters)
    source_model.borrow_mut().scale.set_scalar(0.01);

    // retarget
    let source = get_source(&source_fbx);
    let mixer = retarget_model(&source, &target_model);

    // renderer
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Neutral;

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 3.0;
    controls.max_distance = 12.0;
    controls.target.set(0.0, 1.0, 0.0);
    controls.max_polar_angle = std::f64::consts::FRAC_PI_2;

    // floor
    let reflection = reflector(ReflectorParameters::default());
    reflection
        .target()
        .borrow_mut()
        .rotate_x(-std::f64::consts::FRAC_PI_2);
    scene.add(&reflection.target());

    let reflection_mask = distance(position_world().xz(), float(0.0))
        .mul(0.1)
        .clamp(float(0.0), float(1.0))
        .one_minus();

    // `new THREE.NodeMaterial()`: with a `colorNode` and no lighting model the
    // port's unlit material is the same program (`webgpu_multiple_rendertargets`).
    let mut floor_material = MeshBasicNodeMaterial::new();
    floor_material.color_node = Some(vec4_join(vec![reflection.node().xyz(), reflection_mask]));
    floor_material.opacity = 0.2;
    floor_material.transparent = true;

    let floor = Mesh::new(
        Rc::new(box_geometry(50.0, 0.001, 50.0, 1, 1, 1)),
        floor_material,
    );
    floor.borrow_mut().receive_shadow = true;

    floor.borrow_mut().position.set(0.0, 0.0, 0.0);
    scene.add(&floor);

    App {
        renderer,
        scene,
        camera,
        controls,
        timer,
        source,
        mixer,
        source_model,
        target_model,
    }
}

/// The page's `getSource( sourceModel )`.
fn get_source(source_fbx: &three_rs::loaders::Fbx) -> Source {
    let clip = source_fbx.animations[0].clone();

    let helper = SkeletonHelper::new(&source_fbx.group);
    let skeleton = Rc::new(RefCell::new(Skeleton::new(helper.bones.clone(), None)));

    let mut mixer = AnimationMixer::new(Box::new(source_fbx.scene_resolver()));
    let action = mixer.clip_action(&source_fbx.animations[0], None, None);
    mixer.play(action);

    Source {
        clip,
        skeleton,
        mixer,
    }
}

/// The page's `retargetModel( sourceModel, targetModel )`.
fn retarget_model(source: &Source, target_model: &ObjectRef) -> AnimationMixer {
    let target_skin = target_model.children()[0].children()[1].clone();

    let mut retarget_options = RetargetOptions {
        // specify the name of the source's hip bone.
        hip: "mixamorigHips".to_string(),

        // preserve the scale of the target model
        scale: 0.01,

        // use ( 0, 1, 0 ) to ignore xz hip movement.
        //hip_influence: Vector3::new( 0.0, 1.0, 0.0 ),

        // Map of target's bone names to source's bone names -> { targetBoneName: sourceBoneName }
        get_bone_name: Some(Rc::new(|bone: &ObjectRef| {
            Some(format!("mixamorig{}", bone.borrow().name))
        })),

        ..RetargetOptions::default()
    };

    let retargeted_clip = retarget_clip(
        &target_skin,
        &SkeletonSource::Skeleton(source.skeleton.clone()),
        &source.clip,
        &mut retarget_options,
    )
    .expect("the avatar has a skeleton");

    let mut mixer = AnimationMixer::new(Box::new(SceneResolver::new(target_skin)));
    let action = mixer.clip_action(&retargeted_clip, None, None);
    mixer.play(action);

    mixer
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    app.timer.update();

    let delta = app.timer.get_delta();

    app.source.mixer.update(delta);
    app.mixer.update(delta);

    app.controls.update(&mut app.camera, None);

    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `window.onresize`.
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
        .unwrap_or_else(|| "target/webgpu_animation_retargeting_readyplayer.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
