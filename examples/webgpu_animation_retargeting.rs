//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_animation_retargeting.html`, calling the
//! three-rs API in the same order the page's module body, `getSource()`,
//! `retargetModel()` and `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. Nothing on the page draws from
//! `Math.random()`.
//!
//! # What this page is
//!
//! Michelle (`models/gltf/Michelle.glb`, dancing on her own clip) on the left
//! and the Soldier (`models/gltf/Soldier.glb`, scaled to 0.01) on the right,
//! dancing the same dance: `SkeletonUtils.retargetClip()` poses the
//! Soldier's skeleton like Michelle's frame by frame through a name map and
//! per-bone `localOffsets` (the Soldier's arms and legs are rotated against
//! Michelle's in their rest pose), and returns the Soldier's own clip of
//! `.bones[ name ]` tracks, which a second mixer plays on the Soldier's
//! `SkinnedMesh`. Under them a reflective floor (`reflector()` as the colour
//! of a transparent `NodeMaterial` at opacity 0.2), over a background that
//! dodges a hue-cycling screen-space vignette with a "light speed" ray
//! pattern drawn from `normalWorldGeometry` (a `Fn` with a layout, so three
//! writes it as a WGSL `fn lightSpeed`).
//!
//! The page awaits both loads before anything else; here they are
//! synchronous, in the same order.
//!
//! **The graded time is zero.** Both mixers advance by a `Timer` connected to
//! `document` and updated inside the RAF; on the one frame the harness
//! renders, `timer.getDelta()` is the delta of the very first update, which
//! is 0, and `time` is pinned at 0 (three's deterministic injection). So
//! Michelle is graded at her clip's first frame, the Soldier at the first
//! frame of the retargeted clip, and every `hue( …, time )` is the identity.
//!
//! The page's `helpers` group (both `SkeletonHelper`s) is invisible unless
//! the Inspector's "show helpers" toggle turns it on; the group is added
//! here, invisible, and the helpers only collect their bones.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::skeleton_utils::{retarget_clip, RetargetOptions, SkeletonSource};
use three_rs::animation::{AnimationClip, AnimationMixer, SceneResolver};
use three_rs::geometries::box_geometry;
use three_rs::helpers::SkeletonHelper;
use three_rs::loaders::{Gltf, GltfLoader};
use three_rs::materials::ToneMapping;
use three_rs::math::math_utils::deg_to_rad;
use three_rs::math::{Euler, Matrix4};
use three_rs::nodes::node::FnDef;
use three_rs::nodes::reflector_node::{reflector, ReflectorParameters};
use three_rs::nodes::tsl::{
    blend_dodge, call, color, distance, float, hue, length, normal_world_geometry, screen_uv,
    shader_fn, time, vec2_join,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::objects::{Background, Skeleton};
use three_rs::{
    Color, DirectionalLight, Group, HemisphereLight, Mesh, MeshBasicNodeMaterial, ObjectRef,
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
/// `SkeletonHelper` collects from Michelle, and the mixer playing the clip
/// on her.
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
    /// The page's `mixer`: the retargeted clip on the Soldier.
    pub mixer: AnimationMixer,
    /// Michelle's scene and the Soldier's.
    pub source_model: ObjectRef,
    pub target_model: ObjectRef,
    /// The page's invisible `helpers` group.
    pub helpers: ObjectRef,
}

/// The page's `lightSpeed` `Fn` (forked from shadertoy 7ly3D1), declared
/// with `setLayout( { name: 'lightSpeed', type: 'vec3', inputs: [ { name:
/// 'suv', type: 'vec2' } ] } )`, so it is one WGSL `fn` per shader:
///
/// ```js
/// const suv = vec2( suv_immutable );
/// const uv = vec2( length( suv ), atan( suv.y, suv.x ) );
/// const offset = float( float( .1 ).mul( sin( uv.y.mul( 10. ).sub( time.mul( .6 ) ) ) )
///     .mul( cos( uv.y.mul( 48. ).add( time.mul( .3 ) ) ) ).mul( cos( uv.y.mul( 3.7 ).add( time ) ) ) );
/// const rays = vec3( vec3( sin( uv.y.mul( 150. ).add( time ) ).mul( .5 ).add( .5 ) )
///     .mul( vec3( sin( uv.y.mul( 80. ).sub( time.mul( 0.6 ) ) ).mul( .5 ).add( .5 ) ) )
///     .mul( vec3( sin( uv.y.mul( 45. ).add( time.mul( 0.8 ) ) ).mul( .5 ).add( .5 ) ) )
///     .mul( vec3( sub( 1., cos( uv.y.add( mul( 22., time ).sub( pow( uv.x.add( offset ), .3 ).mul( 60. ) ) ) ) ) ) )
///     .mul( vec3( uv.x.mul( 2. ) ) ) );
/// return rays;
/// ```
pub fn light_speed(suv: impl Into<NodeRef>) -> NodeRef {
    thread_local! { static CELL: OnceCell<Rc<FnDef>> = const { OnceCell::new() }; }
    let def = CELL.with(|c| {
        c.get_or_init(|| {
            shader_fn(
                Some("lightSpeed"),
                vec![("suv", Type::Vec2)],
                Type::Vec3,
                |args| {
                    let suv = args[0].to_vec2();
                    let uv = vec2_join(vec![length(suv.clone()), suv.y().atan2(suv.x())]);
                    let offset = float(0.1)
                        .mul(uv.y().mul(10.0).sub(time().mul(0.6)).sin())
                        .mul(uv.y().mul(48.0).add(time().mul(0.3)).cos())
                        .mul(uv.y().mul(3.7).add(time()).cos())
                        .to_float();
                    uv.y()
                        .mul(150.0)
                        .add(time())
                        .sin()
                        .mul(0.5)
                        .add(0.5)
                        .to_vec3()
                        .mul(
                            uv.y()
                                .mul(80.0)
                                .sub(time().mul(0.6))
                                .sin()
                                .mul(0.5)
                                .add(0.5)
                                .to_vec3(),
                        )
                        .mul(
                            uv.y()
                                .mul(45.0)
                                .add(time().mul(0.8))
                                .sin()
                                .mul(0.5)
                                .add(0.5)
                                .to_vec3(),
                        )
                        .mul(
                            float(1.0)
                                .sub(
                                    uv.y()
                                        .add(
                                            float(22.0)
                                                .mul(time())
                                                .sub(uv.x().add(offset).pow(0.3).mul(60.0)),
                                        )
                                        .cos(),
                                )
                                .to_vec3(),
                        )
                        .mul(uv.x().mul(2.0).to_vec3())
                        .to_vec3()
                },
            )
        })
        .clone()
    });
    call(&def, vec![suv.into()])
}

pub fn init() -> App {
    let source_gltf =
        GltfLoader::load(examples_dir().join("models/gltf/Michelle.glb")).expect("Michelle.glb");
    let target_gltf =
        GltfLoader::load(examples_dir().join("models/gltf/Soldier.glb")).expect("Soldier.glb");

    //

    // `const timer = new THREE.Timer(); timer.connect( document );`
    let timer = Timer::new();

    // scene

    let mut scene = Scene::new();

    // background

    let colored_vignette = distance(screen_uv(), float(0.5)).mix(
        hue(color(0x0175ad), time().mul(0.1)),
        hue(color(0x02274f), time().mul(0.5)),
    );
    let light_speed_effect = light_speed(normal_world_geometry()).clamp(float(0.0), float(1.0));
    let light_speed_sky = normal_world_geometry()
        .y()
        .remap_clamp(-0.1, 1.0, 0.0, 1.0)
        .mix(float(0.0), light_speed_effect);
    let composed_background = blend_dodge(colored_vignette, light_speed_sky);

    scene.background = Some(Background::Node(composed_background));

    //

    let helpers = Group::new();
    helpers.borrow_mut().visible = false;
    scene.add(&helpers);

    let light = HemisphereLight::new(Color::from_hex(0xe9c0a5), Color::from_hex(0x0175ad), 5.0);
    scene.add(&light);

    let dir_light = DirectionalLight::new(Color::from_hex(0xfff9ea), 4.0);
    dir_light.borrow_mut().position.set(2.0, 5.0, 2.0);
    scene.add(&dir_light);

    let mut camera = PerspectiveCamera::new(40.0, INNER_WIDTH / INNER_HEIGHT, 0.25, 50.0);
    camera.node.borrow_mut().position.set(0.0, 1.0, 4.0);

    let source_model = source_gltf.scene.clone();
    let target_model = target_gltf.scene.clone();

    // add models to scene
    scene.add(&source_model);
    scene.add(&target_model);

    // reposition models
    source_model.borrow_mut().position.x -= 0.8;
    target_model.borrow_mut().position.x += 0.7;

    target_model.borrow_mut().position.z -= 0.1;

    // reajust model
    target_model.borrow_mut().scale.set_scalar(0.01);

    // flip model
    // (three's `rotation.y = …` writes the quaternion too: `set_rotation`.)
    for (model, y) in [
        (&source_model, std::f64::consts::FRAC_PI_2),
        (&target_model, -std::f64::consts::FRAC_PI_2),
    ] {
        let mut model = model.borrow_mut();
        let (x, z) = (model.rotation.x, model.rotation.z);
        model.set_rotation(x, y, z);
    }

    // retarget
    let source = get_source(&source_gltf, &helpers);
    let mixer = retarget_model(&source, &target_model, &helpers);

    // floor
    let reflection = reflector(ReflectorParameters::default());
    reflection
        .target()
        .borrow_mut()
        .rotate_x(-std::f64::consts::FRAC_PI_2);
    scene.add(&reflection.target());

    // `new THREE.NodeMaterial()`: with a `colorNode` and no lighting model the
    // port's unlit material is the same program (`webgpu_multiple_rendertargets`).
    let mut floor_material = MeshBasicNodeMaterial::new();
    floor_material.color_node = Some(reflection.node());
    floor_material.opacity = 0.2;
    floor_material.transparent = true;

    let floor = Mesh::new(
        Rc::new(box_geometry(50.0, 0.001, 50.0, 1, 1, 1)),
        floor_material,
    );
    floor.borrow_mut().receive_shadow = true;

    floor.borrow_mut().position.set(0.0, 0.0, 0.0);
    scene.add(&floor);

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
        helpers,
    }
}

