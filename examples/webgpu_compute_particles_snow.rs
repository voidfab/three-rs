//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_compute_particles_snow.html`, calling
//! the three-rs API in the same order the page's `init()` / `animate()` do.
//!
//! Under the e2e harness the viewport is 800 x 500 at a device pixel ratio of
//! 1 and `performance.now()` is pinned to 0, so the `time` uniform is 0 on the
//! graded frame: the update kernel's sway is `sin( 0 ) * 3` across and
//! `cos( 0 ) * random * 10` along, a fixed offset per flake.
//!
//! # What this page is
//!
//! A hundred thousand snowflakes — instances of one five-by-five sphere, each
//! placed by a `positionNode` over two storage buffers — falling around a
//! cone tree under fog, a teapot on its top for a star. Every frame first
//! renders the scene from an orthographic camera straight above into a
//! one-channel half-float target with `scene.overrideMaterial` set to a
//! material whose colour is `positionWorld.y`: a height map of whatever the
//! snow can land on. The update kernel reads that map under each flake; a
//! flake above it keeps falling, one at or below it is copied into a second
//! buffer of settled flakes, which only the height-map camera sees (layer 1),
//! so settled snow builds up into the next frame's map. The frame is the
//! scene pass, plus a tenth of a blur of itself, times a vignette, plus the
//! teapot alone rendered ten times over and blurred again for a glow, under
//! `ACESFilmicToneMapping`.
//!
//! `new Inspector()` draws five numbers from `Math.random` (its tabs' list
//! ids); the page's own three draws — two `randUint()`s and the scale seed —
//! come after it, when `computeInit` is first built by `renderer.compute()`.
//! The Inspector and its `toInspector()` taps draw nothing into the frame.

