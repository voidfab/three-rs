//! A heads-up targeting frame drawn in one-pixel dashes: two rings whose
//! dashes march round them in opposite directions, four bracket arcs, a dashed
//! wireframe icosahedron turning inside them and a dashed grid floor whose
//! dashes run toward the viewer, over a solid crosshair. It is not a port;
//! three.js has no page for it. It is the fork's scene for
//! `LineDashedNodeMaterial` (TRS65): `dashSize`, `gapSize`, `scale` and
//! `dashOffset` over the `lineDistance` attribute that
//! `Line.computeLineDistances()` writes (cumulative along a `Line`, so a
//! closed ring's dashes run on round it) and `LineSegments`' (each segment
//! starting where the last ended, so the brackets, the wireframe's edges and
//! the grid's lines carry one dash pattern on from piece to piece).
//!
//! The marching is `dashOffset` moving each frame: it is a uniform, read per
//! draw, so no program is rebuilt. The offsets start away from 0, since a
//! material built at `dashOffset = 0` takes three's literal `0.0` in place of
//! the uniform (`MaterialNode`), as three's page would.
//!
//! The crosshair is a plain `LineBasicNodeMaterial`, so the frame shows the
//! dashed and solid programs side by side. Nothing is read from three.js's
//! assets. [`init_with`] builds the same frame with every line solid, for a
//! host that times what the dashes cost a frame.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::controls::OrbitControls;
use three_rs::core::{BufferAttribute, BufferGeometry};
use three_rs::geometries::{icosahedron_geometry, wireframe_geometry};
use three_rs::objects::{Background, Line, LineSegments};
use three_rs::{
    Color, MeshBasicNodeMaterial, ObjectRef, PerspectiveCamera, Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

pub struct App {
    pub renderer: Renderer,
    pub camera: PerspectiveCamera,
    pub scene: Scene,
    /// The outer ring: dashes marching round it clockwise.
    pub ring: ObjectRef,
    /// The fine inner ring, marching the other way.
    pub fine: ObjectRef,
    /// The four bracket arcs, turning slowly.
    pub brackets: ObjectRef,
    pub wireframe: ObjectRef,
    /// The grid floor, its dashes running toward the viewer.
    pub grid: ObjectRef,
}

/// A dashed one-pixel line material.
fn dashed(color: u32, dash: f64, gap: f64, offset: f64) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::line_dashed(Color::from_hex(color));
    material.dash_size = dash;
    material.gap_size = gap;
    material.dash_offset = offset;
    material
}

fn geometry(points: Vec<f32>) -> Rc<BufferGeometry> {
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(points, 3));
    Rc::new(geometry)
}

/// The points of an arc of `radius` from `start` through `sweep` radians, in
/// `segments` pieces, at z = 0.
fn arc(radius: f64, start: f64, sweep: f64, segments: usize) -> Vec<[f32; 3]> {
    (0..=segments)
        .map(|i| {
            let a = start + sweep * i as f64 / segments as f64;
            [(radius * a.cos()) as f32, (radius * a.sin()) as f32, 0.0]
        })
        .collect()
}

fn strip(points: &[[f32; 3]], material: MeshBasicNodeMaterial) -> ObjectRef {
    let line = Line::new(geometry(points.concat()), material);
    Line::compute_line_distances(&line);
    line
}

fn pairs(points: Vec<f32>, material: MeshBasicNodeMaterial) -> ObjectRef {
    let line = LineSegments::new(geometry(points), material);
    LineSegments::compute_line_distances(&line);
    line
}

pub fn init() -> App {
    init_with(true)
}

