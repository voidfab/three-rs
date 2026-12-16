//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_materials_retroreflection.html`, calling
//! the three-rs API in the same order the page's `init()` / `render()` do.
//!
//! Under the e2e harness the viewport is 800 x 500 at a device pixel ratio of
//! 1. Nothing on the page draws from `Math.random()` (the Inspector's draws
//! feed nothing here) and nothing on it moves with the clock.
//!
//! # What this page is
//!
//! Five traffic cones on wet asphalt at night, each with two bands of
//! retroreflective sheeting: `MeshPhysicalMaterial.retroreflectivity` (three
//! r187), a lobe that sends a light's specular back towards the light rather
//! than mirroring it, so the bands glow under the flashlight on the camera and
//! stay dull from anywhere else. A second point light, kept by `render()` at
//! the camera's mirror image below the ground, lights them in the puddles'
//! reflection. The floor is a standard material over MaterialX noise (grain,
//! worn patches, puddles, a finite-difference bump flattened in the puddles,
//! every term faded as its period nears the pixel), its emissive a
//! `reflector()` hash-blurred more on the asphalt than in the puddles. The
//! environment is a night city — sky, buildings with lit windows, street lamps
//! and a moon — baked once into a PMREM (`PMREMGenerator.fromScene( …, 0.02 )`).
//! The frame is a pass of the scene plus a faint bloom, under ACES.

use std::cell::{RefCell, RefMut};
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::{cylinder_geometry_full, extrude_geometry, ExtrudeGeometryOptions};
use three_rs::materials::{Side, ToneMapping};
use three_rs::nodes::display::{bloom, hash_blur_with, BloomNode, HashBlurOptions};
use three_rs::nodes::materialx::mx_noise_float;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::reflector_node::{reflector, ReflectorParameters};
use three_rs::nodes::tsl::{
    color, float, fwidth, material_color, material_roughness, mix, position_local, position_world,
    transform_normal_to_view, vec2, vec2_join, vec3_join,
};
use three_rs::nodes::NodeRef;
use three_rs::{
    box_geometry, pass, plane_geometry, sphere_geometry, Background, BufferGeometry, Color,
    ColorSpace, Fog, Group, Mesh, MeshBasicNodeMaterial, ObjectRef, PassNode, PerspectiveCamera,
    PointLight, RenderPipeline, Renderer, RendererParameters, Scene, Shape, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

/// The page's `params`.
#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub enabled: bool,
    pub amount: f64,
    pub flash_light: f64,
}

/// `const params = { enabled: true, amount: 1.0, flashLight: 5.0 };`
pub const PARAMS: Params = Params {
    enabled: true,
    amount: 1.0,
    flash_light: 5.0,
};

pub struct App {
    pub renderer: Renderer,
    pub scene: Rc<RefCell<Scene>>,
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    pub front_light: ObjectRef,
    pub reflected_flash_light: ObjectRef,
    pub scene_pass: PassNode,
    pub bloom_pass: BloomNode,
    pub render_pipeline: RenderPipeline,
    /// The night city's PMREM, kept alive as `scene.environment`.
    pub environment: PmremEnvironment,
    pub params: Params,
}

