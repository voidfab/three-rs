//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_backdrop_water.html`, calling the
//! three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! Michelle dances on an ice pillar standing in shallow water, among a
//! hundred bobbing ice balls. The water is a 50 x 50 box a thousandth thick,
//! a transparent `MeshBasicNodeMaterial` whose `backdropNode` refracts what
//! was drawn before it: two animated Voronoi layers (`voronoi2d`) give its
//! colour and bend the `viewportSharedTexture()` lookup, the bend dropped
//! wherever the depth buffer says the refracted point is in front of the
//! water, and the depth under the surface (`viewportLinearDepth` less the
//! water's own `linearDepth()`) fades the backdrop in from the shore line.
//! The pillar's colour adds `voronoi3d` caustics near the surface. The scene
//! pass is then blurred by its own linear depth (`gaussianBlur` with the
//! depth `remapClamp( .3, .5 )` as its direction): sharp up close, soft far
//! away.
//!
//! **The graded time is zero.** `timer.getDelta()` and `getElapsed()` are 0 on
//! the harness' one frame, so the mixer poses Michelle at her first keyframe,
//! the balls have not turned, and `time` in the noises is 0.
//!
//! **`object.id`.** Each ball's height is `Math.sin( timer.getElapsed() +
//! object.id ) * .3`, so the frame depends on three's `Object3D` ids. Those are
//! a module-level counter that three's own modules have already advanced by
//! eight when the page's `init()` runs (three's dump of the page, run under the
//! harness on the M2 Max, logs the camera as 8 and the balls as 16 to 115).
//! The port's counter counts the port's objects, which are not three's, so the
//! page's ids are carried as [`BALL_FIRST_ID`] plus the ball's index.
//!
//! The controls auto-rotate: `controls.update()` is called once in `init()`
//! and once per frame with no delta, each a turn of `2π / 60 / 60` round the
//! target, so the graded camera has turned twice.
//!
//! `GLTFLoader.load()` is asynchronous on the page, but the harness fires its
//! single RAF only once the network is idle, so Michelle is in the scene for
//! the graded frame; here the load is synchronous and the ordering is the same.
//!
//! The page's `toInspector()` calls only name nodes for the Inspector's panel;
//! they pass their node through, so the port leaves them out, with the
//! Inspector and its one parameter (the floor height slider, whose value
//! `floorPosition.y` is kept).

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::animation::AnimationMixer;
use three_rs::core::ObjectRef;
use three_rs::geometries::{cylinder_geometry, icosahedron_geometry};
use three_rs::loaders::GltfLoader;
use three_rs::nodes::display::{
    gaussian_blur, viewport_depth_texture_at, viewport_linear_depth, viewport_shared_texture,
    viewport_shared_texture_at, GaussianBlurNode, GaussianBlurOptions,
};
use three_rs::nodes::tsl::{
    color, distance, float, linear_depth, linear_depth_of, normal_world, object_position,
    position_world, screen_uv, time, triplanar_texture, vec2_join, voronoi2d, voronoi3d,
};
use three_rs::nodes::NodeRef;
use three_rs::testing::DeterministicRandom;
use three_rs::textures::Wrapping;
use three_rs::{
    box_geometry, pass, Background, Color, ColorSpace, DirectionalLight, Fog, Group,
    HemisphereLight, Mesh, MeshBasicNodeMaterial, MeshStandardNodeMaterial, PassNode,
    PerspectiveCamera, RenderPipeline, Renderer, RendererParameters, Scene, TextureLoader, Timer,
    Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// The first ball's `Object3D.id` on three's page: the counter stands at 8
/// when `init()` runs (the camera), then the scene, the sun, its target and
/// shadow camera, the two hemisphere lights and the group take 9 to 15.
pub const BALL_FIRST_ID: f64 = 16.0;

/// `const count = 100`.
const COUNT: usize = 100;
/// `const scale = 3.5`.
const SCALE: f64 = 3.5;
/// `const column = 10`.
const COLUMN: usize = 10;

pub struct App {
    pub renderer: Renderer,
    /// Shared with `scene_pass`, which renders it.
    pub scene: Rc<RefCell<Scene>>,
    /// Shared with `scene_pass`.
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    /// The page's module-level `mixer`.
    pub mixer: AnimationMixer,
    /// The page's module-level `timer`.
    pub timer: Timer,
    /// The page's module-level `model` (Michelle).
    pub model: ObjectRef,
    /// The page's module-level `objects` group, the hundred balls.
    pub objects: ObjectRef,
    /// The page's module-level `floor` (the pillar).
    pub floor: ObjectRef,
    /// The page's module-level `floorPosition`, the Inspector's one parameter.
    pub floor_position: Vector3,
    pub scene_pass: PassNode,
    /// `gaussianBlur( scenePassColor )`, rendered ahead of the pipeline.
    pub blur: GaussianBlurNode,
    pub render_pipeline: RenderPipeline,
}

/// The water's material: `colorNode`, `backdropNode` and `backdropAlphaNode`
/// as the page builds them, `transparent = true`. `pub` so the WGSL gate can
/// build it.
pub fn water_material() -> MeshBasicNodeMaterial {
    let t = time().mul(0.8);
    let floor_uv = position_world().xz();

    let water_layer0 = voronoi2d(floor_uv.mul(6.0), t.clone());
    let water_layer1 = voronoi2d(floor_uv.mul(3.0), t);

    let water_intensity = water_layer0.mul(water_layer1);
    let water_color = water_intensity
        .mul(1.4)
        .mix(color(0x0487e2), color(0x74ccf4));

    // linearDepth() returns the linear depth of the mesh
    let depth = linear_depth();
    let depth_water = viewport_linear_depth().sub(depth.clone());
    let depth_effect = depth_water.remap_clamp(-0.002, 0.04, 0.0, 1.0);

    let refraction_uv = screen_uv().add(vec2_join(vec![float(0.0), water_intensity.mul(0.1)]));

    // linearDepth( viewportDepthTexture( uv ) ) return the linear depth of the scene
    let depth_test_for_refraction =
        linear_depth_of(viewport_depth_texture_at(refraction_uv.clone())).sub(depth);

    let depth_refraction = depth_test_for_refraction.remap_clamp(0.0, 0.1, 0.0, 1.0);

    let final_uv = depth_test_for_refraction
        .less_than(0.0)
        .select(screen_uv(), refraction_uv);

    let viewport_texture = viewport_shared_texture_at(final_uv);

    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(water_color.clone());
    material.backdrop_node = Some(
        depth_effect
            .mix(
                viewport_shared_texture(),
                viewport_texture.mul(depth_refraction.mix(float(1.0), water_color)),
            )
            .mul(color(0xd3ebf8)),
    );
    material.backdrop_alpha_node = Some(depth_refraction.one_minus());
    material.transparent = true;
    material
}

/// The ice's colour, `triplanarTexture( texture( iceDiffuse ) ).add( color(
/// 0x0066ff ) ).mul( .8 )`.
pub fn ice_color_node(ice_diffuse: &three_rs::Texture) -> NodeRef {
    // `triplanarTexture( texture( iceDiffuse ) )` reads the map from the
    // texture node's `value`; the scale is its default `float( 1 )`.
    triplanar_texture(ice_diffuse, None, None, float(1.0))
        .add(color(0x0066ff))
        .mul(0.8)
}

/// The pillar's colour: the ice with caustics near the surface,
/// `causticFade.mix( iceColorNode, iceColorNode.add( causticNoise ) )`.
pub fn floor_color_node(ice_color_node: NodeRef) -> NodeRef {
    let t = time().mul(0.8);
    let caustic_fade = normal_world().y().mix(
        distance(position_world().y(), float(0.0))
            .one_minus()
            .saturate(),
        float(0.0),
    );

    let caustic_noise = voronoi3d(position_world().mul(6.0), t);

    caustic_fade.mix(ice_color_node.clone(), ice_color_node.add(caustic_noise))
}

pub fn init() -> App {
    let three = three_rs::testing::three_js_dir();

    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.25, 30.0);
    camera.node.borrow_mut().position.set(3.0, 2.0, 4.0);

    let mut scene = Scene::new();
    scene.fog = Some(Fog::new(Color::from_hex(0x0487e2), 7.0, 25.0).into());
    // `scene.backgroundNode = normalWorld.y.mix( color( 0x0487e2 ), color( 0x0066ff ) )`
    scene.background = Some(Background::Node(
        normal_world().y().mix(color(0x0487e2), color(0x0066ff)),
    ));
    camera.look_at(&Vector3::new(0.0, 1.0, 0.0));

    let sun_light = DirectionalLight::new(Color::from_hex(0xFFE499), 5.0);
    {
        let mut object = sun_light.borrow_mut();
        object.position.set(0.5, 3.0, 0.5);
        object.cast_shadow = true;
        let shadow = object.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.map_size.x = 512.0;
        shadow.map_size.y = 512.0;
        shadow.camera.set_near(0.5);
        shadow.camera.set_far(15.0);
        shadow.camera.set_bounds(-1.5, 1.5, 1.5, -1.5);
        shadow.bias = -0.001;
    }

    let water_ambient_light =
        HemisphereLight::new(Color::from_hex(0x333366), Color::from_hex(0x74ccf4), 5.0);
    let sky_ambient_light =
        HemisphereLight::new(Color::from_hex(0x74ccf4), Color::from_hex(0x000000), 1.0);

    scene.add(&sun_light);
    scene.add(&sky_ambient_light);
    scene.add(&water_ambient_light);

    let timer = Timer::new();

    // animated model

    let gltf = GltfLoader::load(three.join("examples/models/gltf/Michelle.glb"))
        .expect("three-rs: Michelle.glb loads");
    let model = gltf.scene.clone();
    let mut meshes = Vec::new();
    model.traverse(&mut |child| {
        if child.borrow().is_mesh() {
            meshes.push(child.clone());
        }
    });
    for child in meshes {
        let mut child = child.borrow_mut();
        child.cast_shadow = true;
        child.receive_shadow = true;
    }

    let mut mixer = AnimationMixer::new(Box::new(gltf.scene_resolver()));
    let action = mixer.clip_action(&gltf.animations[0], None, None);
    mixer.play(action);

    scene.add(&model);

    // objects

    let ice_diffuse = TextureLoader::new()
        .load(three.join("examples/textures/water.jpg"))
        .expect("three-rs: textures/water.jpg");
    ice_diffuse.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
    ice_diffuse.set_color_space(ColorSpace::NoColorSpace);

    let ice_color_node = ice_color_node(&ice_diffuse);

    let geometry = Rc::new(icosahedron_geometry(1.0, 3));
    let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    material.color_node = Some(ice_color_node.clone());

    let objects = Group::new();
    let mut random = DeterministicRandom::new();

    for i in 0..COUNT {
        // `const y = i / column`: a float division, so the rows slant.
        let x = (i % COLUMN) as f64;
        let y = i as f64 / COLUMN as f64;

        let mesh = Mesh::new(geometry.clone(), material.clone());
        {
            let mut object = mesh.borrow_mut();
            object.position.set(x * SCALE, 0.0, y * SCALE);
            let (rx, ry, rz) = (random.next(), random.next(), random.next());
            object.set_rotation(rx, ry, rz);
        }
        objects.add(&mesh);
    }

    objects.borrow_mut().position.set(
        ((COLUMN - 1) as f64 * SCALE) * -0.5,
        -1.0,
        ((COUNT / COLUMN) as f64 * SCALE) * -0.5,
    );

    scene.add(&objects);

    // water

    let water = Mesh::new(
        Rc::new(box_geometry(50.0, 0.001, 50.0, 1, 1, 1)),
        water_material(),
    );
    water.borrow_mut().position.set(0.0, 0.0, 0.0);
    scene.add(&water);

    // floor

    let mut floor_material =
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    floor_material.color_node = Some(ice_color_node.clone());
    let floor = Mesh::new(
        Rc::new(cylinder_geometry(1.1, 1.1, 10.0, 32)),
        floor_material,
    );
    {
        let mut object = floor.borrow_mut();
        object.position.set(0.0, -5.0, 0.0);
        object.receive_shadow = true;
    }
    scene.add(&floor);

    // caustics

    //material.colorNode = colorNode;
    floor
        .borrow_mut()
        .mesh_mut()
        .expect("the floor is a mesh")
        .material
        .as_mut()
        .expect("a mesh material")
        .color_node = Some(floor_color_node(ice_color_node));

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = false;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.shadow_map_enabled = true;

    let mut controls = OrbitControls::new(&mut camera);
    // The canvas the example renders at, standing in for the element's
    // `clientWidth` / `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 1.0;
    controls.max_distance = 10.0;
    controls.max_polar_angle = std::f64::consts::PI * 0.9;
    controls.auto_rotate = true;
    controls.auto_rotate_speed = 1.0;
    controls.target.set(0.0, 0.2, 0.0);
    controls.update(&mut camera, None);

    // gui

    let floor_position = Vector3::new(0.0, 0.2, 0.0);

    // post processing

    let camera_near = camera.near;
    let camera_node = camera.node.clone();
    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));
    let scene_pass = pass(scene.clone(), camera.clone());
    // `scenePass.getTextureNode()` is the pass's `output`, which the blur
    // samples as a texture.
    let scene_pass_depth = scene_pass
        .linear_depth_node("depth")
        .remap_clamp(0.3, 0.5, 0.0, 1.0);

    let water_mask = object_position(&camera_node)
        .y()
        .greater_than(screen_uv().y().sub(0.5).mul(camera_near));

    // `gaussianBlur( scenePassColor )`, three's default sigma 4, with its
    // `directionNode` set after construction; the port takes it at
    // construction, before either is set up.
    let blur = gaussian_blur(
        &scene_pass.texture_named("output"),
        Some(water_mask.select(
            scene_pass_depth,
            scene_pass.linear_depth_node("depth").mul(5.0),
        )),
        4,
        GaussianBlurOptions::default(),
    );
    let scene_pass_color_blurred = blur.node();

    let vignette = distance(screen_uv(), float(0.5))
        .mul(1.35)
        .clamp(0.0, 1.0)
        .one_minus();

    let mut render_pipeline = RenderPipeline::new();
    render_pipeline.output_node = Some(water_mask.select(
        scene_pass_color_blurred.clone(),
        scene_pass_color_blurred.mul(color(0x74ccf4)).mul(vignette),
    ));

    App {
        renderer,
        scene,
        camera,
        controls,
        mixer,
        timer,
        model,
        objects,
        floor,
        floor_position,
        scene_pass,
        blur,
        render_pipeline,
    }
}