/// The frame with its dashed lines dashed (the page's), or every line solid:
/// the same geometry, distances and colours, each dashed material a
/// `LineBasicNodeMaterial` in its place.
pub fn init_with(dashed_lines: bool) -> App {
    let camera = PerspectiveCamera::new(35.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 50.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 8.0);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(0x05080d)));

    // The rings: closed strips, their distances running on round them.
    let ring = strip(
        &arc(1.9, 0.0, 2.0 * PI, 192),
        dashed(0x4fd8ff, 0.16, 0.1, 0.05),
    );
    scene.add(&ring);
    let fine = strip(
        &arc(1.62, 0.0, 2.0 * PI, 192),
        dashed(0xff7a1a, 0.035, 0.06, 4.0),
    );
    scene.add(&fine);

    // The brackets: four 50 degree arcs as one LineSegments, the dashes
    // carrying on from one arc to the next.
    let bracket_points: Vec<f32> = (0..4)
        .flat_map(|q| {
            let start = PI / 4.0 + q as f64 * PI / 2.0 - 25f64.to_radians();
            let points = arc(1.25, start, 50f64.to_radians(), 24);
            points
                .windows(2)
                .flat_map(|w| w.concat())
                .collect::<Vec<f32>>()
        })
        .collect();
    let brackets = pairs(bracket_points, dashed(0xe8e4dc, 0.09, 0.05, 0.02));
    scene.add(&brackets);

    // The wireframe: the core WireframeGeometry, non-indexed pairs.
    let wire = wireframe_geometry(&icosahedron_geometry(0.85, 1));
    let wireframe = LineSegments::new(Rc::new(wire), dashed(0xbfefff, 0.06, 0.04, 0.01));
    LineSegments::compute_line_distances(&wireframe);
    scene.add(&wireframe);

    // The grid floor: lines across and lines running away, below the frame.
    let mut grid_points = Vec::new();
    for i in -6..=6 {
        let x = i as f32;
        grid_points.extend_from_slice(&[x, -2.1, 3.0, x, -2.1, -9.0]);
    }
    for k in 0..=12 {
        let z = 3.0 - k as f32;
        grid_points.extend_from_slice(&[-6.0, -2.1, z, 6.0, -2.1, z]);
    }
    let grid = pairs(grid_points, dashed(0x2f8f6f, 0.25, 0.2, 0.03));
    scene.add(&grid);

    // The crosshair: solid, the other program.
    let crosshair = pairs(
        vec![
            -2.4, 0.0, -0.01, 2.4, 0.0, -0.01, 0.0, -2.4, -0.01, 0.0, 2.4, -0.01,
        ],
        MeshBasicNodeMaterial::line(Color::from_hex(0x2f5d73)),
    );
    scene.add(&crosshair);

    if !dashed_lines {
        for line in [&ring, &fine, &brackets, &wireframe, &grid] {
            if let Some(material) = line.borrow_mut().payload.material_mut() {
                *material = MeshBasicNodeMaterial::line(material.color);
            }
        }
    }

    let mut app = App {
        renderer,
        camera,
        scene,
        ring,
        fine,
        brackets,
        wireframe,
        grid,
    };
    pose(&mut app, 0.0);
    app
}

/// Sets one object's dash offset.
fn march(object: &ObjectRef, offset: f64) {
    if let Some(material) = object.borrow_mut().payload.material_mut() {
        material.dash_offset = offset;
    }
}

/// Everything at `t` seconds: the outer ring's dashes march round once a
/// period in 1.5 s, the fine ring's the other way, the brackets turn once in
/// 20 s, the icosahedron turns in 12 s about y and rocks about x, and the
/// grid's dashes run toward the viewer.
fn pose(app: &mut App, t: f64) {
    march(&app.ring, 0.05 + 0.26 * t / 1.5);
    march(&app.fine, 4.0 - 0.095 * t);
    app.brackets
        .borrow_mut()
        .set_rotation(0.0, 0.0, 2.0 * PI * t / 20.0);
    app.wireframe.borrow_mut().set_rotation(
        0.35 * (2.0 * PI * t / 9.0).sin(),
        2.0 * PI * t / 12.0,
        0.0,
    );
    march(&app.wireframe, 0.01 + 0.08 * t);
    march(&app.grid, 0.03 + 0.6 * t);
}

/// One frame: the pose at the page clock, one render.
pub fn animate(app: &mut App) {
    let t = three_rs::utils::now_ms() / 1000.0;
    pose(app, t);
    app.camera.update_matrix_world();
    app.renderer.render(&app.scene, &mut app.camera);
}

pub fn resize(app: &mut App, width: f64, height: f64) {
    app.camera.aspect = width / height;
    app.camera.update_projection_matrix();
    app.renderer.set_size(width, height);
}

/// No controls: the frame moves by itself.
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
        .unwrap_or_else(|| "target/hairline_dashes.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
