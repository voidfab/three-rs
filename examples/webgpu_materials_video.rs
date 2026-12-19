//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_materials_video.html`, calling the
//! three-rs API in the same order the page's `init()` / `render()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1.
//!
//! # What this page is
//!
//! The Sintel trailer (`textures/sintel.mp4`, read from the three.js
//! checkout at run time, never committed) as a [`VideoTexture`] on a wall of
//! 20 x 10 boxes, each box's UVs cut to its own cell of the frame
//! (`change_uvs`), each a `MeshPhongMaterial` tinted by a hue across the wall
//! and a saturation down it, lit by one directional light. The page offers
//! `sintel.ogv` first; the port takes the `.mp4`, which is what the Mac's
//! decoder reads (and what Chrome plays: it no longer decodes Theora).
//!
//! The video: `video.play()`, and its `play` handler seeks to 3 s. three's
//! `deterministic-injection.js` then holds the element there (playback rate
//! 0, paused once `play()` settles), and its grader waits for that frame
//! (`_videosReady`), so the graded frame is the trailer at 3 s. Here the
//! element ([`Video`]) is seeked before the texture is made and plays by the
//! page clock, which the harness pins at 0.
//!
//! Per frame the hues turn with `Date.now()` (pinned at 0 under the
//! harness); from the 201st frame on, the boxes drift by the random
//! `dx` / `dy` each was given (`Math.random()`, the harness's seeded
//! sequence, [`DeterministicRandom`]: two draws a box, columns outer), and
//! every 1000th frame turns them back. The mouse moves the camera; with no
//! mouse it stays at `( 0, 0, 500 )`.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::box_geometry;
use three_rs::math::Vector3;
use three_rs::testing::DeterministicRandom;
use three_rs::video::Video;
use three_rs::{
    Color, ColorSpace, DirectionalLight, Mesh, MeshPhongNodeMaterial, ObjectRef, PerspectiveCamera,
    Renderer, RendererParameters, Scene, VideoTexture,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `xgrid`, `ygrid`.
const XGRID: usize = 20;
const YGRID: usize = 10;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

/// One box: its mesh, its material's `hue` and `saturation`, its drift.
pub struct Cube {
    pub mesh: ObjectRef,
    pub hue: f64,
    pub saturation: f64,
    pub dx: f64,
    pub dy: f64,
}

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    /// `texture`, over the page's `<video>`.
    pub texture: VideoTexture,
    pub cubes: Vec<Cube>,
    /// The page's `counter`.
    pub counter: u64,
    /// `mouseX`, `mouseY`: no pointer, so 0.
    pub mouse: (f64, f64),
}

/// `change_uvs( geometry, unitx, unity, offsetx, offsety )`.
fn change_uvs(
    geometry: &mut three_rs::BufferGeometry,
    unitx: f64,
    unity: f64,
    offsetx: f64,
    offsety: f64,
) {
    let uv = geometry
        .get_attribute_mut("uv")
        .expect("BoxGeometry has uvs");
    let mut uvs = uv.array_mut();
    for pair in uvs.chunks_exact_mut(2) {
        pair[0] = ((f64::from(pair[0]) + offsetx) * unitx) as f32;
        pair[1] = ((f64::from(pair[1]) + offsety) * unity) as f32;
    }
}

