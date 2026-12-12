//! Port of `three.js/examples/webgpu_cubemap_dynamic.html`, calling the
//! three-rs API in the same order the page's `init()` and `animation()` do.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. Nothing on the page draws from
//! `Math.random()`.
//!
//! # What this page is
//!
//! A mirror ball (`IcosahedronGeometry( 15, 8 )`, metalness 1, roughness
//! 0.05) whose environment is **rendered every frame**: a `CubeCamera` at the
//! origin draws the scene, minus the ball, into a 256² half-float
//! `CubeRenderTarget` with a generated mip chain, and the ball's `envMap` is
//! that target's texture. A `MeshStandardNodeMaterial` reads an `envMap`
//! through a PMREM of it, and `CubeCamera.update()` marks the texture
//! `needsPMREMUpdate`, so the PMREM is rebuilt from each frame's faces before
//! the ball is drawn.
//!
//! What the ball reflects: the Pisa HDR cube (`pisaHDR/*.hdr`, the background
//! and the scene's environment), a uv-grid box and a uv-grid torus knot, each
//! on a circle of radius 30 driven by the animation's timestamp and spinning
//! by 0.02 / 0.03 a frame. The knot's `envMap` is the Pisa cube itself, read
//! through the same PMREM as the scene's. `ACESFilmicToneMapping`;
//! `OrbitControls` auto-rotates.
//!
//! Under the pinned clock the timestamp is 0: the box sits at `( 30, 0, 0 )`
//! and the knot at `30 * ( cos 10, sin 10, sin 10 )`.

use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::{box_geometry, icosahedron_geometry, torus_knot_geometry};
use three_rs::loaders::HdrCubeTextureLoader;
use three_rs::materials::ToneMapping;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::objects::Background;
use three_rs::textures::{MinFilter, TextureFilter};
use three_rs::utils::now_ms;
use three_rs::{
    Color, CubeCamera, CubeRenderTarget, Mesh, MeshBasicNodeMaterial, ObjectRef, PerspectiveCamera,
    Renderer, RendererParameters, Scene, TextureLoader, TextureType,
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
    /// The Pisa cube's PMREM: the scene's environment and the knot's
    /// `envMap`.
    pub environment: PmremEnvironment,
    /// The PMREM of the cube camera's target, the ball's `envMap`.
    pub dynamic_environment: PmremEnvironment,
    pub cube_camera: CubeCamera,
    pub cube: ObjectRef,
    pub sphere: ObjectRef,
    pub torus: ObjectRef,
    /// The page's `controls`.
    pub controls: OrbitControls,
}

