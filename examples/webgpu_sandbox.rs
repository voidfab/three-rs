//! Port of `three.js/examples/webgpu_sandbox.html`, calling the three-rs API in
//! the same order the page's `init()` and `animate()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. The clock is pinned at 0, so
//! `time` is 0 in every node, and `Math.random()` is the harness' seeded
//! sequence, which only the point cloud draws from.
//!
//! # What this page is
//!
//! Six unrelated objects around the origin, each an ingredient graded by
//! another page, put together:
//!
//! * a box whose `MeshBasicNodeMaterial` mixes the UV grid with `checker()`
//!   on a `time`-scrolled UV, half and half;
//! * a sphere pushed out along its normal by a displacement texture, coloured
//!   by the same read;
//! * a plane coloured by a 512² red `DataTexture` plus `color( 0x0000ff )`,
//!   transparent;
//! * a KTX2 (UASTC) plane, its UVs flipped for the `flipY = false` texture,
//!   with an `oscSine()` emissive and alpha test — both read `oscSine( 0 )`,
//!   which is 0;
//! * a cloud of 1000 random points coloured by their position;
//! * a closed line square coloured by a `color` attribute that is the
//!   position attribute itself.
//!
//! # The graded frame
//!
//! `renderer.setAnimationLoop( animate )` comes before `await
//! renderer.init()`. Three's `init()` starts the animation loop, and the loop
//! runs `animate()` once at once — before the box exists, so that call turns
//! nothing — and the harness' one `requestAnimationFrame` is the frame it
//! grades: the box turned once, by 0.01 about x and 0.02 about y. [`init`]
//! builds the scene, and [`animate`] is that second call.
//!
//! The inspector draws nothing into the frame and is left out, but `new
//! Inspector()` comes before the points and draws from `Math.random()`: the
//! five draws [`INSPECTOR_RANDOM_DRAWS`] skips.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::{box_geometry_default, sphere_geometry};
use three_rs::nodes::tsl::{
    attribute, checker, color, mix, normal_local, osc_sine, position_local, texture, texture_uv,
    time, uv, vec2,
};
use three_rs::nodes::Type;
use three_rs::testing::DeterministicRandom;
use three_rs::textures::{Texture, Wrapping};
use three_rs::{
    plane_geometry, BufferGeometry, Color, Ktx2Loader, Line, LineBasicNodeMaterial, Mesh,
    MeshBasicNodeMaterial, ObjectRef, PerspectiveCamera, Points, PointsNodeMaterial, Renderer,
    RendererParameters, Scene, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `Math.random()` draws `new Inspector()` makes — the same five
/// `webgpu_mesh_batch` documents, from the `List` constructors of the
/// inspector's tabs. `renderer.inspector = new Inspector()` is set before the
/// point cloud draws its positions, so those start five draws in.
pub const INSPECTOR_RANDOM_DRAWS: usize = 5;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    /// The page's module-level `box`.
    pub box_mesh: ObjectRef,
}

/// `createDataTexture()`: 512² RGBA8 of `new THREE.Color( 0xff0000 )`, each
/// channel `Math.floor( c * 255 )`.
fn create_data_texture() -> Texture {
    let color = Color::from_hex(0xff0000);
    let (width, height) = (512u32, 512u32);
    let size = (width * height) as usize;
    let r = (color.r * 255.0).floor() as u8;
    let g = (color.g * 255.0).floor() as u8;
    let b = (color.b * 255.0).floor() as u8;
    let mut data = Vec::with_capacity(4 * size);
    for _ in 0..size {
        data.extend_from_slice(&[r, g, b, 255]);
    }
    // `new THREE.DataTexture( data, width, height, THREE.RGBAFormat );
    // texture.needsUpdate = true` — a fresh texture uploads on first use.
    Texture::data_rgba8(width, height, data)
}

/// `flipY( geometry )`: correct UVs to be compatible with `flipY = false`
/// textures.
fn flip_y(mut geometry: BufferGeometry) -> BufferGeometry {
    {
        let uv = geometry
            .get_attribute_mut("uv")
            .expect("a PlaneGeometry has uvs");
        for i in 0..uv.count() {
            let y = uv.get_y(i);
            uv.set_y(i, 1.0 - y);
        }
    }
    geometry
}

