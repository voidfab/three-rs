//! Port of `three.js/examples/webgpu_rendertarget_2d-array_3d.html`, calling
//! the three-rs API in the same order the page does. Ported from three.js r187
//! (5f610f5), MIT; see LICENSE-three.js.
//!
//! # What this page is
//!
//! Four views of one window, each with its own camera, scene and
//! `OrbitControls`. The head scan (`textures/3d/head256x256x109.zip`, one raw
//! 8-bit volume of 256 × 256 × 109, unpacked with fflate's `unzipSync`,
//! [`unzip_sync`]) is loaded twice, as a `DataArrayTexture` and as a
//! `Data3DTexture`, and each is shown by a
//! [`TextureHelper`](three_rs::addons::texture_helper::TextureHelper): a stack
//! of 109 see-through planes, one per layer or slice, its alpha the texel's
//! red. Those are the bottom two views. The top two show two render targets of
//! the same size — a `RenderTarget` with `depth: 109` (an array texture) and a
//! `RenderTarget3D` — through helpers of their own, while a 50 ms
//! `setInterval` copies the scan into them a layer at a time
//! (`renderer.setRenderTarget( target, layer )` and a `QuadMesh` sampling the
//! array texture's layer), so the targets fill up from the bottom of the head.
//!
//! # The frame
//!
//! Three's deterministic injection freezes `performance.now()` but not
//! `setInterval`, so three's own frame has however many layers the browser
//! copied before the harness grabbed it. Its frame here is taken with the
//! page's timers held to the frozen clock (`tools/dump-webgpu.mjs
//! --hold-timers`; docs/grader.md, "Locally graded on Metal, timers held"):
//! the load callback's own `loop()` has copied layer 0 and the interval has
//! not fired. The port's interval runs on the page's clock ([`animate`] fires
//! the copies due), so at time 0 it draws the same. The views' captions are
//! DOM over the canvas, which the port does not draw, so the page is graded on
//! three's canvas alone (`tools/dump-webgpu.mjs --canvas-only`).
//!
//! `FileLoader.load()` is asynchronous on the page, but the harness only fires
//! its RAF once the network is idle, so the helpers are always in the scenes
//! for the graded frame; here the archive is read synchronously.

