//! Two panes of glass overlapping: an amber pane turning slowly in front of a
//! glowing orb and a striped wall, and a cyan pane nearer the camera, swaying,
//! that covers part of it. Both are transmissive, double-sided physical
//! glass. It is not a port; three.js has no page for it. It is the fork's
//! scene for `RenderList.transparentDoublePass` (TRS62, upstream
//! oneilltomhq/three-rs #329 and PR #389): every transmissive `DoubleSide`
//! back face is drawn before any front face, so while the amber pane turns
//! its back to the camera, the cyan pane's transmission copy already holds it
//! and the overlap reads cyan over amber, not cyan over the wall alone.
//!
//! The panes are clear (`roughness` 0, `thickness` 0): each pixel is the frame
//! behind it, tinted by the pane's colour. The wall, its bars and the orb are
//! ours, plain unlit colours; nothing is read from a file.
//!
//! The amber pane turns once in 12 s; the cyan one sways in 7 s; the orb bobs
//! in 5 s. Under the pinned clock ([`main`]) the amber pane has turned five
//! twelfths of the way, its back to the camera. [`init_with`] builds the same scene with
//! `force_single_pass` set on both panes, for a host's cost row.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::{plane_geometry, sphere_geometry};
use three_rs::materials::Side;
use three_rs::math::Vector3;
use three_rs::objects::Background;
use three_rs::{
    AmbientLight, Color, Mesh, MeshBasicNodeMaterial, MeshPhysicalNodeMaterial, ObjectRef,
    PerspectiveCamera, Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// The amber pane's turn and the cyan pane's sway, seconds a cycle.
const TURN: f64 = 12.0;
const SWAY: f64 = 7.0;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    /// The amber pane (far) and the cyan one (near).
    pub panes: [ObjectRef; 2],
    pub orb: ObjectRef,
}

/// A clear pane of glass tinted `color` (linear), both faces drawn, its back
/// faces in three's double pass unless `single_pass`.
fn glass(color: Color, single_pass: bool) -> MeshPhysicalNodeMaterial {
    let mut material = MeshPhysicalNodeMaterial::physical(color, 0.0, 0.0);
    material.transmission = 1.0;
    material.side = Side::Double;
    material.force_single_pass = single_pass;
    material
}

fn flat(color: u32) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(color);
    material
}

pub fn init() -> App {
    init_with(true)
}

/// The scene, with the panes' back faces in the double pass (`double_pass`,
/// as three draws them) or each pane drawn once (`force_single_pass`).
pub fn init_with(double_pass: bool) -> App {
    let camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 0.15, 3.4);

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(0x0b0e13)));
    // `setupLighting()` builds the lighting model, and with it the
    // transmission, only when the scene has a light.
    scene.add(&AmbientLight::new(Color::from_hex(0xffffff), 1.0));

    // A pale wall with dark vertical bars, so the tint and the overlap read.
    let wall = Mesh::new(Rc::new(plane_geometry(14.0, 8.0, 1, 1)), flat(0xd6dce6));
    wall.borrow_mut().position.set(0.0, 0.0, -3.0);
    scene.add(&wall);
    for i in -7..=7 {
        let bar = Mesh::new(Rc::new(plane_geometry(0.16, 8.0, 1, 1)), flat(0x1c2330));
        bar.borrow_mut()
            .position
            .set(f64::from(i) * 0.9, 0.0, -2.95);
        scene.add(&bar);
    }

    let orb = Mesh::new(Rc::new(sphere_geometry(0.5, 48, 24)), flat(0xff7a1a));
    orb.borrow_mut().position.set(0.2, 0.0, -1.9);
    scene.add(&orb);

    let single = !double_pass;
    let amber = Mesh::new(
        Rc::new(plane_geometry(2.0, 1.4, 1, 1)),
        glass(Color::new(1.0, 0.62, 0.18), single),
    );
    amber.borrow_mut().position.set(-0.5, 0.05, -0.6);
    scene.add(&amber);

    let cyan = Mesh::new(
        Rc::new(plane_geometry(1.7, 1.2, 1, 1)),
        glass(Color::new(0.25, 0.78, 1.0), single),
    );
    cyan.borrow_mut().position.set(0.55, -0.05, 0.5);
    scene.add(&cyan);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let mut app = App {
        renderer,
        scene,
        camera,
        panes: [amber, cyan],
        orb,
    };
    pose(&mut app, 0.0);
    app
}

/// The amber pane's turn, the cyan pane's sway and the orb's bob at `t`
/// seconds. At 0 s the amber pane has turned five twelfths of a turn (its
/// back to the camera); a turn takes [`TURN`] s.
fn pose(app: &mut App, t: f64) {
    let turn = 2.0 * PI * (t / TURN + 5.0 / 12.0);
    app.panes[0].borrow_mut().set_rotation(0.0, turn, 0.0);
    app.panes[1]
        .borrow_mut()
        .set_rotation(0.0, -0.25 + 0.3 * (t * 2.0 * PI / SWAY).sin(), 0.0);
    app.orb.borrow_mut().position.y = 0.08 * (t * 2.0 * PI / 5.0).sin();
}

/// One frame: the turn, the sway, the bob.
pub fn animate(app: &mut App) {
    let t = three_rs::utils::now_ms() / 1000.0;
    pose(app, t);
    app.camera.look_at(&Vector3::new(0.0, 0.0, -0.6));
    app.renderer.render(&app.scene, &mut app.camera);
}

pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();

    app.renderer.set_size(width, height);
}

/// No controls: the panes move by themselves.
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
        .unwrap_or_else(|| "target/glass_panes_overlap.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
