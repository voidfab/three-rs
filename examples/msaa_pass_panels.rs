//! Panels standing in a room, drawn through a 4× MSAA scene pass: five thin
//! upright cards of different heights on a pale floor in front of a wall,
//! each turning slowly about its own upright axis, with a glowing orb among
//! them. It is not a port; three.js has no page for it. It is the fork's
//! scene for per-pass MSAA (TRS63, upstream oneilltomhq/three-rs #327 and PR
//! #390, Kay0k1, MIT): the renderer has no `antialias`, and the scene pass
//! alone is built with `PassOptions { samples: Some( 4 ) }`, three's
//! `pass( scene, camera, { samples: 4 } )`, so the cards' long edges resolve
//! smooth while the normal pre-pass, the SSAO pass and its blur stay
//! single-sampled.
//!
//! The graph is `webgpu_postprocessing_ao`'s SSAO mode: a pre-pass writing
//! packed view normals, [`ssao`] over its depth and normals at full
//! resolution with the depth-aware blur, and the result darkening the scene
//! pass's ambient light through its AO context, so each card's foot and the
//! corner where the floor meets the wall read as contact shadow. The light is
//! a `RoomEnvironment` (built in the page, no file) and one warm spot light.
//! Nothing is read from three.js's assets.
//!
//! The cards turn in 9 s to 16 s; the orb bobs in 5 s. [`init_with`] builds
//! the same graph with the scene pass at a sample count of the host's
//! choosing (0 is single-sampled), for a cost row.