use std::f64::consts::PI;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::texture_helper::TextureHelper;
use three_rs::loaders::unzip_sync;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    attribute, diffuse_color, distance, float, screen_uv, smoothstep, texture_array,
    uniform_settable, uv, vec2, vec4, vec4_join,
};
use three_rs::nodes::{NodeRef, Type};
use three_rs::renderer::RenderTargetOptions;
use three_rs::{
    Background, Color, Data3DTexture, MeshBasicNodeMaterial, MinFilter, PerspectiveCamera,
    QuadMesh, RenderTarget, Renderer, RendererParameters, Scene, Texture, TextureFilter, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `const size = { width: 256, height: 256, depth: 109 }`.
const WIDTH: u32 = 256;
const HEIGHT: u32 = 256;
const DEPTH: u32 = 109;

/// `setInterval( loop, 50 )`.
const LOOP_INTERVAL: f64 = 50.0;

fn examples_dir() -> std::path::PathBuf {
    three_rs::testing::three_js_dir().join("examples")
}

/// The page's `class View`: a rectangle of the window in `[ 0, 1 ]`, its
/// camera, scene and controls.
pub struct View {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
    pub camera: PerspectiveCamera,
    pub scene: Scene,
    pub controls: OrbitControls,
}

impl View {
    /// `new View( left, top, width, height )`, and the `OrbitControls` the
    /// page then adds to it.
    fn new(left: f64, top: f64, width: f64, height: f64) -> Self {
        let aspect = (INNER_WIDTH * width) / (INNER_HEIGHT * height);

        // Set up perspective camera
        let mut camera = PerspectiveCamera::new(50.0, aspect, 0.1, 100.0);
        camera.node.borrow_mut().position.set(-7.0, 0.0, 10.0);
        camera.look_at(&Vector3::new(0.0, 0.0, 0.0));
        camera.update_projection_matrix();

        let mut scene = Scene::new();

        // Flip Y and offset
        let normalized_uv = screen_uv().mul(vec2(1.0, -1.0)).add(vec2(0.0, 1.0));

        // Calculate viewport center in normalized coordinates
        let viewport_center = vec2(left + width * 0.5, top + height * 0.5);

        let distance_effect = smoothstep(0.0, 0.2, distance(normalized_uv, viewport_center));

        let base: NodeRef = Color::from_hex(if top > 0.0 { 0x212121 } else { 0x616161 }).into();
        let background_effect = base.sub(distance_effect.pow(0.3).mul(0.1));

        scene.background = Some(Background::Node(background_effect));

        let mut controls = OrbitControls::new(&mut camera);
        controls.set_element_size(INNER_WIDTH, INNER_HEIGHT);
        controls.min_distance = 1.0;
        controls.max_distance = 20.0;
        controls.min_azimuth_angle = -PI / 3.0;
        controls.max_azimuth_angle = PI / 3.0;
        controls.min_polar_angle = PI / 4.0;
        controls.max_polar_angle = PI / 1.25;
        controls.enable_damping = true;

        Self {
            left,
            top,
            width,
            height,
            camera,
            scene,
            controls,
        }
    }

    /// `view.updateSize( left, top, width, height )`.
    fn update_size(&mut self, inner_width: f64, inner_height: f64) {
        self.camera.aspect = (inner_width * self.width) / (inner_height * self.height);
        self.camera.update_projection_matrix();
    }
}

pub struct App {
    pub renderer: Renderer,
    pub views: Vec<View>,
    pub inner_width: f64,
    pub inner_height: f64,
    /// `fboArray`: `new RenderTarget( 256, 256, { depthBuffer: false, depth: 109 } )`.
    pub fbo_array: RenderTarget,
    /// `fbo3D`: `new RenderTarget3D( 256, 256, 109, { depthBuffer: false } )`.
    pub fbo_3d: RenderTarget,
    /// The `QuadMesh` that copies layer `uZCoord` of the scan.
    quad_mesh: QuadMesh,
    /// `uZCoord`.
    u_z_coord: SettableValue,
    /// `let j = 0`: the next layer `loop()` copies.
    pub j: u32,
    /// When the interval's next `loop()` is due, in the page's milliseconds.
    pub next_loop_at: f64,
}

/// `helper.material.outputNode = …`.
fn set_output_node(helper: &TextureHelper, output: NodeRef) {
    let mut object = helper.node.borrow_mut();
    let mesh = object.mesh_mut().expect("a TextureHelper is a mesh");
    mesh.material
        .as_mut()
        .expect("a TextureHelper has its material")
        .output_node = Some(output);
}

/// `{ depthBuffer: false }`.
fn colour_only() -> RenderTargetOptions {
    let mut options = RenderTargetOptions::default();
    options.depth_buffer = false;
    options
}

pub fn init() -> App {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    renderer.auto_clear = false;

    // Create views after renderer initialization; their controls with them.
    let views = vec![
        View::new(0.0, 0.0, 0.5, 0.5),
        View::new(0.5, 0.0, 0.5, 0.5),
        View::new(0.0, 0.5, 0.5, 0.5),
        View::new(0.5, 0.5, 0.5, 0.5),
    ];

    // `new THREE.FileLoader().setResponseType( 'arraybuffer' ).load( … )`: the
    // bytes whole, through the loaders' seam (so the browser shell preloads them).
    let data = three_rs::io::read(&examples_dir().join("textures/3d/head256x256x109.zip"))
        .expect("three-rs: textures/3d/head256x256x109.zip in the three.js checkout");
    let zip = unzip_sync(&data).expect("three-rs: the head volume is a zip archive");
    let array = &zip["head256x256x109"];

    // `map3D.format = RedFormat`, `LinearFilter` on both sides.
    let map_3d = Data3DTexture::new(
        array.to_vec(),
        WIDTH,
        HEIGHT,
        DEPTH,
        wgpu::TextureFormat::R8Unorm,
    );
    map_3d.set_min_filter(MinFilter::Linear);
    map_3d.set_mag_filter(TextureFilter::Linear);

    let depth = f64::from(DEPTH) / 20.0;

    // 3D
    let helper_3d = TextureHelper::new(&map_3d, 10.0, 10.0, depth);
    let r = || diffuse_color().x();
    set_output_node(
        &helper_3d,
        vec4_join(vec![
            r().mul(attribute("uvw", Type::Vec3).z().mul(r()))
                .to(Type::Vec3),
            r().mul(diffuse_color().w()),
        ]),
    );
    views[1].scene.add(&helper_3d.node);

    let fbo_3d = RenderTarget::new_3d(WIDTH, HEIGHT, DEPTH, colour_only())
        .expect("three-rs: the default type is a colour type");

    let fbo_3d_helper = TextureHelper::new(
        &fbo_3d.texture_3d().expect("a RenderTarget3D's texture"),
        10.0,
        10.0,
        depth,
    );
    set_output_node(&fbo_3d_helper, vec4_join(vec![r().to(Type::Vec3), r()]));
    views[3].scene.add(&fbo_3d_helper.node);

    // 2D Array

    let map_array = Texture::data_array_r8(WIDTH, HEIGHT, DEPTH, array);
    map_array.set_min_filter(MinFilter::Linear);
    map_array.set_mag_filter(TextureFilter::Linear);

    let helper_array = TextureHelper::new(&map_array, 10.0, 10.0, depth);
    set_output_node(
        &helper_array,
        vec4_join(vec![
            r().mul(
                attribute("uvw", Type::Vec3)
                    .z()
                    .div(float(f64::from(DEPTH)))
                    .mul(r()),
            )
            .to(Type::Vec3),
            r().mul(diffuse_color().w()),
        ]),
    );
    views[0].scene.add(&helper_array.node);

    // Setup render targets
    let mut material_quad = MeshBasicNodeMaterial::new();
    let (u_z, u_z_coord) = uniform_settable(Type::F32, vec![0.0]);
    material_quad.depth_test = false;
    material_quad.output_node = Some(vec4_join(vec![
        texture_array(&map_array, uv(), u_z).rgb(),
        float(1.0),
    ]));

    let fbo_array = RenderTarget::new_with_depth(WIDTH, HEIGHT, DEPTH, colour_only())
        .expect("three-rs: the default type is a colour type");

    let fbo_array_helper = TextureHelper::new(&fbo_array.texture(), 10.0, 10.0, depth);
    set_output_node(&fbo_array_helper, vec4_join(vec![r().to(Type::Vec3), r()]));
    views[2].scene.add(&fbo_array_helper.node);

    let quad_mesh = QuadMesh::new(material_quad);

    // In WebGPU we need to clear all the layers of the 3D render target before
    // rendering to it (WebGPU limitation?)
    let mut material_clear = MeshBasicNodeMaterial::new();
    material_clear.output_node = Some(vec4(0.0, 0.0, 0.0, 0.0));
    let clear_quad_mesh = QuadMesh::new(material_clear);
    for i in 0..DEPTH {
        renderer.set_render_target_face(Some(fbo_3d.clone()), i, 0);
        renderer.render_quad(&clear_quad_mesh);
    }

    let mut app = App {
        renderer,
        views,
        inner_width: INNER_WIDTH,
        inner_height: INNER_HEIGHT,
        fbo_array,
        fbo_3d,
        quad_mesh,
        u_z_coord,
        j: 0,
        next_loop_at: LOOP_INTERVAL,
    };

    // `const interval = setInterval( loop, 50 ); loop();`
    run_loop(&mut app);

    app
}

/// The page's `loop()`: layer `j` of the scan copied into layer `j` of both
/// targets.
fn run_loop(app: &mut App) {
    // `if ( j === size.depth ) { clearInterval( interval ); return; }` never
    // fires: `j` wraps below.

    let renderer = &mut app.renderer;

    // Disable viewport and scissor for FBO rendering
    renderer.set_viewport(0.0, 0.0, f64::from(WIDTH), f64::from(HEIGHT));
    renderer.set_scissor(0.0, 0.0, f64::from(WIDTH), f64::from(HEIGHT));
    renderer.set_scissor_test(false);

    app.u_z_coord.set(vec![f64::from(app.j)]);

    renderer.set_render_target_face(Some(app.fbo_array.clone()), app.j, 0);
    renderer.clear(true, true);
    renderer.render_quad(&app.quad_mesh);

    renderer.set_render_target_face(Some(app.fbo_3d.clone()), app.j, 0);
    renderer.clear(true, true);
    renderer.render_quad(&app.quad_mesh);

    renderer.set_render_target(None);

    app.j = (app.j + 1) % DEPTH;
}

/// One display frame: the interval's copies due on the page's clock run, then
/// every view's `controls.update()` and render into its rectangle.
pub fn animate(app: &mut App) {
    let now = three_rs::utils::now_ms();
    while app.next_loop_at <= now {
        run_loop(app);
        app.next_loop_at += LOOP_INTERVAL;
    }

    let (inner_width, inner_height) = (app.inner_width, app.inner_height);
    for view in &mut app.views {
        view.controls.update(&mut view.camera, None);

        let left = (view.left * inner_width).floor();
        let bottom = ((1.0 - view.top - view.height) * inner_height).floor();
        let width = (view.width * inner_width).floor();
        let height = (view.height * inner_height).floor();

        app.renderer.set_viewport(left, bottom, width, height);
        app.renderer.set_scissor(left, bottom, width, height);
        app.renderer.set_scissor_test(true);

        app.renderer.clear(true, true);
        app.renderer.render(&view.scene, &mut view.camera);
    }
}

/// The page's `onWindowResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.inner_width = width;
    app.inner_height = height;
    app.renderer.set_size(width, height);
    for view in &mut app.views {
        view.update_size(width, height);
    }
}

/// The example's controls, for a host that has a pointer: the first view's.
pub fn controls(app: &mut App) -> Option<&mut OrbitControls> {
    Some(&mut app.views[0].controls)
}

/// The controls and the camera at once, for a host delivering pointer events:
/// the first view's.
pub fn controls_and_camera(app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    let view = &mut app.views[0];
    Some((&mut view.controls, &mut view.camera))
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
        .unwrap_or_else(|| "target/webgpu_rendertarget_2d-array_3d.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
