//! Glass reflecting a room: two panes of glass, one flat and one curved like
//! a control screen, swaying in front of a glowing orb, each a Basic material
//! that reflects the room around it through an environment map. It is not a
//! port; three.js has no page for it. It is the fork's scene for Basic's
//! env-map reflection about the geometry normal (TRS61, upstream
//! oneilltomhq/three-rs #328 and PR #388): `MeshBasicNodeMaterial`'s
//! `BasicEnvironmentNode` samples the cube along the view reflected about the
//! side-adjusted geometry normal, so the flat pane mirrors the room as one
//! plane and the curved one bends it across its arc.
//!
//! The room is ours, drawn here texel by texel (no third-party image): a
//! studio with a window of six lights behind the camera, a cool light strip on
//! each side wall, a lit ceiling strip and a gridded floor. The panes are
//! transparent, so the orb shows through them under the reflection.
//!
//! The panes sway by the page clock, a full swing in 8 s; the orb bobs in 5 s.
//! Under the pinned clock ([`main`]) the frame is the swing's centre.
//! [`init_with`] builds the same scene without the environment map, for a
//! host's cost row.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::geometries::{cylinder_geometry_full, plane_geometry, sphere_geometry};
use three_rs::materials::Side;
use three_rs::math::Vector3;
use three_rs::objects::Background;
use three_rs::textures::Image;
use three_rs::{
    Color, ColorSpace, CubeTexture, Mesh, MeshBasicNodeMaterial, ObjectRef, PerspectiveCamera,
    Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// The room's cube, texels a face.
const FACE: u32 = 128;
/// The curved pane: an arc of a cylinder this wide, this far round its axis.
const ARC: f64 = 1.0;
const ARC_RADIUS: f64 = 1.5;

pub struct App {
    pub renderer: Renderer,
    pub scene: Scene,
    pub camera: PerspectiveCamera,
    /// The flat pane and the curved one.
    pub panes: [ObjectRef; 2],
    pub orb: ObjectRef,
}

/// The room's colour, sRGB 0..1, in direction `d` (unit length).
fn room(d: [f64; 3]) -> [f64; 3] {
    let [x, y, z] = d;
    let mix = |a: [f64; 3], b: [f64; 3], t: f64| -> [f64; 3] {
        let t = t.clamp(0.0, 1.0);
        [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
        ]
    };
    // The window behind the camera (+z): three by two lights between mullions.
    if z > 0.55 {
        let (u, v) = (x / z, y / z);
        if u.abs() < 0.62 && v > -0.18 && v < 0.5 {
            let cell_u = ((u + 0.62) / (1.24 / 3.0)).fract();
            let cell_v = ((v + 0.18) / (0.68 / 2.0)).fract();
            let mullion = !(0.07..=0.93).contains(&cell_u) || !(0.08..=0.92).contains(&cell_v);
            return if mullion {
                [0.10, 0.09, 0.09]
            } else {
                mix([1.0, 0.97, 0.90], [0.95, 0.86, 0.72], (0.5 - v) / 0.68)
            };
        }
    }
    // A cool strip of light down each side wall.
    if x.abs() > 0.7 && (z / x).abs() < 0.09 && (y / x).abs() < 0.55 {
        return [0.78, 0.88, 1.0];
    }
    // A long strip across the ceiling.
    if y > 0.72 && (z / y).abs() < 0.12 && (x / y).abs() < 1.1 {
        return [0.96, 0.96, 0.93];
    }
    if y < -0.08 {
        // The floor, gridded, darker toward the horizon's haze.
        let (fx, fz) = (x / -y, z / -y);
        let line = (fx * 1.5).rem_euclid(1.0) < 0.05 || (fz * 1.5).rem_euclid(1.0) < 0.05;
        let base = if line {
            [0.20, 0.21, 0.24]
        } else {
            [0.06, 0.065, 0.075]
        };
        return mix([0.16, 0.17, 0.20], base, (-y - 0.08) * 4.0);
    }
    // Walls and ceiling: a dusk blue rising to a lighter ceiling.
    mix([0.16, 0.17, 0.20], [0.30, 0.34, 0.42], y.max(0.0).powf(0.7))
}

/// One face of the room. Faces are px, nx, py, ny, pz, nz, each texel at the
/// direction the cube convention gives it (rows top to bottom).
fn face(index: usize) -> Image {
    let mut data = Vec::with_capacity((FACE * FACE * 4) as usize);
    for row in 0..FACE {
        for col in 0..FACE {
            let u = 2.0 * (f64::from(col) + 0.5) / f64::from(FACE) - 1.0;
            let v = 2.0 * (f64::from(row) + 0.5) / f64::from(FACE) - 1.0;
            let d = match index {
                0 => [1.0, -v, -u],
                1 => [-1.0, -v, u],
                2 => [u, 1.0, v],
                3 => [u, -1.0, -v],
                4 => [u, -v, 1.0],
                _ => [-u, -v, -1.0],
            };
            let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let rgb = room([d[0] / len, d[1] / len, d[2] / len]);
            data.extend(
                rgb.iter()
                    .map(|c| (c * 255.0).round().clamp(0.0, 255.0) as u8),
            );
            data.push(255);
        }
    }
    Image::rgba8(FACE, FACE, data)
}

/// The room as a cube texture, sRGB.
pub fn room_cube() -> CubeTexture {
    let cube = CubeTexture::new((0..6).map(face).collect());
    cube.set_color_space(ColorSpace::Srgb);
    cube
}

/// A pane of glass: a pale Basic material, double-sided and see-through,
/// reflecting `env` when it is given.
fn glass(env: Option<&CubeTexture>) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::from_hex(0xe4f0ff);
    material.env_map = env.cloned();
    material.reflectivity = 0.9;
    material.side = Side::Double;
    material.transparent = true;
    material.opacity = 0.5;
    material.depth_write = false;
    material
}

