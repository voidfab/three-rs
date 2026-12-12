//! Port of `three.js/examples/webgpu_cubemap_adjustments.html`, calling the
//! three-rs API in the same order the page's `init()` and `render()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. The page draws from
//! `Math.random()` not at all and its graph reads no clock.
//!
//! # What this page is
//!
//! DamagedHelmet between a mirror sphere and a rough metal sphere, lit and
//! backed by one hand-built environment graph over **two** equirectangular
//! HDRs:
//!
//! ```js
//! const getEnvironmentNode = ( reflectNode, positionNode ) => {
//!     const custom1UV = reflectNode.xyz.mul( uniform( rotateY1Matrix ) );
//!     const custom2UV = reflectNode.xyz.mul( uniform( rotateY2Matrix ) );
//!     const mixCubeMaps = mix( pmremTexture( hdr1Texture, custom1UV ),
//!         pmremTexture( hdr2Texture, custom2UV ), positionNode.y.add( mixNode ).clamp() );
//!     const proceduralEnv = mix( mixCubeMaps, normalWorld, proceduralNode );
//!     const intensityFilter = proceduralEnv.mul( intensityNode );
//!     const hueFilter = hue( intensityFilter, hueNode );
//!     return saturation( hueFilter, saturationNode );
//! };
//! scene.environmentNode = getEnvironmentNode( reflectVector, positionWorld );
//! scene.backgroundNode = getEnvironmentNode( positionWorldDirection, positionLocal )
//!     .context( { getTextureLevel: () => blurNode } );
//! ```
//!
//! Each `pmremTexture()` is given its UV, so a context's `getUV()` never
//! reaches it (`PMREMNode.setup()` asks the context only when `uvNode` is
//! null): the lighting's radiance and irradiance reads both sample along the
//! material's `reflectVector`, at the context's level (the roughness, or 1
//! for the irradiance). The port's [`EnvironmentNode`] hands its closure the
//! context's UV and level; the closure takes the level and keeps its own
//! UV, which is that rule. The environment's sky is the same graph along the
//! background sphere's `positionWorldDirection`, read at `blurNode` (0).
//!
//! `reference( name, 'float', adjustments )` reads a plain object's field
//! each frame; `reference` has no port yet (`docs/parity.md`), so each is a
//! settable uniform holding the field's value. The inspector's sliders are
//! GUI and are left out.

use three_rs::addons::controls::OrbitControls;
use three_rs::loaders::{GltfLoader, HdrLoader};
use three_rs::materials::environment::EnvironmentNode;
use three_rs::materials::ToneMapping;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    hue, mix, normal_world, position_local, position_world, position_world_direction,
    reflect_vector, saturation, uniform_settable, uniform_value,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::objects::Background;
use three_rs::textures::MinFilter;
use three_rs::{
    sphere_geometry, Color, Matrix4, Mesh, MeshStandardNodeMaterial, PerspectiveCamera, Renderer,
    RendererParameters, Scene,
};

use std::rc::Rc;

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

/// The page's `adjustments` object, as the uniforms `reference()` makes of
/// its fields.
pub struct Adjustments {
    pub mix: SettableValue,
    pub procedural: SettableValue,
    pub intensity: SettableValue,
    pub hue: SettableValue,
    pub saturation: SettableValue,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub hdr1: PmremEnvironment,
    pub hdr2: PmremEnvironment,
    pub adjustments: Adjustments,
    /// `blurNode`, `uniform( 0 )`.
    pub blur: SettableValue,
}

/// `uniform( matrix4 )` over an identity `new THREE.Matrix4()`.
fn matrix_uniform() -> NodeRef {
    let identity = Matrix4::identity();
    uniform_value(Type::Mat4, identity.elements.to_vec())
}

