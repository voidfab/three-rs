//! Port of `three.js/examples/webgpu_compute_texture_pingpong.html`, calling
//! the three-rs API in the same order the page's `init()` and `render()` do.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1, and the frame graded is the first
//! `render()`. `Math.random()` is three's deterministic one
//! (`test/e2e/deterministic-injection.js`); the page has no inspector, so its
//! draws are the first.
//!
//! # What this page is
//!
//! Two 512 x 512 half-float storage textures, ping and pong. A kernel fills
//! ping with hashed noise from a seed (`fract( sin( dot ) * 43758.5453 )`,
//! three differences of it per texel); each frame a second kernel reads one
//! texture through a read-only storage binding (`.load()`, `textureLoad`),
//! averages five texels in an X and writes the result, brightened by 5%, into
//! the other, and the frame shows the one just written on a unit plane under
//! an orthographic camera. Once a second (on the ping phase) the seed is
//! drawn again and the noise starts over, so the page flickers from sharp
//! noise to a blur that brightens.
//!
//! On the graded frame (`performance.now()` pinned at 0, so `seconds` is 0
//! and differs from `lastUpdate`'s -1) the seed is drawn and the noise made
//! again, ping is blurred once into pong, and pong is drawn.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::cameras::OrthographicCamera;
use three_rs::nodes::node::{SettableValue, StorageAccess};
use three_rs::nodes::tsl::{
    float, instance_index, ivec2, join, storage_texture, texture_store, uint, uniform_settable,
    vec2, vec2_join, vec4_join, StorageTextureNode,
};
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::testing::DeterministicRandom;
use three_rs::{
    plane_geometry, Color, Mesh, MeshBasicNodeMaterial, ObjectRef, PerspectiveCamera, Renderer,
    RendererParameters, Scene, Texture,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `const width = 512, height = 512;`
pub const WIDTH: u32 = 512;
pub const HEIGHT: u32 = 512;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: OrthographicCamera,
    pub plane: ObjectRef,
    pub ping_texture: Texture,
    pub pong_texture: Texture,
    pub compute_init: ComputeFlow,
    pub compute_to_ping: ComputeFlow,
    pub compute_to_pong: ComputeFlow,
    /// `seed`, `uniform( new THREE.Vector2() )`.
    pub seed: SettableValue,
    pub phase: bool,
    pub last_update: f64,
    pub random: DeterministicRandom,
}

/// `rand2( n )`: `n.dot( vec2( 12.9898, 4.1414 ) ).sin().mul( 43758.5453
/// ).fract()`.
fn rand2(n: NodeRef) -> NodeRef {
    n.dot(vec2(12.9898, 4.1414)).sin().mul(43758.5453).fract()
}

/// `computeInit().compute( width * height )`: hashed noise into ping.
fn compute_init(write_ping: &StorageTextureNode, seed: &NodeRef) -> ComputeFlow {
    let pos_x = instance_index().modulo(uint(WIDTH));
    let pos_y = instance_index().div(uint(WIDTH));
    // `uvec2( posX, posY )`
    let index_uv = join(Type::UVec2, vec![pos_x.clone(), pos_y.clone()]);
    let uv = vec2_join(vec![
        pos_x.to(Type::F32).div(f64::from(WIDTH)),
        pos_y.to(Type::F32).div(f64::from(HEIGHT)),
    ]);

    let r = rand2(uv.add(seed.mul(100.0))).sub(rand2(uv.add(seed.mul(300.0))));
    let g = rand2(uv.add(seed.mul(200.0))).sub(rand2(uv.add(seed.mul(300.0))));
    let b = rand2(uv.add(seed.mul(200.0))).sub(rand2(uv.add(seed.mul(100.0))));

    ComputeFlow::new(
        vec![texture_store(
            write_ping,
            index_uv,
            vec4_join(vec![r, g, b, float(1.0)]),
        )],
        (WIDTH * HEIGHT) as usize,
    )
}

/// `blur( readTex, uv )`: five texels in an X, averaged.
fn blur(read_tex: &StorageTextureNode, uv: &NodeRef) -> NodeRef {
    let c0 = read_tex.load(uv.add(ivec2(-1, 1)));
    let c1 = read_tex.load(uv.add(ivec2(-1, -1)));
    let c2 = read_tex.load(uv.add(ivec2(0, 0)));
    let c3 = read_tex.load(uv.add(ivec2(1, -1)));
    let c4 = read_tex.load(uv.add(ivec2(1, 1)));

    c0.add(c1).add(c2).add(c3).add(c4).div(5.0)
}