/// `createNightEnvironment()`.
fn create_night_environment() -> Scene {
    let mut environment = Scene::new();

    // sky: faint city glow at the horizon fading to a dark zenith
    let mut sky_material = MeshBasicNodeMaterial::new();
    sky_material.side = Side::Back;
    sky_material.color_node = Some(mix(
        color(0x05070c),
        color(0x2a3148),
        position_local().normalize().y().abs().one_minus().pow(4.0),
    ));
    environment.add(&Mesh::new(
        Rc::new(sphere_geometry(10.0, 32, 16)),
        sky_material,
    ));

    // distant buildings with sparse lit windows
    let mut building_material = MeshBasicNodeMaterial::new();

    let cell = vec2_of(
        position_world()
            .x()
            .add(position_world().z().mul(1.7))
            .mul(3.0),
        position_world().y().mul(2.5),
    );
    let cell_uv = cell.fract();
    let window = cell_uv
        .x()
        .smoothstep(0.15, 0.3)
        .mul(cell_uv.x().smoothstep(0.7, 0.85).one_minus())
        .mul(cell_uv.y().smoothstep(0.2, 0.35))
        .mul(cell_uv.y().smoothstep(0.65, 0.8).one_minus());
    let lit = mx_noise_float(cell.floor().mul(0.731).add(0.37), 1.0, 0.0).smoothstep(0.0, 0.1);
    let window_color = mix(
        color(0x88a8ff),
        color(0xffc16b),
        mx_noise_float(cell.floor().mul(0.317), 1.0, 0.0)
            .add(1.0)
            .mul(0.5),
    );
    building_material.color_node = Some(mix(
        color(0x05060a),
        window_color.mul(12.0),
        window.mul(lit),
    ));

    for i in 0..8 {
        let angle = (i as f64 / 8.0) * std::f64::consts::PI * 2.0 + 0.35;
        let height = 2.5 + ((i as f64 * 2.7) % 3.5);
        let building = Mesh::new(
            Rc::new(box_geometry(2.0, height, 1.0, 1, 1, 1)),
            building_material.clone(),
        );
        building.borrow_mut().position.set(
            angle.cos() * 9.0,
            height / 2.0 - 0.5,
            angle.sin() * 9.0,
        );
        building.look_at(&Vector3::new(0.0, height / 2.0 - 0.5, 0.0));
        environment.add(&building);
    }

    // street lamps: sodium and LED
    let mut warm_lamp_material = MeshBasicNodeMaterial::new();
    warm_lamp_material.color = rgb(18.0, 11.0, 4.0);

    let mut cool_lamp_material = MeshBasicNodeMaterial::new();
    cool_lamp_material.color = rgb(7.0, 9.0, 13.0);

    for i in 0..6 {
        let angle = (i as f64 / 6.0) * std::f64::consts::PI * 2.0 + 0.7;
        let material = if i % 3 == 2 {
            cool_lamp_material.clone()
        } else {
            warm_lamp_material.clone()
        };
        let lamp = Mesh::new(Rc::new(sphere_geometry(0.35, 32, 16)), material);
        lamp.borrow_mut()
            .position
            .set(angle.cos() * 8.0, 2.5 + (i % 3) as f64, angle.sin() * 8.0);
        environment.add(&lamp);
    }

    // moon
    let mut moon_material = MeshBasicNodeMaterial::new();
    moon_material.color = rgb(2.5, 3.0, 4.0);
    let moon = Mesh::new(Rc::new(sphere_geometry(0.6, 32, 16)), moon_material);
    moon.borrow_mut().position.set(4.0, 7.0, -5.0);
    environment.add(&moon);

    environment
}

/// `vec2( x, y )` over two nodes.
fn vec2_of(x: NodeRef, y: NodeRef) -> NodeRef {
    vec2_join(vec![x, y])
}

/// `color.setRGB( r, g, b )`, in the working (linear) colour space.
fn rgb(r: f64, g: f64, b: f64) -> Color {
    let mut color = Color::from_hex(0x000000);
    color.set_rgb(r, g, b, ColorSpace::LinearSrgb);
    color
}

/// `( p ) => p.fwidth().length().smoothstep( 0.5, 1.5 ).oneMinus()`: fade
/// procedural detail as its period approaches the pixel footprint.
fn bandlimit(p: NodeRef) -> NodeRef {
    fwidth(p).length().smoothstep(0.5, 1.5).one_minus()
}

/// `createFloor()`.
fn create_floor(scene: &mut Scene) {
    let mut material = MeshBasicNodeMaterial::standard(Color::from_hex(0x1b1e23), 0.6, 0.0);

    let mut parameters = ReflectorParameters::default();
    parameters.resolution_scale = 0.5;
    let reflection = reflector(parameters);
    reflection
        .target()
        .borrow_mut()
        .rotate_x(-std::f64::consts::FRAC_PI_2);
    scene.add(&reflection.target());

    let position = position_world().xz();

    // asphalt: tonal grain and broad worn patches
    let grain = mx_noise_float(position.mul(60.0), 1.0, 0.0)
        .mul(bandlimit(position.mul(60.0)))
        .mul(0.2);
    let patches = mx_noise_float(position.mul(1.5), 1.0, 0.0).mul(0.08);
    let asphalt = material_color().mul(grain.add(patches).add(1.0));

    // puddles: flat, dark and mirror-like
    let puddle = mx_noise_float(position.mul(0.45).add(6.27), 1.0, 0.0).smoothstep(0.25, 0.45);

    // bump: heightfield normal from finite differences of a fine noise, flattened in puddles
    let bump_noise = |p: NodeRef| mx_noise_float(p.mul(180.0), 1.0, 0.0);
    let e = 0.002;
    let strength = puddle
        .one_minus()
        .mul(bandlimit(position.mul(180.0)))
        .mul(0.0015);
    let h = bump_noise(position.clone());
    let hx = bump_noise(position.add(vec2(e, 0.0)));
    let hz = bump_noise(position.add(vec2(0.0, e)));
    let bump = vec3_join(vec![
        h.clone().sub(hx).mul(strength.clone()),
        hz.sub(h).mul(strength),
        float(e),
    ])
    .normalize();

    material.normal_node = Some(transform_normal_to_view(bump.clone()));

    // the surface relief wobbles the reflection; puddles stay calm
    let reflection_uv = reflection.uv_node.clone().add(bump.xy().mul(0.03));

    material.color_node = Some(mix(asphalt.clone(), asphalt.mul(0.3), puddle.clone()));
    material.roughness_node = Some(mix(
        mx_noise_float(position.mul(50.0), 1.0, 0.0)
            .mul(bandlimit(position.mul(50.0)))
            .mul(0.15)
            .add(material_roughness()),
        float(0.05),
        puddle.clone(),
    ));

    // rain-soaked: the whole surface reflects, streaky on wet asphalt and sharpest in the puddles
    let wetness = mix(float(0.15), float(0.7), puddle.clone());
    let reflection_blur = mix(float(0.08), float(0.005), puddle);
    let mut options = HashBlurOptions::default();
    options.repeats = float(32.0);
    let sampled = reflection.clone();
    material.emissive_node = Some(
        hash_blur_with(
            move |uv| sampled.sample(uv),
            reflection_uv,
            reflection_blur,
            options,
        )
        .rgb()
        .mul(wetness),
    );

    let floor = Mesh::new(Rc::new(plane_geometry(40.0, 40.0, 1, 1)), material);
    // `floor.rotation.x = - Math.PI / 2` — three's `Euler.onChange` updates
    // the quaternion, which is what `set_rotation` is here.
    floor
        .borrow_mut()
        .set_rotation(-std::f64::consts::FRAC_PI_2, 0.0, 0.0);
    scene.add(&floor);
}