pub fn init() -> App {
    // `new THREE.PerspectiveCamera( 60, window.innerWidth /
    // window.innerHeight, 1, 1000 )`, `camera.position.z = 75`.
    let mut camera = PerspectiveCamera::new(60.0, INNER_WIDTH / INNER_HEIGHT, 1.0, 1000.0);
    camera.node.borrow_mut().position.z = 75.0;

    let mut scene = Scene::new();

    let uv_texture = TextureLoader::new()
        .load(examples_dir().join("textures/uv_grid_opengl.jpg"))
        .expect("uv_grid_opengl.jpg");

    // `await new HDRCubeTextureLoader().setPath( './textures/cube/pisaHDR/'
    // ).loadAsync( hdrUrls )`, then the two filters. `generateMipmaps` stays
    // what the loader left it.
    let texture = HdrCubeTextureLoader::new()
        .set_path(examples_dir().join("textures/cube/pisaHDR/"))
        .load(["px.hdr", "nx.hdr", "py.hdr", "ny.hdr", "pz.hdr", "nz.hdr"])
        .expect("pisaHDR");
    texture.set_filters(MinFilter::LinearMipmapLinear, TextureFilter::Linear);

    // `scene.background = texture; scene.environment = texture`. The
    // environment is `pmremTexture( texture )`, built by the first update.
    scene.background = Some(Background::CubeTexture(texture.clone()));
    let environment = PmremEnvironment::new(&texture);
    scene.environment = Some(environment.handle());

    //

    // `new THREE.CubeRenderTarget( 256 )` with `texture.type =
    // HalfFloatType`, both filters and `generateMipmaps = true`.
    let cube_render_target = CubeRenderTarget::new(256, TextureType::HalfFloat).unwrap();
    cube_render_target
        .texture
        .set_filters(MinFilter::LinearMipmapLinear, TextureFilter::Linear);
    cube_render_target.texture.set_generate_mipmaps(true);

    let cube_camera = CubeCamera::new(1.0, 1000.0, cube_render_target);

    //

    // `envMap: cubeRenderTarget.texture` is `pmremTexture(
    // cubeRenderTarget.texture )`, rebuilt whenever the cube camera renders.
    let dynamic_environment = PmremEnvironment::new(&cube_camera.render_target.texture);

    let mut material = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 0.05, 1.0);
    material.pmrem_env = Some(dynamic_environment.handle());

    let sphere = Mesh::new(Rc::new(icosahedron_geometry(15.0, 8)), material);
    scene.add(&sphere);

    let mut material1 = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 0.1, 0.0);
    material1.map = Some(uv_texture.clone());

    // `envMap: texture`: the same cube as the scene's environment, so the
    // same PMREM (three caches one per texture).
    let mut material2 = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 0.1, 0.0);
    material2.map = Some(uv_texture);
    material2.pmrem_env = Some(environment.handle());

    let cube = Mesh::new(Rc::new(box_geometry(15.0, 15.0, 15.0, 1, 1, 1)), material1);
    scene.add(&cube);

    let torus = Mesh::new(
        Rc::new(torus_knot_geometry(8.0, 3.0, 128, 16, 2.0, 3.0)),
        material2,
    );
    scene.add(&torus);

    //

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.tone_mapping = ToneMapping::AcesFilmic;

    let mut controls = OrbitControls::new(&mut camera);
    // The canvas the example renders at, standing in for the element's
    // `clientWidth` / `clientHeight`.
    controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
    controls.auto_rotate = true;

    App {
        renderer,
        scene,
        camera,
        environment,
        dynamic_environment,
        cube_camera,
        cube,
        sphere,
        torus,
        controls,
    }
}

/// The page's `animation( msTime )`.
pub fn animate(app: &mut App) {
    // `msTime` is the RAF timestamp — `performance.now()`.
    let time = now_ms() / 1000.0;

    {
        let mut cube = app.cube.borrow_mut();
        cube.position.x = time.cos() * 30.0;
        cube.position.y = time.sin() * 30.0;
        cube.position.z = time.sin() * 30.0;

        let rotation = cube.rotation;
        cube.set_rotation(rotation.x + 0.02, rotation.y + 0.03, rotation.z);
    }

    {
        let mut torus = app.torus.borrow_mut();
        torus.position.x = (time + 10.0).cos() * 30.0;
        torus.position.y = (time + 10.0).sin() * 30.0;
        torus.position.z = (time + 10.0).sin() * 30.0;

        let rotation = torus.rotation;
        torus.set_rotation(rotation.x + 0.02, rotation.y + 0.03, rotation.z);
    }

    // `material.visible = false`: the ball is the only mesh with that
    // material, so hiding the mesh hides the same draws.
    app.sphere.borrow_mut().visible = false;

    // The scene's own PMREM (`scene.environment`) is built before the cube
    // camera's render reads it, as three's first `updateBefore()` builds it.
    app.environment.update(&mut app.renderer).unwrap();
    app.cube_camera.update(&mut app.renderer, &mut app.scene);

    app.sphere.borrow_mut().visible = true;

    app.controls.update(&mut app.camera, None);

    // `PMREMNode.updateBefore()` for the ball's `envMap`: the cube camera has
    // just moved the target's `pmremVersion`.
    app.dynamic_environment.update(&mut app.renderer).unwrap();
    app.renderer.render(&app.scene, &mut app.camera);
}

/// The page's `onWindowResized()`.
///
/// The rung harness never calls this — the graded frame is always
/// 800 x 500 — but the viewer and the browser shell do, so the example
/// owns its own reaction to a resized canvas instead of the host
/// guessing at one.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.renderer.set_size(width, height);

    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
}

/// The example's controls, for a host that has a pointer.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.controls)
}

/// The controls and the camera at once, which every one of the controls'
/// event handlers needs: the JS holds the camera as `this.object` and Rust
/// cannot, so `pointer_move` and the rest take it as an argument.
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
        .unwrap_or_else(|| "target/webgpu_cubemap_dynamic.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