use std::cell::{RefCell, RefMut};
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::core::ObjectRef;
use three_rs::geometries::{cone_geometry, cylinder_geometry, sphere_geometry, teapot_geometry};
use three_rs::materials::{Blending, ToneMapping};
use three_rs::nodes::display::{gaussian_blur, GaussianBlurNode, GaussianBlurOptions};
use three_rs::nodes::tsl::{
    color, distance, float, hash, if_else, instance_index, instanced_array, position_local,
    position_world, screen_uv, texture_uv, time, uint, vec2, vec3, StorageArray,
};
use three_rs::nodes::{ComputeFlow, Type};
use three_rs::renderer::{RenderTarget, RenderTargetOptions};
use three_rs::testing::DeterministicRandom;
use three_rs::textures::{TextureFilter, TextureType};
use three_rs::{
    pass, plane_geometry, Background, Color, DirectionalLight, Fog, Group, HemisphereLight, Mesh,
    MeshBasicNodeMaterial, OrthographicCamera, PassNode, PerspectiveCamera, RenderPipeline,
    Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`
pub const DPR: f64 = 1.0;

/// `const maxParticleCount = 100000;`
pub const MAX_PARTICLE_COUNT: usize = 100_000;

/// `Math.random()` draws `new Inspector()` makes before `computeInit` is
/// built (see `webgpu_tsl_galaxy`'s constant of the same name).
pub const INSPECTOR_RANDOM_DRAWS: usize = 5;

/// `const surfaceOffset = .2;`
const SURFACE_OFFSET: f64 = 0.2;
/// `const speed = .4;`
const SPEED: f64 = 0.4;

/// The page's four storage buffers and its two kernels.
pub struct Particles {
    pub position: StorageArray,
    pub scale: StorageArray,
    pub static_position: StorageArray,
    pub data: StorageArray,
    /// `computeInit`, `Init Particles`.
    pub init: ComputeFlow,
    /// `computeParticles`, `Update Particles`.
    pub update: ComputeFlow,
}

/// The buffers and both kernels. `collision` is the height-map target the
/// update kernel reads; `random` stands at the draw after the Inspector's.
pub fn particles(collision: &RenderTarget, random: &mut DeterministicRandom) -> Particles {
    let position = instanced_array(MAX_PARTICLE_COUNT, Type::Vec3);
    let scale = instanced_array(MAX_PARTICLE_COUNT, Type::Vec3);
    let static_position = instanced_array(MAX_PARTICLE_COUNT, Type::Vec3);
    let data = instanced_array(MAX_PARTICLE_COUNT, Type::Vec4);

    // `const randUint = () => uint( Math.random() * 0xFFFFFF );` — a uint
    // constant is generated as `Math.round( value )`.
    let mut rand_uint = || uint((random.next() * f64::from(0xFF_FFFF_u32)).round() as u32);

    let init = {
        let position_at = position.element(instance_index());
        let scale_at = scale.element(instance_index());
        let data_at = data.element(instance_index());

        let rand_x = hash(instance_index());
        let rand_y = hash(instance_index().add(rand_uint()));
        let rand_z = hash(instance_index().add(rand_uint()));
        // `instanceIndex.add( Math.random() )`: a uint plus a float constant
        // is a uint, and three generates the constant as a uint,
        // `Math.round( value )` (`0u` for the draw this page gets).
        let seed = uint(random.next().round() as u32);

        let mut init = ComputeFlow::new(
            vec![
                position_at.x().assign(rand_x.clone().mul(100.0).add(-50.0)),
                position_at.y().assign(rand_y.clone().mul(500.0).add(3.0)),
                position_at.z().assign(rand_z.mul(100.0).add(-50.0)),
                scale_at
                    .swizzle("xyz")
                    .assign(hash(instance_index().add(seed)).mul(0.8).add(0.2)),
                static_position
                    .element(instance_index())
                    .assign(vec3(1000.0, 10000.0, 1000.0)),
                data_at.y().assign(rand_y.mul(-0.1).add(-0.02)),
                data_at.x().assign(position_at.x()),
                data_at.z().assign(position_at.z()),
                data_at.w().assign(rand_x),
            ],
            MAX_PARTICLE_COUNT,
        );
        init.name = Some("Init Particles".to_string());
        init
    };

    let update = {
        let get_coord = |pos: three_rs::nodes::NodeRef| pos.add(50.0).div(100.0);

        let position_at = position.element(instance_index());
        let scale_at = scale.element(instance_index());
        let data_at = data.element(instance_index());

        let velocity = data_at.y();
        let random = data_at.w();

        // The red channel: three's `vec4` texel, compared against the
        // float `position.y`, is generated as `textureLoad( … ).x`.
        let ripple_on_surface = texture_uv(&collision.texture(), get_coord(position_at.xz())).x();
        let ripple_floor_area = ripple_on_surface.add(scale_at.x().mul(SURFACE_OFFSET));

        let mut update = ComputeFlow::new(
            vec![if_else(
                position_at.y().greater_than(ripple_floor_area),
                vec![
                    position_at.x().assign(
                        data_at.x().add(
                            time()
                                .mul(random.clone().mul(random.clone()))
                                .mul(SPEED)
                                .sin()
                                .mul(3.0),
                        ),
                    ),
                    position_at.z().assign(
                        data_at.z().add(
                            time()
                                .mul(random.clone())
                                .mul(SPEED)
                                .cos()
                                .mul(random.mul(10.0)),
                        ),
                    ),
                    position_at.y().assign(position_at.y().add(velocity)),
                ],
                vec![static_position
                    .element(instance_index())
                    .assign(position_at.clone())],
            )],
            MAX_PARTICLE_COUNT,
        );
        update.name = Some("Update Particles".to_string());
        update
    };

    Particles {
        position,
        scale,
        static_position,
        data,
        init,
        update,
    }
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Rc<RefCell<Scene>>,
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub controls: OrbitControls,
    pub collision_camera: OrthographicCamera,
    pub collision_pos_rt: RenderTarget,
    pub collision_pos_material: MeshBasicNodeMaterial,
    pub particles: Particles,
    pub teapot_tree: ObjectRef,
    pub scene_pass: PassNode,
    pub teapot_tree_pass: PassNode,
    pub teapot_tree_pass_blurred: GaussianBlurNode,
    pub scene_pass_color_blurred: GaussianBlurNode,
    pub render_pipeline: RenderPipeline,
}

/// `particle( staticParticles )`: one `Mesh` of `maxParticleCount`
/// instances of the flake sphere, placed by `posBuffer`, seen on `layer`.
fn particle(
    geometry: &Rc<three_rs::core::BufferGeometry>,
    particles: &Particles,
    static_particles: bool,
) -> ObjectRef {
    let pos_buffer = if static_particles {
        &particles.static_position
    } else {
        &particles.position
    };
    let layer = if static_particles { 1 } else { 2 };

    let mut static_material = MeshBasicNodeMaterial::standard(Color::from_hex(0xeeeeee), 0.9, 0.0);
    static_material.position_node = Some(
        position_local()
            .mul(particles.scale.to_attribute())
            .add(pos_buffer.to_attribute()),
    );

    let rain_particles = Mesh::new(geometry.clone(), static_material);
    {
        let mut object = rain_particles.borrow_mut();
        object.payload.mesh_mut().unwrap().count = Some(MAX_PARTICLE_COUNT);
        object.layers.disable_all();
        object.layers.enable(layer);
    }
    rain_particles
}

/// `tree( count = 8 )`: eight stacked cones and a trunk, one material.
fn tree(count: usize) -> ObjectRef {
    let cone_material = MeshBasicNodeMaterial::standard(Color::from_hex(0x0d492c), 0.6, 0.0);

    let object = Group::new();

    for i in 0..count {
        let radius = 1.0 + i as f64;

        let cone_geometry = cone_geometry(radius * 0.95, radius * 1.25, 32, 1);

        let cone = Mesh::new(Rc::new(cone_geometry), cone_material.clone());
        cone.borrow_mut().position.y = ((count - i) as f64 * 1.5) + (count as f64 * 0.6);
        object.add(&cone);
    }

    let geometry = cylinder_geometry(1.0, 1.0, count as f64, 32);
    let cone = Mesh::new(Rc::new(geometry), cone_material);
    cone.borrow_mut().position.y = count as f64 / 2.0;
    object.add(&cone);

    object
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(60.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(20.0, 2.0, 20.0);
    camera.node.borrow_mut().layers.enable(2);
    camera.look_at(&three_rs::Vector3::new(0.0, 40.0, 0.0));

    let mut scene = Scene::new();
    scene.fog = Some(Fog::new(Color::from_hex(0x0f3c37), 5.0, 40.0).into());

    let dir_light = DirectionalLight::new(Color::from_hex(0xf9ff9b), 9.0);
    dir_light.borrow_mut().position.set(10.0, 10.0, 0.0);
    scene.add(&dir_light);

    scene.add(&HemisphereLight::new(
        Color::from_hex(0x0f3c37),
        Color::from_hex(0x080d10),
        100.0,
    ));

    //

    let mut collision_camera = OrthographicCamera::new(-50.0, 50.0, 50.0, -50.0, 0.1, 50.0);
    collision_camera.object.position.y = 50.0;
    collision_camera.look_at(&three_rs::Vector3::new(0.0, 0.0, 0.0));
    collision_camera.object.layers.enable(1);

    // `new THREE.RenderTarget( 1024, 1024 )` with `RedFormat`,
    // `HalfFloatType`, nearest filters and no mipmaps, all set before the
    // target is first used.
    let mut options = RenderTargetOptions::default();
    options.texture_type = TextureType::HalfFloat;
    options.min_filter = TextureFilter::Nearest;
    options.mag_filter = TextureFilter::Nearest;
    let collision_pos_rt = RenderTarget::new_with_options(1024, 1024, options).unwrap();
    collision_pos_rt.set_red_format();
    collision_pos_rt.texture().set_generate_mipmaps(false);

    let mut collision_pos_material = MeshBasicNodeMaterial::new();
    collision_pos_material.blending = Blending::No;
    collision_pos_material.fog = false;
    collision_pos_material.color_node = Some(position_world().y());

    //

    let mut random = DeterministicRandom::new();
    random.skip(INSPECTOR_RANDOM_DRAWS);
    let particles = particles(&collision_pos_rt, &mut random);

    // rain

    let geometry = Rc::new(sphere_geometry(SURFACE_OFFSET, 5, 5));

    let dynamic_particles = particle(&geometry, &particles, false);
    let static_particles = particle(&geometry, &particles, true);

    scene.add(&dynamic_particles);
    scene.add(&static_particles);

    // floor geometry

    let mut floor_geometry = plane_geometry(100.0, 100.0, 1, 1);
    floor_geometry.rotate_x(-std::f64::consts::FRAC_PI_2);

    let mut plane_material = MeshBasicNodeMaterial::standard(Color::from_hex(0x0c1e1e), 0.5, 0.0);
    plane_material.transparent = true;
    plane_material.opacity_node = Some(
        distance(position_local().xz().mul(0.05), float(0.0))
            .saturate()
            .one_minus(),
    );
    let plane = Mesh::new(Rc::new(floor_geometry), plane_material);

    scene.add(&plane);

    // tree

    let mut teapot_material = MeshBasicNodeMaterial::new();
    teapot_material.color = Color::from_hex(0xfcfb9e);
    let teapot_tree = Mesh::new(Rc::new(teapot_geometry(0.5, 18)), teapot_material);
    {
        let mut object = teapot_tree.borrow_mut();
        object.name = "Teapot Pass".to_string();
        object.position.y = 18.0;
    }

    scene.add(&tree(8));
    scene.add(&teapot_tree);

    //

    scene.background = Some(Background::Node(
        distance(screen_uv(), float(0.5))
            .mul(2.0)
            .mix(color(0x0f4140), color(0x060a0d)),
    ));

    //

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.tone_mapping = ToneMapping::AcesFilmic;
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.set_clear_color(Color::from_hex(0x000000), 1.0);

    //

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.target.set(0.0, 10.0, 0.0);
    controls.min_distance = 25.0;
    controls.max_distance = 35.0;
    controls.max_polar_angle = std::f64::consts::PI / 1.7;
    controls.auto_rotate = true;
    controls.auto_rotate_speed = -0.7;
    controls.update(&mut camera, None);

    // post processing

    let scene = Rc::new(RefCell::new(scene));
    let camera = Rc::new(RefCell::new(camera));
    let scene_pass = pass(scene.clone(), camera.clone());
    let scene_pass_color = scene_pass.texture_node("output");
    let vignette = distance(screen_uv(), float(0.5))
        .mul(1.35)
        .clamp(0.0, 1.0)
        .one_minus();

    // `pass( teapotTree, camera )`: three renders a bare object as the root
    // of its own frame, under an empty scene (no fog, no background, the
    // clear colour behind it).
    let teapot_scene = Scene {
        node: teapot_tree.clone(),
        ..Scene::new()
    };
    let teapot_tree_pass = pass(Rc::new(RefCell::new(teapot_scene)), camera.clone());
    let teapot_tree_pass_texture = teapot_tree_pass.texture_node("output");
    let mut teapot_blur_options = GaussianBlurOptions::default();
    teapot_blur_options.resolution_scale = 0.2;
    let teapot_tree_pass_blurred = gaussian_blur(
        &teapot_tree_pass.texture_named("output"),
        Some(vec2(1.0, 1.0)),
        6,
        teapot_blur_options,
    );

    // `gaussianBlur( scenePassColor )`, three's default sigma 4, with its
    // `resolutionScale` and `directionNode` set after construction.
    let mut scene_blur_options = GaussianBlurOptions::default();
    scene_blur_options.resolution_scale = 0.5;
    let scene_pass_color_blurred = gaussian_blur(
        &scene_pass.texture_named("output"),
        Some(vec2(1.0, 1.0)),
        4,
        scene_blur_options,
    );

    // compose

    let total_pass = scene_pass_color
        .add(scene_pass_color_blurred.node().mul(0.1))
        .mul(vignette)
        .add(
            teapot_tree_pass_texture
                .mul(10.0)
                .add(teapot_tree_pass_blurred.node()),
        );

    let mut render_pipeline = RenderPipeline::new();
    render_pipeline.output_node = Some(total_pass);

    //

    renderer.compute(&particles.init).unwrap();

    App {
        renderer,
        scene,
        camera,
        controls,
        collision_camera,
        collision_pos_rt,
        collision_pos_material,
        particles,
        teapot_tree,
        scene_pass,
        teapot_tree_pass,
        teapot_tree_pass_blurred,
        scene_pass_color_blurred,
        render_pipeline,
    }
}

/// The page's `animate()`: the controls, the height map from above with the
/// override material, the update kernel, then the pipeline.
pub fn animate(app: &mut App) {
    app.controls.update(&mut app.camera.borrow_mut(), None);

    // position

    {
        let mut scene = app.scene.borrow_mut();
        scene.override_material = Some(app.collision_pos_material.clone());
    }
    app.renderer
        .set_render_target(Some(app.collision_pos_rt.clone()));
    app.renderer
        .render(&app.scene.borrow(), &mut app.collision_camera);

    // compute

    app.renderer.compute(&app.particles.update).unwrap();

    // result

    app.scene.borrow_mut().override_material = None;
    app.renderer.set_render_target(None);

    // Three runs each blur's `updateBefore()` as the pipeline reaches it; the
    // port's blurs render first, each rendering the pass it samples on its
    // way.
    app.teapot_tree_pass_blurred.render(&mut app.renderer);
    app.scene_pass_color_blurred.render(&mut app.renderer);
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
        .unwrap_or_else(|| "target/webgpu_compute_particles_snow.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