/// `createCones()`: returns the band material, which `updateMaterial()` sets.
fn create_cones(scene: &mut Scene, params: &Params) {
    let mut orange_material = MeshBasicNodeMaterial::physical(Color::from_hex(0xff6a00), 0.45, 0.0);

    // worn plastic: uncorrelated noise on roughness and tone
    orange_material.roughness_node = Some(
        mx_noise_float(position_local().mul(30.0), 1.0, 0.0)
            .mul(0.2)
            .add(material_roughness()),
    );
    orange_material.color_node = Some(
        material_color().mul(
            mx_noise_float(position_local().add(7.3).mul(20.0), 1.0, 0.0)
                .mul(0.1)
                .add(1.0),
        ),
    );

    let mut band_material = MeshBasicNodeMaterial::physical(Color::from_hex(0xf7f0d6), 0.22, 0.0);
    band_material.retroreflectivity = params.amount;

    // `updateMaterial()`, which `init()` calls last: before the first frame.
    band_material.retroreflectivity = if params.enabled { params.amount } else { 0.0 };

    let count = 5;
    let radius = 1.1;

    for i in 0..count {
        let cone = create_cone(&orange_material, &band_material);
        let angle = (i as f64 / count as f64) * std::f64::consts::PI * 2.0;
        cone.borrow_mut()
            .position
            .set(angle.cos() * radius, 0.0, angle.sin() * radius);
        scene.add(&cone);
    }
}

/// `createCone( orangeMaterial, bandMaterial )`.
fn create_cone(
    orange_material: &MeshBasicNodeMaterial,
    band_material: &MeshBasicNodeMaterial,
) -> ObjectRef {
    let cone = Group::new();

    let base = Mesh::new(
        Rc::new(create_base_geometry(0.42, 0.04, 0.08)),
        orange_material.clone(),
    );
    cone.add(&base);

    let body_height = 0.71;
    let body_bottom = 0.04;
    let body_radius_bottom = 0.17;
    let body_radius_top = 0.035;

    let body = Mesh::new(
        Rc::new(cylinder_geometry_full(
            body_radius_top,
            body_radius_bottom,
            body_height,
            96,
            1,
            false,
            0.0,
            std::f64::consts::PI * 2.0,
        )),
        orange_material.clone(),
    );
    body.borrow_mut().position.y = body_bottom + body_height * 0.5;
    cone.add(&body);

    let bands = [
        (body_bottom + body_height * 0.6, 0.10),
        (body_bottom + body_height * 0.4, 0.06),
    ];

    for (center, height) in bands {
        let band_radius_bottom = radius_at_height(
            center - height * 0.5,
            body_bottom,
            body_height,
            body_radius_bottom,
            body_radius_top,
        ) * 1.01;
        let band_radius_top = radius_at_height(
            center + height * 0.5,
            body_bottom,
            body_height,
            body_radius_bottom,
            body_radius_top,
        ) * 1.01;

        let band = Mesh::new(
            Rc::new(cylinder_geometry_full(
                band_radius_top,
                band_radius_bottom,
                height,
                96,
                1,
                true,
                0.0,
                std::f64::consts::PI * 2.0,
            )),
            band_material.clone(),
        );
        band.borrow_mut().position.y = center;
        cone.add(&band);
    }

    cone
}