/// `computePingPong( readTex, writeTex ).compute( width * height )`.
fn compute_ping_pong(read_tex: &StorageTextureNode, write_tex: &StorageTextureNode) -> ComputeFlow {
    let pos_x = instance_index().modulo(uint(WIDTH));
    let pos_y = instance_index().div(uint(WIDTH));
    // `ivec2( int( posX ), int( posY ) )`
    let index_uv = ivec2(pos_x.to(Type::I32), pos_y.to(Type::I32));

    let color = blur(read_tex, &index_uv);

    ComputeFlow::new(
        vec![texture_store(
            write_tex,
            index_uv,
            vec4_join(vec![color.xyz().mul(1.05), float(1.0)]),
        )],
        (WIDTH * HEIGHT) as usize,
    )
}

pub fn init() -> App {
    let aspect = INNER_WIDTH / INNER_HEIGHT;
    let mut camera = OrthographicCamera::new(-aspect, aspect, 1.0, -1.0, 0.0, 2.0);
    camera.object.position.z = 1.0;
    camera.update_matrix_world();

    let scene = Scene::new();

    // texture

    let ping_texture = Texture::storage(WIDTH, HEIGHT);
    let pong_texture = Texture::storage(WIDTH, HEIGHT);

    // `const hdr = true`: `HalfFloatType` with the default `RGBAFormat`.
    ping_texture.set_format(wgpu::TextureFormat::Rgba16Float);
    pong_texture.set_format(wgpu::TextureFormat::Rgba16Float);

    let (seed_node, seed) = uniform_settable(Type::Vec2, vec![0.0, 0.0]);

    // Create storage texture nodes with proper access
    let write_ping = storage_texture(&ping_texture).set_access(StorageAccess::WriteOnly);
    let read_ping = storage_texture(&ping_texture).set_access(StorageAccess::ReadOnly);
    let write_pong = storage_texture(&pong_texture).set_access(StorageAccess::WriteOnly);
    let read_pong = storage_texture(&pong_texture).set_access(StorageAccess::ReadOnly);

    let compute_init = compute_init(&write_ping, &seed_node);

    // compute loop: read from one texture, blur, write to another
    let compute_to_pong = compute_ping_pong(&read_ping, &write_pong);
    let compute_to_ping = compute_ping_pong(&read_pong, &write_ping);

    //

    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(0xffffff);
    material.map = Some(pong_texture.clone());

    let plane = Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), material);
    scene.add(&plane);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // compute init

    renderer.compute(&compute_init).unwrap();

    App {
        renderer,
        scene,
        camera,
        plane,
        ping_texture,
        pong_texture,
        compute_init,
        compute_to_ping,
        compute_to_pong,
        seed,
        phase: true,
        last_update: -1.0,
        random: DeterministicRandom::new(),
    }
}

/// The page's `render()`.
pub fn animate(app: &mut App) {
    let time = three_rs::utils::now_ms();
    let seconds = (time / 1000.0).floor();

    // reset every second

    if app.phase && seconds != app.last_update {
        let (x, y) = (app.random.next(), app.random.next());
        app.seed.set(vec![x, y]);

        app.renderer.compute(&app.compute_init).unwrap();

        app.last_update = seconds;
    }

    // compute step

    let step = if app.phase {
        &app.compute_to_pong
    } else {
        &app.compute_to_ping
    };
    app.renderer.compute(step).unwrap();

    let map = if app.phase {
        app.pong_texture.clone()
    } else {
        app.ping_texture.clone()
    };
    {
        let mut plane = app.plane.borrow_mut();
        let mesh = plane.mesh_mut().expect("three-rs: the plane is a mesh");
        mesh.material
            .as_mut()
            .expect("three-rs: the plane has its material")
            .map = Some(map);
    }

    app.phase = !app.phase;

    // render step

    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`: the frustum keeps its height of 2 and
/// widens to the new aspect.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.renderer.set_size(width, height);

    let aspect = width / height;
    let frustum_height = app.camera.top - app.camera.bottom;
    app.camera.left = -frustum_height * aspect / 2.0;
    app.camera.right = frustum_height * aspect / 2.0;
    app.camera.update_projection_matrix();
}

/// The example's controls, for a host that has a pointer. `None` here:
/// the page creates none.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// The controls and the camera at once, for a host delivering pointer events.
/// `None` here: the page creates no controls.
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
}

fn main() {
    three_rs::testing::pin_time(Some(0.0));
    let mut app = init();
    println!("adapter: {:?}", app.renderer.adapter_info());
    animate(&mut app);

    let (width, height, pixels) = app.renderer.read_canvas_pixels().unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "target/webgpu_compute_texture_pingpong.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