pub fn init() -> App {
    let initial_distance = 2.0;
    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 0.25, 20.0);
    camera.node.borrow_mut().position.set(
        -1.8 * initial_distance,
        0.6 * initial_distance,
        2.7 * initial_distance,
    );

    let mut scene = Scene::new();

    let hdr = |name: &str| {
        let texture = HdrLoader::new()
            .load(examples_dir().join("textures/equirectangular").join(name))
            .unwrap();
        // `hdrTexture.mapping = THREE.EquirectangularReflectionMapping;
        // hdrTexture.generateMipmaps = true; hdrTexture.minFilter =
        // THREE.LinearMipmapLinearFilter;`
        texture.set_generate_mipmaps(true);
        texture.set_min_filter(MinFilter::LinearMipmapLinear);
        texture
    };
    let hdr1_texture = hdr("pedestrian_overpass_1k.hdr");
    let hdr2_texture = hdr("752-hdri-skies-com_1k.hdr");
    let hdr1 = PmremEnvironment::from_equirectangular(&hdr1_texture);
    let hdr2 = PmremEnvironment::from_equirectangular(&hdr2_texture);

    let (mix_node, mix_value) = uniform_settable(Type::F32, vec![0.0]);
    let (procedural_node, procedural) = uniform_settable(Type::F32, vec![0.0]);
    let (intensity_node, intensity) = uniform_settable(Type::F32, vec![1.0]);
    let (hue_node, hue_value) = uniform_settable(Type::F32, vec![0.0]);
    let (saturation_node, saturation_value) = uniform_settable(Type::F32, vec![1.0]);

    let rotate_y1_matrix = matrix_uniform();
    let rotate_y2_matrix = matrix_uniform();

    let (pmrem1, pmrem2) = (hdr1.handle(), hdr2.handle());
    let get_environment_node =
        move |reflect_node: NodeRef, position_node: NodeRef, level: NodeRef| {
            let custom1_uv = reflect_node.xyz().mul(rotate_y1_matrix.clone());
            let custom2_uv = reflect_node.xyz().mul(rotate_y2_matrix.clone());
            let mix_cube_maps = mix(
                pmrem1.sample(custom1_uv, level.clone()),
                pmrem2.sample(custom2_uv, level),
                position_node.y().add(mix_node.clone()).clamp(0.0, 1.0),
            );
            let procedural_env = mix(mix_cube_maps, normal_world(), procedural_node.clone());
            let intensity_filter = procedural_env.mul(intensity_node.clone());
            let hue_filter = hue(intensity_filter, hue_node.clone());
            saturation(hue_filter, saturation_node.clone())
        };

    let (blur_node, blur) = uniform_settable(Type::F32, vec![0.0]);

    let environment = get_environment_node.clone();
    scene.environment_node = Some(EnvironmentNode::new(move |_uv, level| {
        environment(reflect_vector(), position_world(), level)
    }));
    scene.background = Some(Background::Node(get_environment_node(
        position_world_direction(),
        position_local(),
        blur_node,
    )));

    let gltf =
        GltfLoader::load(examples_dir().join("models/gltf/DamagedHelmet/glTF/DamagedHelmet.gltf"))
            .expect("DamagedHelmet.gltf");
    scene.add(&gltf.scene);

    let sphere_geometry = Rc::new(sphere_geometry(0.5, 64, 32));

    let sphere_right_view = Mesh::new(
        sphere_geometry.clone(),
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 0.0, 1.0),
    );
    sphere_right_view.borrow_mut().position.x += 2.0;

    let sphere_left_view = Mesh::new(
        sphere_geometry,
        MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 1.0),
    );
    sphere_left_view.borrow_mut().position.x -= 2.0;

    scene.add(&sphere_left_view);
    scene.add(&sphere_right_view);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::Linear;

    // `new OrbitControls( camera, renderer.domElement )`: the constructor's
    // `update()` turns the camera to the origin; the page calls it nowhere
    // else.
    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 2.0;
    controls.max_distance = 10.0;

    App {
        renderer,
        scene,
        camera,
        controls,
        hdr1,
        hdr2,
        adjustments: Adjustments {
            mix: mix_value,
            procedural,
            intensity,
            hue: hue_value,
            saturation: saturation_value,
        },
        blur,
    }
}

/// The page's `render()`. The two PMREMs build on their first frame
/// (`PMREMNode.updateBefore()`).
pub fn animate(app: &mut App) {
    app.hdr1.update(&mut app.renderer).unwrap();
    app.hdr2.update(&mut app.renderer).unwrap();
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
        .unwrap_or_else(|| "target/webgpu_cubemap_adjustments.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