pub fn init() -> App {
    // `new THREE.PerspectiveCamera( 70, window.innerWidth /
    // window.innerHeight, 0.1, 10 ); camera.position.z = 4`.
    let camera = PerspectiveCamera::new(70.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 10.0);
    camera.node.borrow_mut().position.z = 4.0;

    let mut scene = Scene::new();
    scene.background = Some(three_rs::Background::Color(Color::from_hex(0x222222)));

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // textures

    let texture_loader = three_rs::TextureLoader::new();
    let uv_texture = texture_loader
        .load(examples_dir().join("textures/uv_grid_opengl.jpg"))
        .expect("uv_grid_opengl.jpg");
    uv_texture.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);

    let texture_displace = texture_loader
        .load(examples_dir().join("textures/transition/transition1.png"))
        .expect("transition1.png");
    texture_displace.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);

    let ktx_loader = Ktx2Loader::new().detect_support(&renderer);
    let ktx_texture = ktx_loader
        .load(examples_dir().join("textures/ktx2/2d_uastc.ktx2"))
        .and_then(|texture| texture.into_texture())
        .expect("2d_uastc.ktx2");

    // box mesh test

    let geometry_box = Rc::new(box_geometry_default());
    let mut material_box = MeshBasicNodeMaterial::new();

    let timer_scale_node = time().mul(vec2(-0.5, 0.1));
    let animate_uv = uv().add(timer_scale_node);

    let texture_node = texture_uv(&uv_texture, animate_uv.clone());

    material_box.color_node = Some(mix(texture_node, checker(animate_uv), 0.5));

    let box_mesh = Mesh::new(geometry_box, material_box);
    box_mesh.borrow_mut().position.set(0.0, 1.0, 0.0);
    scene.add(&box_mesh);

    // displace example

    let geometry_sphere = Rc::new(sphere_geometry(0.5, 64, 64));
    let mut material_sphere = MeshBasicNodeMaterial::new();

    let displace_y = texture(&texture_displace).x().mul(0.25);

    let displace = normal_local().mul(displace_y.clone());

    material_sphere.color_node = Some(displace_y);
    material_sphere.position_node = Some(position_local().add(displace));

    let sphere = Mesh::new(geometry_sphere, material_sphere);
    sphere.borrow_mut().position.set(-2.0, -1.0, 0.0);
    scene.add(&sphere);

    // data texture

    let geometry_plane = Rc::new(plane_geometry(1.0, 1.0, 1, 1));
    let mut material_plane = MeshBasicNodeMaterial::new();
    material_plane.color_node = Some(texture(&create_data_texture()).add(color(0x0000FF)));
    material_plane.transparent = true;

    let plane = Mesh::new(geometry_plane, material_plane);
    plane.borrow_mut().position.set(0.0, -1.0, 0.0);
    scene.add(&plane);

    // compressed texture

    let mut material_compressed = MeshBasicNodeMaterial::new();
    material_compressed.color_node = Some(texture(&ktx_texture));
    material_compressed.emissive_node =
        Some(osc_sine(time()).mix(color(0x663300), color(0x0000FF)));
    material_compressed.alpha_test_node = Some(osc_sine(time()));
    material_compressed.transparent = true;

    let geo = Rc::new(flip_y(plane_geometry(1.0, 1.0, 1, 1)));
    let plane_compressed = Mesh::new(geo, material_compressed);
    plane_compressed.borrow_mut().position.set(-2.0, 1.0, 0.0);
    scene.add(&plane_compressed);

    // points

    let mut random = DeterministicRandom::new();
    random.skip(INSPECTOR_RANDOM_DRAWS);
    let points: Vec<Vector3> = (0..1000)
        .map(|_| {
            // `new THREE.Vector3().random().subScalar( 0.5 )`.
            let x = random.next();
            let y = random.next();
            let z = random.next();
            let mut point = Vector3::new(x, y, z);
            point.sub_scalar(0.5);
            point
        })
        .collect();

    let mut geometry_points = BufferGeometry::new();
    geometry_points.set_from_points(&points);

    let mut material_points = PointsNodeMaterial::points();
    material_points.color_node = Some(position_local().mul(3.0));

    let point_cloud = Points::new(Rc::new(geometry_points), material_points);
    point_cloud.borrow_mut().position.set(2.0, -1.0, 0.0);
    scene.add(&point_cloud);

    // lines

    let mut geometry_line = BufferGeometry::new();
    geometry_line.set_from_points(&[
        Vector3::new(-0.5, -0.5, 0.0),
        Vector3::new(0.5, -0.5, 0.0),
        Vector3::new(0.5, 0.5, 0.0),
        Vector3::new(-0.5, 0.5, 0.0),
        Vector3::new(-0.5, -0.5, 0.0),
    ]);
    // `geometryLine.setAttribute( 'color', geometryLine.getAttribute(
    // 'position' ) )` — the same attribute under a second name.
    let position = geometry_line
        .get_attribute("position")
        .expect("setFromPoints writes position")
        .clone();
    geometry_line.set_attribute("color", position);

    // `new THREE.LineBasicNodeMaterial()`: white.
    let mut material_line = LineBasicNodeMaterial::line(Color::from_hex(0xffffff));
    material_line.color_node = Some(attribute("color", Type::Vec3));

    let line = Line::new(Rc::new(geometry_line), material_line);
    line.borrow_mut().position.set(2.0, 1.0, 0.0);
    scene.add(&line);

    App {
        renderer,
        scene,
        camera,
        box_mesh,
    }
}

/// The page's `animate()`: turn the box, render.
pub fn animate(app: &mut App) {
    {
        let mut node = app.box_mesh.borrow_mut();
        let (x, y, z) = (node.rotation.x, node.rotation.y, node.rotation.z);
        node.set_rotation(x + 0.01, y + 0.02, z);
    }

    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();

    app.renderer.set_size(width, height);
}

/// The example's controls, for a host that has a pointer. `None` here: the
/// page creates none.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// The controls and the camera at once, for a host delivering pointer events.
/// `None` here: the page creates no controls.
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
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
        .unwrap_or_else(|| "target/webgpu_sandbox.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
