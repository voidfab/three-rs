//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/webgpu_hdr.html`, calling the three-rs API in
//! the same order the page's script does: an additive brush, drawn with a TSL
//! radial falloff into a white `HalfFloatType` pass, kept by `afterImage()`
//! and output through `outputType: HalfFloatType` into a half-float canvas in
//! extended sRGB.
//!
//! **What the canvas holds.** White is 1. The brush's `colorNode` is a float,
//! and three's `vec4( colorNode )` splats it over all four channels, so its
//! alpha is `intensity * a` before `opacityNode` multiplies it by `a` (three's
//! own WGSL: `DiffuseColor = vec4<f32>( object.intensity * nodeConst0 );
//! DiffuseColor.w = DiffuseColor.w * nodeConst0`). `AdditiveBlending`
//! (`SrcAlpha, One`) then adds `intensity² a³` over white: about 16.1 at the
//! centre, linear, which the output transform's sRGB curve (it runs past 1)
//! makes 3.30 in the canvas.
//! On an HDR display those values are brighter than white (three's
//! `toneMapping: { mode: 'extended' }`; [`Renderer::surface_color_space`] here,
//! an `RGBA16Float` `CAMetalLayer` in extended sRGB that wants EDR content).
//! An 8-bit capture clips every one of them to white, so the graded frame is
//! white from edge to edge: [`Renderer::read_canvas_pixels`] gives that
//! frame, and [`Renderer::read_canvas_pixels_rgba16f`] the half floats.
//!
//! **The DOM.** The page shows a black `#no-hdr` box with a warning when
//! `matchMedia( '(dynamic-range: high)' )` does not match, which in a headless
//! browser it never does, so three's reference screenshot holds that box over
//! the white canvas. It is HTML, not a renderer frame; the port is the page on
//! an HDR display, the branch that hides it. Three's own frame on the M2 Max
//! misses its reference by 1089 of 100000 pixels, all in the box's text, so
//! the page is graded locally (`docs/grader.md`, "Locally graded on Metal"):
//! the port's frame against three's own frame from the same Mac, the page's
//! query answered as that Mac's XDR panel answers it.
//!
//! Under the e2e harness the viewport is `400 * 2` x `250 * 2` with no
//! `deviceScaleFactor`, so `window.innerWidth` / `innerHeight` /
//! `devicePixelRatio` are 800, 500 and 1. No `pointermove` arrives, so the
//! brush stays at the camera's origin, the canvas' bottom-left corner, and
//! three quarters of it fall off the canvas. The graded frame is the first,
//! so `afterImage()`'s old target is still empty and the composite is the
//! brush pass itself. `new Inspector()` draws no random numbers here.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::plane_geometry;
use three_rs::materials::{Blending, MeshBasicNodeMaterial};
use three_rs::nodes::display::{after_image, AfterImageNode};
use three_rs::nodes::tsl::{float, uniform_value, uv};
use three_rs::nodes::{NodeRef, Type};
use three_rs::textures::TextureType;
use three_rs::{
    pass, Color, ColorSpace, Mesh, ObjectRef, OrthographicCamera, PassNode, PerspectiveCamera,
    RenderPipeline, Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// `params.intensity`'s value, `uniform( 4.0 )`.
pub const INTENSITY: f64 = 4.0;
/// `params.hardness`'s value, `uniform( 0.4 )`.
pub const HARDNESS: f64 = 0.4;
/// `params.radius`'s value, `uniform( 0.5 )`.
pub const RADIUS: f64 = 0.5;
/// `params.afterImageDecay`'s value, `uniform( 0.985 )`.
pub const AFTER_IMAGE_DECAY: f64 = 0.985;
/// `brushMesh.scale.set( 300, 300, 1 )`: the brush in pixels.
pub const BRUSH_SIZE: f64 = 300.0;

pub struct App {
    pub renderer: Renderer,
    /// Shared with `brush_pass`, which renders it from `updateBefore()`.
    pub brush_scene: Rc<RefCell<Scene>>,
    /// Shared with `brush_pass`.
    pub camera: Rc<RefCell<OrthographicCamera>>,
    pub brush_mesh: ObjectRef,
    pub brush_pass: PassNode,
    pub after_image_pass: AfterImageNode,
    /// `params.intensity`, `params.hardness`, `params.radius` and
    /// `params.afterImageDecay`: the page's GUI moves them.
    pub intensity: NodeRef,
    pub hardness: NodeRef,
    pub radius: NodeRef,
    pub after_image_decay: NodeRef,
    pub render_pipeline: RenderPipeline,
    /// The film's clock ([`film`]); never advanced for a graded frame.
    pub film_time: f64,
}

/// The texel the canvas holds where the brush's local coordinates are
/// `(x, y)` pixels from its centre, by the page's own TSL in `f64`: the
/// falloff `a = ( 1 - clamp( length( uv - 0.5 ) / radius ) ) ^ ( hardness * 8
/// + 1 )`, the colour `intensity * a` at alpha `intensity * a * a` (the
/// splat, then `opacityNode`) blended `SrcAlpha, One` over white, then the
/// output transform's sRGB curve (`sRGBTransferOETF`, which runs past 1).
/// `afterImage()`'s first frame passes the brush pass through.
pub fn brush_texel(x: f64, y: f64) -> f64 {
    let (u, v) = (x / BRUSH_SIZE + 0.5, y / BRUSH_SIZE + 0.5);
    let d = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt();
    let t = (d / RADIUS).clamp(0.0, 1.0);
    let a = (1.0 - t).powf(HARDNESS * 8.0 + 1.0);
    let (color, alpha) = (INTENSITY * a, INTENSITY * a * a);
    let linear = 1.0 + color * alpha;
    if linear <= 0.0031308 {
        linear * 12.92
    } else {
        1.055 * linear.powf(0.41666) - 0.055
    }
}

pub fn init() -> App {
    let intensity = uniform_value(Type::F32, vec![INTENSITY]);
    let hardness = uniform_value(Type::F32, vec![HARDNESS]);
    let radius = uniform_value(Type::F32, vec![RADIUS]);
    let after_image_decay = uniform_value(Type::F32, vec![AFTER_IMAGE_DECAY]);

    // `THREE.ColorManagement.define( { [ ExtendedSRGBColorSpace ]:
    // ExtendedSRGBColorSpaceImpl } )`: nothing to register here, see
    // `ColorSpace::EXTENDED_SRGB`.

    // `new THREE.WebGPURenderer( { antialias: true, outputType: THREE.HalfFloatType } )`.
    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    parameters.output_type = Some(TextureType::HalfFloat);
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_output_color_space(ColorSpace::EXTENDED_SRGB);
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);
    // `renderer.inspector = new Inspector()`: no random draws on this page.

    // `new THREE.OrthographicCamera( 0, window.innerWidth, window.innerHeight, 0, 1, 2 )`.
    let mut camera = OrthographicCamera::new(0.0, INNER_WIDTH, INNER_HEIGHT, 0.0, 1.0, 2.0);
    camera.object.position.z = 1.0;

    // Brush scene (rendered into the brush pass).
    let mut brush_scene = Scene::new();
    brush_scene.set_background(Color::from_hex(0xffffff));

    let mut brush_mat = MeshBasicNodeMaterial::new();
    brush_mat.transparent = true;
    brush_mat.depth_test = false;
    brush_mat.depth_write = false;
    brush_mat.blending = Blending::Additive;

    let mut render_pipeline = RenderPipeline::new();
    // `pass( brushScene, camera, { type: THREE.HalfFloatType } )`: a pass's
    // target is `HalfFloatType` already. `brushPass.renderTarget.texture
    // .colorSpace = ExtendedSRGBColorSpace` changes nothing on WebGPU: a
    // half-float texture has no sRGB format, and the WGSL builder never
    // converts a texture to the working space.
    let brush_scene = Rc::new(RefCell::new(brush_scene));
    let camera = Rc::new(RefCell::new(camera));
    let brush_pass = pass(brush_scene.clone(), camera.clone());

    // `afterImage( brushPass, params.afterImageDecay )`.
    let after_image_pass = after_image(&brush_pass.texture(), after_image_decay.clone());
    render_pipeline.output_node = Some(after_image_pass.node());

    // Radial falloff in TSL.
    let d = uv().sub(float(0.5)).length();
    let t = d.div(radius.clone());
    let a = t
        .clamp(float(0.0), float(1.0))
        .one_minus()
        .pow(hardness.mul(float(8.0)).add(float(1.0)));

    brush_mat.color_node = Some(intensity.mul(a.clone()));
    // Premultiplied style with additive blending.
    brush_mat.opacity_node = Some(a);

    let brush_mesh = Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), brush_mat);
    brush_mesh
        .borrow_mut()
        .scale
        .set(BRUSH_SIZE, BRUSH_SIZE, 1.0);
    brush_scene.borrow_mut().add(&brush_mesh);

    App {
        renderer,
        brush_scene,
        camera,
        brush_mesh,
        brush_pass,
        after_image_pass,
        intensity,
        hardness,
        radius,
        after_image_decay,
        render_pipeline,
        film_time: 0.0,
    }
}

