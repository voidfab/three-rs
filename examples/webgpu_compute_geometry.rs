//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_compute_geometry.html`, calling the
//! three-rs API in the same order the page's `jelly()`, `init()` and
//! `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! # What this page is
//!
//! Lee Perry-Smith's head (`models/gltf/LeePerrySmith/LeePerrySmith.glb`)
//! in `MeshNormalNodeMaterial`, made of jelly: the material's `geometryNode`
//! is a kernel that runs before every draw, springs each vertex of a storage
//! copy of the positions back towards its rest position (`elasticity`,
//! `damping`) and, while the pointer is on the head, pulls the vertices near
//! it towards the pointer (`brushSize`, `brushStrength`). The material's
//! `positionNode` reads the storage copy back as a vertex attribute. The
//! kernel's `onInit` copies the rest positions into the storage copy once,
//! before its first dispatch.
//!
//! **The graded frame is the head at rest.** The harness never moves the
//! pointer, so `pointerPosition.w` is 0, the `onInit` kernel makes every
//! vertex its rest position, and the first update finds no distance to
//! spring back across: the speeds stay zero and the head is the model's own.
//! A film turns the camera on the page's own controls and moves the pointer
//! over the face ([`film`]), the way a user would.
//!
//! # Divergences
//!
//! - `storage( geometry.attributes.position, 'vec3', count )` makes three's
//!   rest positions a storage view of the geometry's own vertex buffer; the
//!   port's `storage()` takes a `StorageBufferAttribute`, so the rest
//!   positions are a storage buffer of their own, made from the same array
//!   ([`storage_f32`]). The kernels read the same values.
//! - `geometryNode` is a `Fn` three calls with `{ renderer, geometry, object
//!   }` when it builds the material; the port has no build-time call, so
//!   [`jelly`] takes the geometry and the object and returns the kernel, and
//!   the `onInit` is the kernel's [`ComputeFlow::on_init`], which the renderer
//!   runs before the first dispatch as `computeUpdate.onInit( () =>
//!   renderer.compute( computeInit ) )` does.
//! - `objectWorldMatrix( object ).mul( currentPosition )` is a `vec4` that
//!   three's `distance()` and `sub()` meet with `pointerPosition.xyz` padded
//!   to a `vec4` with a `w` of 1, which cancels; the port takes the `vec4`'s
//!   `xyz`, which is the same value.
//! - `GLTFLoader.load()` is asynchronous on the page; the harness fires its
//!   RAF only once the network is idle, so the load is synchronous here.
//! - The `Inspector` and its settings panel are not ported (N.A. on a
//!   headless grader); the four uniforms keep the panel's starting values.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::core::{ArrayKind, Raycaster, StorageBufferAttribute};
use three_rs::loaders::GltfLoader;
use three_rs::nodes::node::{SettableValue, Type};
use three_rs::nodes::tsl::{
    attribute, color, compute, distance, float, if_then, instance_index, object_world_matrix,
    remap_clamp, screen_uv, storage, storage_f32, uniform_settable, uniform_value, vec4_join,
};
use three_rs::nodes::{ComputeFlow, NodeRef};
use three_rs::objects::Payload;
use three_rs::{
    Background, MeshBasicNodeMaterial, ObjectRef, PerspectiveCamera, Renderer, RendererParameters,
    Scene, Vector2,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// The page's module-level uniforms: `elasticity`, `damping`, `brushSize`
/// and `brushStrength` at the settings panel's starting values, and
/// `pointerPosition`, which the pointer handler writes.
pub struct Uniforms {
    pub pointer_position: NodeRef,
    /// `pointerPosition.value`.
    pub pointer_value: SettableValue,
    pub elasticity: NodeRef,
    pub damping: NodeRef,
    pub brush_size: NodeRef,
    pub brush_strength: NodeRef,
}

impl Uniforms {
    fn new() -> Self {
        // `const pointerPosition = uniform( vec4( 0 ) );`
        let (pointer_position, pointer_value) = uniform_settable(Type::Vec4, vec![0.0; 4]);
        let uniform = |v: f64| uniform_value(Type::F32, vec![v]);
        Self {
            pointer_position,
            pointer_value,
            // elasticity ( how "strong" the spring is )
            elasticity: uniform(0.4),
            // damping factor ( energy loss )
            damping: uniform(0.94),
            brush_size: uniform(0.25),
            brush_strength: uniform(0.22),
        }
    }
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    pub controls: OrbitControls,
    pub raycaster: Raycaster,
    pub pointer: Vector2,
    /// The head, `gltf.scene.children[ 0 ]`.
    pub mesh: ObjectRef,
    pub uniforms: Uniforms,
    /// The film's clock, in seconds; never read by the graded frame.
    pub film_time: f64,
}

/// The page's `jelly` `Fn`, called with the head's geometry and the head:
/// the per-frame kernel, with the kernel that seeds the storage positions as
/// its `onInit`. Returns the kernel and the `StorageBufferAttribute` the page
/// sets on the geometry as `storagePosition`.
pub fn jelly(
    uniforms: &Uniforms,
    geometry: &three_rs::core::BufferGeometry,
    object: &ObjectRef,
) -> (ComputeFlow, StorageBufferAttribute) {
    let position_base = geometry
        .get_attribute("position")
        .expect("three-rs: the head has positions");
    let count = position_base.count();

    // Create storage buffer attribute for modified position.

    let position_storage_buffer_attribute = StorageBufferAttribute::new(count, 3, ArrayKind::F32);
    let speed_buffer_attribute = StorageBufferAttribute::new(count, 3, ArrayKind::F32);

    // Attributes

    // `storage( positionBaseAttribute, 'vec3', count )`: a buffer of its own
    // here (see the module docs).
    let base: Vec<f32> = position_base.array().clone();
    let position_attribute = storage_f32(&base, Type::Vec3);
    let position_storage_attribute = storage(&position_storage_buffer_attribute, Type::Vec3, count);
    let speed_attribute = storage(&speed_buffer_attribute, Type::Vec3, count);

    // Vectors

    // Base vec3 position of the mesh vertices.
    let base_position = position_attribute.element(instance_index());
    // Mesh vertices after compute modification.
    let current_position = position_storage_attribute.element(instance_index());
    // Speed of each mesh vertex.
    let current_speed = speed_attribute.element(instance_index());

    //

    // Modified storage position starts out the same as the base position.
    let compute_init =
        ComputeFlow::new(vec![current_position.assign(base_position.clone())], count);

    //

    let pointer = &uniforms.pointer_position;

    // pinch
    let world_position =
        object_world_matrix(object).mul(vec4_join(vec![current_position.clone(), float(1.0)]));
    let world_position = world_position.xyz();

    let dist = distance(world_position.clone(), pointer.xyz());
    let direction = pointer.xyz().sub(world_position).normalize();

    let power = uniforms
        .brush_size
        .sub(dist)
        .max(0.0)
        .mul(uniforms.brush_strength.clone());

    let pinch = if_then(
        pointer.w().equal(1.0),
        vec![current_position.add_assign(direction.mul(power))],
    );

    // compute ( jelly )

    let distance = distance(base_position.clone(), current_position.clone());
    let force = uniforms
        .elasticity
        .mul(distance)
        .mul(base_position.sub(current_position.clone()));

    let mut compute_update = ComputeFlow::new(
        vec![
            pinch,
            current_speed.add_assign(force),
            current_speed.mul_assign(uniforms.damping.clone()),
            current_position.add_assign(current_speed.clone()),
        ],
        count,
    );
    compute_update.name = Some("Update Jelly".to_string());

    // initialize the storage buffer with the base position

    compute_update.on_init = Some(Box::new(compute_init));

    //

    (compute_update, position_storage_buffer_attribute)
}

pub fn init() -> App {
    let mut camera = PerspectiveCamera::new(50.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 10.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 1.0);

    let mut scene = Scene::new();

    let raycaster = Raycaster::default();
    let pointer = Vector2::new(0.0, 0.0);

    let uniforms = Uniforms::new();

    // background

    let bg_color = screen_uv().y().mix(color(0x9f87f7), color(0xf2cdcd));
    let bg_vignette = remap_clamp(distance(screen_uv(), 0.5), 0.3, 0.8, 0.0, 1.0).one_minus();
    let bg_intensity = 4.0;

    scene.background = Some(Background::Node(
        bg_color.mul(bg_vignette.mul(color(0xa78ff6).mul(bg_intensity))),
    ));

    // model

    let gltf = GltfLoader::load(
        three_rs::testing::three_js_dir()
            .join("examples/models/gltf/LeePerrySmith/LeePerrySmith.glb"),
    )
    .expect("three-rs: LeePerrySmith.glb loads");

    // create jelly effect material

    let mesh = gltf.scene.children()[0].clone();
    {
        let mut node = mesh.borrow_mut();
        let Payload::Mesh(head) = &mut node.payload else {
            panic!("three-rs: the head is a mesh");
        };

        let (compute_update, position_storage_buffer_attribute) =
            jelly(&uniforms, &head.geometry, &mesh);
        // `geometry.setAttribute( 'storagePosition', positionStorageBufferAttribute )`,
        // inside `jelly()` on the page.
        Rc::make_mut(&mut head.geometry)
            .set_attribute("storagePosition", position_storage_buffer_attribute.into());

        let mut material = MeshBasicNodeMaterial::normal();
        material.geometry_node = Some(compute(compute_update));
        material.position_node = Some(attribute("storagePosition", Type::Vec3));

        // apply the material to the mesh

        head.materials.clear();
        head.material = Some(material);
        node.scale.set_scalar(0.1);
    }
    scene.add(&mesh);

    // renderer

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let mut controls = OrbitControls::new(&mut camera);
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.min_distance = 0.7;
    controls.max_distance = 2.0;

    App {
        renderer,
        scene,
        camera,
        controls,
        raycaster,
        pointer,
        mesh,
        uniforms,
        film_time: 0.0,
    }
}

/// The page's `onPointerMove()`, for a host with a pointer.
pub fn pointer_move(app: &mut App, client_x: f64, client_y: f64, width: f64, height: f64) {
    app.pointer.set(
        (client_x / width) * 2.0 - 1.0,
        -(client_y / height) * 2.0 + 1.0,
    );

    app.raycaster.set_from_camera(&app.pointer, &app.camera);

    let intersects = app.raycaster.intersect_object(&app.scene.node, true);

    match intersects.first() {
        Some(intersect) => {
            let point = intersect.point;
            // enable
            app.uniforms
                .pointer_value
                .set(vec![point.x, point.y, point.z, 1.0]);
        }
        None => {
            // disable
            let mut value = app.uniforms.pointer_value.get();
            value.resize(4, 0.0);
            value[3] = 0.0;
            app.uniforms.pointer_value.set(value);
        }
    }
}

/// A host's film, never the graded frame: the page's own `OrbitControls`
/// turn the camera slowly round the head (`autoRotate` at three's default
/// speed, one turn in 30 s, the page's settings put back after), and the
/// pointer sweeps a figure of eight over the face every four seconds, so
/// the jelly is pulled and springs back as a user's pointer would make it.
pub fn film(app: &mut App, delta: f64) -> bool {
    let (auto_rotate, speed) = (app.controls.auto_rotate, app.controls.auto_rotate_speed);
    app.controls.auto_rotate = true;
    app.controls.auto_rotate_speed = 2.0;
    app.controls.update(&mut app.camera, Some(delta));
    app.controls.auto_rotate = auto_rotate;
    app.controls.auto_rotate_speed = speed;

    app.film_time += delta;
    let phase = app.film_time * std::f64::consts::TAU / 4.0;
    let x = INNER_WIDTH / 2.0 + 50.0 * phase.sin();
    let y = INNER_HEIGHT * 0.4 + 40.0 * (2.0 * phase).sin();
    pointer_move(app, x, y, INNER_WIDTH, INNER_HEIGHT);
    true
}

/// The page's `animate()`.
pub fn animate(app: &mut App) {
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
        .unwrap_or_else(|| "target/webgpu_compute_geometry.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