/// `radiusAtHeight( y, bodyBottom, bodyHeight, radiusBottom, radiusTop )`.
fn radius_at_height(
    y: f64,
    body_bottom: f64,
    body_height: f64,
    radius_bottom: f64,
    radius_top: f64,
) -> f64 {
    let t = ((y - body_bottom) / body_height).clamp(0.0, 1.0);
    radius_bottom + (radius_top - radius_bottom) * t
}

/// `createBaseGeometry( size, thickness, radius )`: a rounded square slab.
fn create_base_geometry(size: f64, thickness: f64, radius: f64) -> BufferGeometry {
    use std::f64::consts::PI;

    let half = size / 2.0;

    let mut shape = Shape::new();
    shape.move_to(-half + radius, -half);
    shape.line_to(half - radius, -half);
    shape.absarc(half - radius, -half + radius, radius, -PI / 2.0, 0.0, false);
    shape.line_to(half, half - radius);
    shape.absarc(half - radius, half - radius, radius, 0.0, PI / 2.0, false);
    shape.line_to(-half + radius, half);
    shape.absarc(-half + radius, half - radius, radius, PI / 2.0, PI, false);
    shape.line_to(-half, -half + radius);
    shape.absarc(-half + radius, -half + radius, radius, PI, PI * 1.5, false);

    let mut options = ExtrudeGeometryOptions::default();
    options.depth = thickness;
    options.bevel_enabled = false;
    let mut geometry = extrude_geometry(&[shape], &options);
    geometry.rotate_x(-PI / 2.0);

    geometry
}

pub fn init() -> App {
    let params = PARAMS;

    let mut camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(2.3, 1.32, 3.25);

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(0x0f131a)));
    scene.fog = Some(Fog::new(Color::from_hex(0x0f131a), 4.0, 18.0).into());
    scene.add(&camera.node);

    // camera-mounted LED flashlight (~6500K = sRGB white)
    let front_light = PointLight::new(Color::from_hex(0xffffff), params.flash_light, 12.0);
    camera.node.add(&front_light);

    // the flashlight's mirror image below the ground: it stands in for the
    // puddle-bounced beam, so the retro bands also light up in the reflection
    let reflected_flash_light =
        PointLight::new(Color::from_hex(0xffffff), params.flash_light * 0.35, 12.0);
    scene.add(&reflected_flash_light);

    create_floor(&mut scene);
    create_cones(&mut scene, &params);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let mut night = create_night_environment();
    // `pmremGenerator.fromScene( createNightEnvironment(), 0.02 ).texture`
    let environment = PmremEnvironment::from_scene(&mut renderer, &mut night, 0.02)
        .expect("three-rs: the night city's PMREM");
    scene.environment = Some(environment.handle());

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));

    let scene_pass = pass(scene.clone(), camera.clone());
    let scene_pass_color = scene_pass.texture_node("output");

    // `bloom( scenePassColor, 0.15, 0, 0 )`
    let bloom_pass = bloom(scene_pass_color.clone());
    bloom_pass.strength.set(vec![0.15]);
    bloom_pass.radius.set(vec![0.0]);
    bloom_pass.threshold.set(vec![0.0]);

    let mut render_pipeline = RenderPipeline::new();
    render_pipeline.output_node = Some(scene_pass_color.add(bloom_pass.node()));

    let mut controls = OrbitControls::new(&mut camera.borrow_mut());
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, 0.33, 0.0);
    controls.max_polar_angle = std::f64::consts::PI / 2.0 - 0.05; // keep the camera above the ground
    controls.enable_damping = true;
    controls.update(&mut camera.borrow_mut(), None);

    App {
        renderer,
        scene,
        camera,
        controls,
        front_light,
        reflected_flash_light,
        scene_pass,
        bloom_pass,
        render_pipeline,
        environment,
        params,
    }
}

/// The page's `render()`: the controls, the mirrored flashlight, then the
/// pipeline.
pub fn animate(app: &mut App) {
    app.controls.update(&mut app.camera.borrow_mut(), None);

    let camera_position = app.camera.borrow().node.borrow().position;
    let front_intensity = app
        .front_light
        .borrow()
        .light()
        .expect("the flashlight is a light")
        .light
        .intensity;
    {
        let mut object = app.reflected_flash_light.borrow_mut();
        object
            .position
            .set(camera_position.x, -camera_position.y, camera_position.z);
        object
            .light_mut()
            .expect("the reflected flashlight is a light")
            .light
            .intensity = front_intensity * 0.35;
    }

    app.render_pipeline.render(&mut app.renderer);
}

/// The page's `onWindowResize()`.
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

/// The controls and the camera at once.
pub fn controls_and_camera(
    app: &mut App,
) -> Option<(&mut OrbitControls, RefMut<'_, PerspectiveCamera>)> {
    Some((&mut app.controls, app.camera.borrow_mut()))
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_materials_retroreflection.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
