//! Port of `three.js/examples/webgpu_caustics.html`, calling the three-rs API
//! in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1, and `performance.now()` is pinned
//! to 0.
//!
//! # What this page is
//!
//! A Draco-compressed duck (`duck.glb`), re-dressed as gold glass
//! (`MeshPhysicalNodeMaterial`, `transmission` 1, `thickness` 0.25, `ior`
//! 1.5, double-sided), stands on a hardwood floor under one shadow-casting
//! `SpotLight`. With `renderer.shadowMap.transmitted` the receivers also
//! sample the shadow pass's colour target, and the duck writes its caustics
//! into it through `material.castShadowNode`: the light's view direction
//! refracted through the duck's view-space normal picks a texel of
//! `Caustic_Free.jpg` per channel (a small chromatic offset between the
//! three), scaled by `normalView.z ^ 20` times 25 and tinted by the duck's
//! colour.
//!
//! Those caustics go well above 1, and `spotLight.shadow.mapType =
//! HalfFloatType` is what keeps them: the colour target is `rgba16float`
//! instead of the default `rgba8unorm`, which would clamp every caustic to the
//! duck's flat colour ("For HDR Caustics"; [`LightShadow::map_type`]).
//!
//! `material.castShadowPositionNode` is `positionLocal`, the page's hook for
//! distorting the caster in the shadow pass ("optional: add some distortion to
//! the geometry shadow position if needed"); the identity here.
//!
//! `animate()` turns each child of the glTF scene by -0.01 about y and calls
//! `controls.update()`, whose `lookAt` of the origin is what aims the camera
//! (the page never calls `lookAt` itself). The harness fires one frame.
//!
//! Left out: the `Inspector` and its GUI (the caustic occlusion, the colour and
//! the duck / glass switch), which change nothing about the graded frame. The
//! glass plane is built, as the page builds it, and stays invisible.
//!
//! [`LightShadow::map_type`]: three_rs::LightShadow::map_type

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::loaders::GltfLoader;
use three_rs::materials::Side;
use three_rs::nodes::tsl::{
    float, normal_view, position_local, position_view_direction, refract, texture, texture_uv,
    uniform_settable, vec2_join, vec3_join, vec4_join,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::textures::Wrapping;
use three_rs::{
    plane_geometry, Color, ColorSpace, Mesh, MeshPhysicalNodeMaterial, MeshStandardNodeMaterial,
    ObjectRef, PerspectiveCamera, Renderer, RendererParameters, Scene, SpotLight, Texture,
    TextureLoader, TextureType,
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
    /// `gltf` — the loaded scene, whose children `animate()` turns.
    pub gltf: ObjectRef,
}

/// The duck's `castShadowNode`: what it casts into the shadow map's colour
/// target. `refract( positionViewDirection.negate(), normalView, 1 / ior )`
/// in the light's view picks a texel of the caustic map per channel.
fn caustic_shadow(caustic_map: &Texture, color: Color, ior: f64) -> NodeRef {
    // `const causticOcclusion = uniform( 20 )`.
    let (caustic_occlusion, _) = uniform_settable(Type::F32, vec![20.0]);

    let refraction_vector = refract(
        position_view_direction().negate(),
        normal_view(),
        float(1.0).div(float(ior)),
    )
    .normalize();
    let view_z = normal_view().z().pow(caustic_occlusion);

    let texture_uv_node = refraction_vector.xy().mul(0.6);

    // `uniform( duck.material.color )`.
    let (caustic_color, _) = uniform_settable(Type::Vec3, vec![color.r, color.g, color.b]);
    let chromatic_aberration_offset = normal_view().z().pow(-0.9).mul(0.004);

    let tap = |offset: NodeRef| texture_uv(caustic_map, texture_uv_node.add(offset));
    let caustic_projection = vec3_join(vec![
        tap(vec2_join(vec![
            chromatic_aberration_offset.negate(),
            float(0.0),
        ]))
        .x(),
        tap(vec2_join(vec![
            float(0.0),
            chromatic_aberration_offset.negate(),
        ]))
        .y(),
        tap(vec2_join(vec![
            chromatic_aberration_offset.clone(),
            chromatic_aberration_offset.clone(),
        ]))
        .z(),
    ]);

    caustic_projection
        .mul(view_z.mul(25.0))
        .add(view_z)
        .mul(caustic_color)
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(25.0, INNER_WIDTH / INNER_HEIGHT, 0.025, 5.0);
    camera.node.borrow_mut().position.set(-0.5, 0.35, 0.2);

    let scene = Scene::new();

    // light

    let spot_light = SpotLight::new(Color::from_hex(0xffffff), 1.0);
    {
        let mut object = spot_light.borrow_mut();
        object.position.set(0.2, 0.3, 0.2);
        object.cast_shadow = true;
        let light = object.light_mut().unwrap();
        light.angle = PI / 6.0;
        light.penumbra = 1.0;
        light.decay = 2.0;
        light.distance = 0.0;
        let shadow = light.shadow.as_mut().unwrap();
        shadow.map_type = TextureType::HalfFloat; // For HDR Caustics
        shadow.map_size.x = 1024.0;
        shadow.map_size.y = 1024.0;
        shadow.camera.set_near(0.1);
        shadow.camera.set_far(1.0);
        shadow.intensity = 0.95;
    }
    scene.add(&spot_light);

    // model / textures

    let gltf = GltfLoader::load(examples_dir().join("models/gltf/duck.glb"))
        .expect("three-rs: models/gltf/duck.glb")
        .scene;
    gltf.borrow_mut().scale.set(0.5, 0.5, 0.5);
    scene.add(&gltf);

    let caustic_map = TextureLoader::new()
        .load(examples_dir().join("textures/opengameart/Caustic_Free.jpg"))
        .expect("three-rs: textures/opengameart/Caustic_Free.jpg");
    caustic_map.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
    caustic_map.set_color_space(ColorSpace::Srgb);

    // objects / material

    let duck = gltf.children()[0].clone();
    {
        let mut material = MeshPhysicalNodeMaterial::physical(Color::from_hex(0xffffff), 1.0, 0.0);
        material.side = Side::Double;
        material.transparent = true;
        material.color = Color::from_hex(0xFFD700);
        material.transmission = 1.0;
        material.thickness = 0.25;
        material.ior = 1.5;
        material.metalness = 0.0;
        material.roughness = 0.1;

        // tsl shader

        material.cast_shadow_position_node = Some(
            // optional: add some distortion to the geometry shadow position if needed
            position_local(),
        );
        material.cast_shadow_node =
            Some(caustic_shadow(&caustic_map, material.color, material.ior));

        let mut object = duck.borrow_mut();
        object.cast_shadow = true;
        *object
            .mesh_mut()
            .expect("three-rs: the duck is a mesh")
            .material
            .as_mut()
            .expect("three-rs: the duck has a material") = material;
    }

    //

    let texture_loader = TextureLoader::new();

    // glass

    let color_map = texture_loader
        .load(examples_dir().join("textures/colors.png"))
        .expect("three-rs: textures/colors.png");
    color_map.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
    color_map.set_color_space(ColorSpace::Srgb);

    let mut glass_material =
        MeshPhysicalNodeMaterial::physical(Color::from_hex(0xffffff), 1.0, 0.0);
    glass_material.map = Some(color_map.clone());
    glass_material.side = Side::Double;
    glass_material.transparent = true;
    glass_material.color = Color::from_hex(0xffffff);
    glass_material.transmission = 1.0;
    glass_material.ior = 1.5;
    glass_material.metalness = 0.0;
    glass_material.roughness = 0.1;
    glass_material.cast_shadow_node = Some(vec4_join(vec![texture(&color_map).rgb(), float(0.8)]));

    let glass = Mesh::new(Rc::new(plane_geometry(0.2, 0.2, 1, 1)), glass_material);
    {
        let mut object = glass.borrow_mut();
        object.position.y = 0.1;
        object.cast_shadow = true;
        object.visible = false;
    }
    scene.add(&glass);

    // ground

    let map = texture_loader
        .load(examples_dir().join("textures/hardwood2_diffuse.jpg"))
        .expect("three-rs: textures/hardwood2_diffuse.jpg");
    map.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
    map.set_repeat(10.0, 10.0);
    map.update_matrix();

    let geometry = Rc::new(plane_geometry(2.0, 2.0, 1, 1));
    let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(0x999999), 1.0, 0.0);
    material.map = Some(map);

    let ground = Mesh::new(geometry, material);
    {
        let mut object = ground.borrow_mut();
        let rotation = object.rotation;
        object.set_rotation(-PI / 2.0, rotation.y, rotation.z);
        object.receive_shadow = true;
    }
    scene.add(&ground);

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.shadow_map_enabled = true;
    renderer.shadow_map_transmitted = true;

    // controls

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.max_distance = 3.0;
    controls.max_polar_angle = PI / 2.0;

    App {
        renderer,
        scene,
        camera,
        controls,
        gltf,
    }
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
    for mesh in app.gltf.children() {
        let mut object = mesh.borrow_mut();
        let rotation = object.rotation;
        object.set_rotation(rotation.x, rotation.y - 0.01, rotation.z);
    }

    let _ = app.controls.update(&mut app.camera, None);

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
    // does to the page, so that the frame this writes is the frame the rung
    // grades no matter how long `init()` took.
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_caustics.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