/// The page's `animate()`: the timer, the controls, the pillar and Michelle
/// at the floor height, the balls bobbing on their ids, then
/// `renderPipeline.render()`. The blur renders first (three's `updateBefore()`
/// order): its first pass samples the scene pass, which renders the scene on
/// its way.
pub fn animate(app: &mut App) {
    app.timer.update();

    app.controls.update(&mut app.camera.borrow_mut(), None);

    let delta = app.timer.get_delta();

    app.floor.borrow_mut().position.y = app.floor_position.y - 5.0;

    app.mixer.update(delta);

    app.model.borrow_mut().position.y = app.floor_position.y;

    let elapsed = app.timer.get_elapsed();
    for (index, object) in app.objects.children().iter().enumerate() {
        let id = BALL_FIRST_ID + index as f64;
        let mut object = object.borrow_mut();
        object.position.y = (elapsed + id).sin() * 0.3;
        let r = object.rotation;
        object.set_rotation(r.x, r.y + delta * 0.3, r.z);
    }

    app.blur.render(&mut app.renderer);
    app.render_pipeline.render(&mut app.renderer);
}

/// The page's `onWindowResize()`.
///
/// The rung harness never calls this — the graded frame is always
/// 800 x 500 — but the viewer and the browser shell do, so the example
/// owns its own reaction to a resized canvas instead of the host
/// guessing at one.
pub fn resize(app: &mut App, width: f64, height: f64) {
    {
        let mut camera = app.camera.borrow_mut();
        camera.aspect = width / height;
        camera.update_projection_matrix();
    }
    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, which every one of the controls'
/// event handlers needs: the JS holds the camera as `this.object` and Rust
/// cannot, so `pointer_move` and the rest take it as an argument.
pub fn controls_and_camera(
    app: &mut App,
) -> Option<(&mut OrbitControls, std::cell::RefMut<'_, PerspectiveCamera>)> {
    Some((&mut app.controls, app.camera.borrow_mut()))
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
        .unwrap_or_else(|| "target/webgpu_backdrop_water.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