/// The page's `getSource( sourceModel )`.
fn get_source(source_model: &Gltf, helpers: &ObjectRef) -> Source {
    let clip = source_model.animations[0].clone();

    let helper = SkeletonHelper::new(&source_model.scene);
    helpers.add(&helper.node);

    let skeleton = Rc::new(RefCell::new(Skeleton::new(helper.bones.clone(), None)));

    let mut mixer = AnimationMixer::new(Box::new(source_model.scene_resolver()));
    let action = mixer.clip_action(&source_model.animations[0], None, None);
    mixer.play(action);

    Source {
        clip,
        skeleton,
        mixer,
    }
}

/// `new THREE.Matrix4().makeRotationY( THREE.MathUtils.degToRad( deg ) )`.
fn rotation_y(deg: f64) -> Matrix4 {
    let mut m = Matrix4::identity();
    m.make_rotation_y(deg_to_rad(deg));
    m
}

/// The page's `retargetModel( sourceModel, targetModel )`.
fn retarget_model(
    source: &Source,
    target_model: &ObjectRef,
    helpers: &ObjectRef,
) -> AnimationMixer {
    let target_skin = target_model.children()[0].children()[0].clone();

    let target_skel_helper = SkeletonHelper::new(target_model);
    helpers.add(&target_skel_helper.node);

    let rotate_cw45 = rotation_y(45.0);
    let rotate_ccw180 = rotation_y(-180.0);
    let rotate_cw180 = rotation_y(180.0);
    let mut rotate_foot = Matrix4::identity();
    rotate_foot.make_rotation_from_euler(&Euler::new(
        deg_to_rad(45.0),
        deg_to_rad(180.0),
        deg_to_rad(0.0),
    ));

    // offset target bones -> { targetBoneName: offsetMatrix }
    let local_offsets: HashMap<String, Matrix4> = [
        ("mixamorigLeftShoulder", rotate_cw45),
        ("mixamorigRightShoulder", rotate_ccw180),
        ("mixamorigLeftArm", rotate_cw45),
        ("mixamorigRightArm", rotate_ccw180),
        ("mixamorigLeftForeArm", rotate_cw45),
        ("mixamorigRightForeArm", rotate_ccw180),
        ("mixamorigLeftHand", rotate_cw45),
        ("mixamorigRightHand", rotate_ccw180),
        ("mixamorigLeftUpLeg", rotate_cw180),
        ("mixamorigRightUpLeg", rotate_cw180),
        ("mixamorigLeftLeg", rotate_cw180),
        ("mixamorigRightLeg", rotate_cw180),
        ("mixamorigLeftFoot", rotate_foot),
        ("mixamorigRightFoot", rotate_foot),
        ("mixamorigLeftToeBase", rotate_cw180),
        ("mixamorigRightToeBase", rotate_cw180),
    ]
    .into_iter()
    .map(|(name, m)| (name.to_string(), m))
    .collect();

    // Map of target's bone names to source's bone names -> { targetBoneName: sourceBoneName }
    let names: HashMap<String, String> = [
        "mixamorigHips",
        "mixamorigSpine",
        "mixamorigSpine2",
        "mixamorigHead",
        "mixamorigLeftShoulder",
        "mixamorigRightShoulder",
        "mixamorigLeftArm",
        "mixamorigRightArm",
        "mixamorigLeftForeArm",
        "mixamorigRightForeArm",
        "mixamorigLeftHand",
        "mixamorigRightHand",
        "mixamorigLeftUpLeg",
        "mixamorigRightUpLeg",
        "mixamorigLeftLeg",
        "mixamorigRightLeg",
        "mixamorigLeftFoot",
        "mixamorigRightFoot",
        "mixamorigLeftToeBase",
        "mixamorigRightToeBase",
    ]
    .into_iter()
    .map(|name| (name.to_string(), name.to_string()))
    .collect();

    let mut retarget_options = RetargetOptions {
        // specify the name of the source's hip bone.
        hip: "mixamorigHips".to_string(),

        // specify the influence of the source's hip bone.
        // use ( 0, 1, 0 ) to ignore xz hip movement.
        //hip_influence: Vector3::new( 0.0, 1.0, 0.0 ),

        // specify an animation range in seconds.
        //trim: Some( [ 3.0, 4.0 ] ),

        // preserve the scale of the target model
        scale: 1.0 / target_model.borrow().scale.y,

        local_offsets: Some(local_offsets),

        names,

        ..RetargetOptions::default()
    };

    let retargeted_clip = retarget_clip(
        &target_skin,
        &SkeletonSource::Skeleton(source.skeleton.clone()),
        &source.clip,
        &mut retarget_options,
    )
    .expect("the Soldier has a skeleton");

    // Apply the mixer directly to the SkinnedMesh, not any
    // ancestor node, because that's what
    // SkeletonUtils.retargetClip outputs the clip to be
    // compatible with.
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
        .unwrap_or_else(|| "target/webgpu_animation_retargeting.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