/// The page's `setAnimationLoop` callback: `renderPipeline.render()`. The
/// brush pass is rendered from `updateBefore()` when the after-image
/// composite samples it; the composite itself is fired by hand, as in
/// `webgpu_postprocessing_afterimage`.
pub fn animate(app: &mut App) {
    app.after_image_pass.render(&mut app.renderer);
    app.render_pipeline.render(&mut app.renderer);
}

/// The page's `onPointerMove( e )`: the brush to the pointer, the camera's
/// origin at the bottom-left, so `y` flips.
pub fn pointer_move(app: &mut App, client_x: f64, client_y: f64) {
    let (_, height) = app.renderer.size();
    app.brush_mesh
        .borrow_mut()
        .position
        .set(client_x, height - client_y, 0.0);
}

/// The page's `onResize()`.
pub fn resize(app: &mut App, width: f64, height: f64) {
    app.renderer.set_size(width, height);
    let mut camera = app.camera.borrow_mut();
    camera.right = width;
    camera.top = height;
    camera.update_projection_matrix();
}

/// The film's path, never a graded frame: the page moves only under the
/// user's pointer, so the film moves the pointer as a hand would, a slow
/// figure of eight over the canvas, and the after-image trails it.
pub fn film(app: &mut App, delta: f64) -> bool {
    app.film_time += delta;
    let (width, height) = app.renderer.size();
    let t = app.film_time * std::f64::consts::TAU;
    let x = width * (0.5 + 0.36 * (t / 6.0).sin());
    let y = height * (0.5 + 0.3 * (t / 3.0).sin());
    pointer_move(app, x, y);
    true
}

/// The example's controls, for a host that has a pointer. `None` here: the
/// page creates none.
pub fn controls(_app: &mut App) -> Option<&mut OrbitControls> {
    None
}

/// The controls and the camera at once. `None` here: the page creates none.
pub fn controls_and_camera(_app: &mut App) -> Option<(&mut OrbitControls, &mut PerspectiveCamera)> {
    None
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
        .unwrap_or_else(|| "target/webgpu_hdr.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height}, the canvas as an 8-bit capture sees it)");
}