use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::{box_geometry, plane_geometry, sphere_geometry};
use three_rs::nodes::display::{ssao, SampleFn, SsaoNode};
use three_rs::nodes::mrt;
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::nodes::tsl::{
    normal_view, pack_normal_to_rgb, screen_uv, texture_uv, unpack_rgb_to_normal,
};
use three_rs::renderer::PassOptions;
use three_rs::textures::TextureType;
use three_rs::{
    pass, Background, Color, Mesh, MeshBasicNodeMaterial, MeshStandardNodeMaterial, ObjectRef,
    PassNode, PerspectiveCamera, RenderPipeline, Renderer, RendererParameters, RoomEnvironment,
    Scene, SpotLight, ToneMapping, Vector3,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// The scene pass's sample count as the page draws it.
pub const SCENE_SAMPLES: u32 = 4;

/// The cards: x, z, width, height, base turn (rad), seconds a turn, colour.
const CARDS: [(f64, f64, f64, f64, f64, f64, u32); 5] = [
    (-1.55, -0.35, 0.7, 1.25, 0.5, 13.0, 0xe8e4dc),
    (-0.75, 0.25, 0.6, 0.95, -0.3, 9.0, 0x3c4656),
    (0.05, -0.55, 0.8, 1.55, 0.15, 16.0, 0xf0eadf),
    (0.85, 0.2, 0.62, 1.05, -0.6, 11.0, 0xff7a1a),
    (1.6, -0.3, 0.7, 1.35, 0.9, 14.0, 0xd8dde6),
];
/// A card's thickness: thin enough that its long edges are near-vertical
/// lines a pixel apart, which is what MSAA is for.
const CARD_DEPTH: f64 = 0.035;

pub struct App {
    pub renderer: Renderer,
    pub camera: Rc<RefCell<PerspectiveCamera>>,
    pub pre_pass: PassNode,
    pub scene_pass: PassNode,
    /// Kept alive with the app: the renderer reaches it through its texture,
    /// weakly.
    pub ao_node: SsaoNode,
    pub render_pipeline: RenderPipeline,
    pub cards: Vec<ObjectRef>,
    pub orb: ObjectRef,
}

fn standard(hex: u32, roughness: f64) -> MeshBasicNodeMaterial {
    MeshStandardNodeMaterial::standard(Color::from_hex(hex), roughness, 0.0)
}

pub fn init() -> App {
    init_with(SCENE_SAMPLES)
}

/// The page with its scene pass at `options.samples = scene_samples`
/// ([`SCENE_SAMPLES`] is the page's; 0 single-sampled).
pub fn init_with(scene_samples: u32) -> App {
    let camera = PerspectiveCamera::new(40.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 50.0);
    camera.node.borrow_mut().position.set(0.0, 1.35, 4.6);
    let camera = Rc::new(RefCell::new(camera));

    let scene = Rc::new(RefCell::new(Scene::new()));

    // No `antialias`: the renderer's own count is 0, so the scene pass's 4×
    // is its own `options.samples`, and the pre-pass (which inherits) stays
    // single-sampled.
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.tone_mapping = ToneMapping::Neutral;
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let mut room = RoomEnvironment::new();
    let environment = PmremEnvironment::from_scene(&mut renderer, &mut room, 0.04).unwrap();

    let mut cards = Vec::new();
    let orb;
    {
        let mut scene = scene.borrow_mut();
        scene.background = Some(Background::Color(Color::from_hex(0x23272e)));
        scene.environment = Some(environment.handle());

        let floor = Mesh::new(
            Rc::new(plane_geometry(12.0, 8.0, 1, 1)),
            standard(0xcfc8bf, 0.9),
        );
        floor.borrow_mut().set_rotation(-PI / 2.0, 0.0, 0.0);
        scene.add(&floor);

        let wall = Mesh::new(
            Rc::new(plane_geometry(12.0, 6.0, 1, 1)),
            standard(0xb9b4ad, 0.95),
        );
        wall.borrow_mut().position.set(0.0, 3.0, -1.4);
        scene.add(&wall);

        for &(x, z, width, height, _, _, color) in &CARDS {
            let card = Mesh::new(
                Rc::new(box_geometry(width, height, CARD_DEPTH, 1, 1, 1)),
                standard(color, 0.55),
            );
            card.borrow_mut().position.set(x, height / 2.0, z);
            scene.add(&card);
            cards.push(card);
        }

        let mut glow = MeshBasicNodeMaterial::new();
        glow.color = Color::from_hex(0xffb36b);
        orb = Mesh::new(Rc::new(sphere_geometry(0.16, 32, 16)), glow);
        orb.borrow_mut().position.set(-0.35, 0.6, 0.75);
        scene.add(&orb);

        let light = SpotLight::new(Color::from_hex(0xffe0b0), 30.0);
        let target = {
            let mut object = light.borrow_mut();
            object.position = Vector3::new(1.5, 4.5, 2.5);
            let light = object.light_mut().unwrap();
            light.angle = 0.7;
            light.penumbra = 1.0;
            light.distance = 9.0;
            light.decay = 2.0;
            let target = light.target.clone().expect("a SpotLight has a target");
            target.borrow_mut().position = Vector3::new(0.0, 0.4, -0.3);
            target
        };
        scene.add(&light);
        scene.add(&target);
    }

    let mut render_pipeline = RenderPipeline::new();

    // The pre-pass: packed view normals and depth, single-sampled (it
    // inherits the renderer's 0).
    let mut pre_pass = pass(scene.clone(), camera.clone());
    pre_pass.set_transparent(false);
    pre_pass.set_mrt(mrt(vec![("output", pack_normal_to_rgb(normal_view()))]));
    let _ = pre_pass.texture_node("output");
    let _ = pre_pass.texture_node("depth");
    pre_pass
        .texture()
        .set_texture_type(TextureType::UnsignedByte);

    // The scene pass, at its own sample count.
    let mut options = PassOptions::default();
    options.samples = Some(scene_samples);
    let scene_pass = PassNode::new_with_options(options);
    scene_pass.set_scene(scene.clone(), camera.clone());

    // SSAO at full resolution over the pre-pass, as the AO page's SSAO mode.
    let packed = pre_pass.texture();
    let normal: SampleFn = Rc::new(move |uv| unpack_rgb_to_normal(texture_uv(&packed, uv)));
    let ao_node = ssao(&pre_pass.depth_texture(), normal, &camera);
    ao_node.samples.set(vec![16.0]);
    ao_node.radius.set(vec![0.35]);
    ao_node.set_resolution_scale(1.0);
    ao_node.intensity.set(vec![2.0]);
    ao_node.bias.set(vec![0.025]);
    ao_node.set_blur_enabled(true);
    ao_node.blur_sharpness.set(vec![2.0]);

    // `scenePass.contextNode = builtinAOContext( aoPass.getTextureNode()
    // .sample( screenUV ).r )`.
    scene_pass.set_context_ao(ao_node.sample(screen_uv()).x());
    render_pipeline.output_node = Some(scene_pass.node());

    let mut app = App {
        renderer,
        camera,
        pre_pass,
        scene_pass,
        ao_node,
        render_pipeline,
        cards,
        orb,
    };
    pose(&mut app, 0.0);
    app
}

/// Each card's turn and the orb's bob at `t` seconds.
fn pose(app: &mut App, t: f64) {
    for (card, &(_, _, _, _, base, period, _)) in app.cards.iter().zip(CARDS.iter()) {
        card.borrow_mut()
            .set_rotation(0.0, base + 2.0 * PI * t / period, 0.0);
    }
    app.orb.borrow_mut().position.y = 0.6 + 0.12 * (t * 2.0 * PI / 5.0).sin();
}

/// One frame: the turns, the bob, one pipeline render.
pub fn animate(app: &mut App) {
    let t = three_rs::utils::now_ms() / 1000.0;
    pose(app, t);
    app.camera
        .borrow_mut()
        .look_at(&Vector3::new(0.0, 0.55, -0.2));
    app.render_pipeline.render(&mut app.renderer);
}

pub fn resize(app: &mut App, width: f64, height: f64) {
    let mut camera = app.camera.borrow_mut();
    camera.aspect = width / height;
    camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// No controls: the cards move by themselves.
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
        .unwrap_or_else(|| "target/msaa_pass_panels.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