pub fn init() -> App {
    init_with(true)
}

/// The scene, with the panes reflecting the room (`env_map`) or plain.
pub fn init_with(env_map: bool) -> App {
    let camera = PerspectiveCamera::new(45.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 0.2, 3.4);

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(0x07090c)));
    let env = env_map.then(room_cube);

    let mut orb_material = MeshBasicNodeMaterial::new();
    orb_material.color = Color::from_hex(0xff7a1a);
    let orb = Mesh::new(Rc::new(sphere_geometry(0.55, 48, 24)), orb_material);
    orb.borrow_mut().position.set(0.0, 0.0, -1.6);
    scene.add(&orb);

    let flat = Mesh::new(Rc::new(plane_geometry(1.5, 1.1, 1, 1)), glass(env.as_ref()));
    flat.borrow_mut().position.set(-0.95, 0.0, 0.0);
    scene.add(&flat);

    // The arc's middle faces the camera (+z), so the camera sees its convex
    // side; it stands on an axis behind it, its front at z = 0.
    let arc = cylinder_geometry_full(ARC_RADIUS, ARC_RADIUS, 1.1, 48, 1, true, -ARC / 2.0, ARC);
    let curved = Mesh::new(Rc::new(arc), glass(env.as_ref()));
    curved.borrow_mut().position.set(0.95, 0.0, -ARC_RADIUS);
    scene.add(&curved);

    let mut parameters = RendererParameters::default();
    parameters.antialias = true;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let mut app = App {
        renderer,
        scene,
        camera,
        panes: [flat, curved],
        orb,
    };
    pose(&mut app, 0.0);
    app
}

/// The panes' swing and the orb's bob at `t` seconds.
fn pose(app: &mut App, t: f64) {
    let swing = (t * 2.0 * PI / 8.0).sin();
    app.panes[0]
        .borrow_mut()
        .set_rotation(0.0, 0.2 + 0.4 * swing, 0.0);
    app.panes[1].borrow_mut().set_rotation(
        0.0,
        -0.35 + 0.3 * (t * 2.0 * PI / 8.0 + 1.3).sin(),
        0.0,
    );
    app.orb.borrow_mut().position.y = 0.08 * (t * 2.0 * PI / 5.0).sin();
}

/// One frame: the panes' swing, the orb's bob.
pub fn animate(app: &mut App) {
    let t = three_rs::utils::now_ms() / 1000.0;
    pose(app, t);
    app.camera.look_at(&Vector3::new(0.0, 0.0, -0.4));
    app.renderer.render(&app.scene, &mut app.camera);
}

pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();

    app.renderer.set_size(width, height);
}

/// No controls: the panes sway by themselves.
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
        .unwrap_or_else(|| "target/basic_env_glass.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