pub fn init() -> App {
    // `new THREE.PerspectiveCamera( 40, aspect, 1, 10000 )`, z 500.
    let camera = PerspectiveCamera::new(40.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 10000.0);
    camera.node.borrow_mut().position.z = 500.0;

    let scene = Scene::new();

    // `new THREE.DirectionalLight( 0xffffff, 7 )`, at ( 0.5, 1, 1 ).normalize().
    let light = DirectionalLight::new(Color::from_hex(0xffffff), 7.0);
    {
        let mut direction = Vector3::new(0.5, 1.0, 1.0);
        direction.normalize();
        light.borrow_mut().position = direction;
    }
    scene.add(&light);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    // `video.play()`, and its `play` handler's `this.currentTime = 3`. The
    // element is `loop muted`.
    let mut video = Video::open(examples_dir().join("textures/sintel.mp4"))
        .expect("textures/sintel.mp4 (AVFoundation)");
    video.looping = true;
    video.play();
    video.set_current_time(3.0);

    // `new THREE.VideoTexture( video )`, `colorSpace = SRGBColorSpace`.
    let texture = VideoTexture::new(video).expect("the trailer's frame at 3 s");
    texture.texture().set_color_space(ColorSpace::Srgb);

    let ux = 1.0 / XGRID as f64;
    let uy = 1.0 / YGRID as f64;
    let xsize = 480.0 / XGRID as f64;
    let ysize = 204.0 / YGRID as f64;

    let mut random = DeterministicRandom::new();
    let mut cubes = Vec::with_capacity(XGRID * YGRID);
    for i in 0..XGRID {
        for j in 0..YGRID {
            let mut geometry = box_geometry(xsize, ysize, xsize, 1, 1, 1);
            change_uvs(&mut geometry, ux, uy, i as f64, j as f64);

            // `new THREE.MeshPhongMaterial( { color: 0xffffff, map: texture } )`,
            // then `color.setHSL( hue, saturation, 0.5 )` in the working
            // (linear) colour space.
            let hue = i as f64 / XGRID as f64;
            let saturation = 1.0 - j as f64 / YGRID as f64;
            let mut material = MeshPhongNodeMaterial::phong(Color::from_hex(0xffffff));
            material.map = Some(texture.texture());
            material
                .color
                .set_hsl(hue, saturation, 0.5, ColorSpace::LinearSrgb);

            let mesh = Mesh::new(Rc::new(geometry), material);
            {
                let mut object = mesh.borrow_mut();
                object.position.x = (i as f64 - XGRID as f64 / 2.0) * xsize;
                object.position.y = (j as f64 - YGRID as f64 / 2.0) * ysize;
                object.position.z = 0.0;
                object.scale.set(1.0, 1.0, 1.0);
            }
            scene.add(&mesh);

            let dx = 0.001 * (0.5 - random.next());
            let dy = 0.001 * (0.5 - random.next());
            cubes.push(Cube {
                mesh,
                hue,
                saturation,
                dx,
                dy,
            });
        }
    }

    App {
        renderer,
        scene,
        camera,
        texture,
        cubes,
        counter: 1,
        mouse: (0.0, 0.0),
    }
}

/// The page's `render()` (its animation loop), after the video's frame
/// callback (`requestVideoFrameCallback` setting `needsUpdate`).
pub fn animate(app: &mut App) {
    app.texture.update().expect("the trailer decodes");

    let time = three_rs::utils::date_now_ms() * 0.00005;

    {
        let mut node = app.camera.node.borrow_mut();
        node.position.x += (app.mouse.0 - node.position.x) * 0.05;
        node.position.y += (-app.mouse.1 - node.position.y) * 0.05;
    }
    // `camera.lookAt( scene.position )`: the scene sits at the origin.
    app.camera.look_at(&Vector3::new(0.0, 0.0, 0.0));

    for cube in &app.cubes {
        let h = (360.0 * (cube.hue + time) % 360.0) / 360.0;
        if let Some(material) = cube.mesh.borrow_mut().payload.material_mut() {
            material
                .color
                .set_hsl(h, cube.saturation, 0.5, ColorSpace::LinearSrgb);
        }
    }

    if app.counter % 1000 > 200 {
        for cube in &app.cubes {
            let mut object = cube.mesh.borrow_mut();
            let rotation = object.rotation;
            object.set_rotation(
                rotation.x + 10.0 * cube.dx,
                rotation.y + 10.0 * cube.dy,
                rotation.z,
            );
            object.position.x -= 150.0 * cube.dx;
            object.position.y += 150.0 * cube.dy;
            object.position.z += 300.0 * cube.dx;
        }
    }

    if app.counter.is_multiple_of(1000) {
        for cube in &mut app.cubes {
            cube.dx *= -1.0;
            cube.dy *= -1.0;
        }
    }

    app.counter += 1;

    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();

    app.renderer.set_size(width, height);
}

/// The page has no controls (the mouse moves the camera by hand).
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// No controls, so nothing for a host's pointer.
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
        .unwrap_or_else(|| "target/webgpu_materials_video.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
