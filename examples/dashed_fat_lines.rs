//! A heads-up data frame drawn in dashed fat lines: a ring gauge whose dashes
//! march round it, a ring of fine ticks turning the other way, a dashed
//! wireframe icosahedron turning inside them, a marching-ants border round the
//! whole frame and a world-units scan bar sweeping up and down, over a solid
//! crosshair. It is not a port; three.js has no page for it. It is the fork's
//! scene for `Line2NodeMaterial`'s dashes (TRS64, three's `_useDash`):
//! `dashed: true` with `dashSize`, `gapSize`, `scale` and `dashOffset`, over
//! the distances `LineSegments2.computeLineDistances()` writes (cumulative
//! along a `Line2`, so a closed ring's dashes run on round it).
//!
//! The marching is `dashOffset` moving each frame: it is a uniform, read per
//! draw, so no program is rebuilt. The offsets start away from 0, since a
//! material built at `dashOffset = 0` takes three's literal `0.0` in place of
//! the uniform (`MaterialNode`), as three's page would.
//!
//! The crosshair is a plain `Line2` with `dashed: false`, so the frame shows
//! the dashed and solid programs side by side. Nothing is read from three.js's
//! assets. [`init_with`] builds the same frame with every line solid, for a
//! host that times what the dashes cost a frame.

use std::f64::consts::PI;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::lines::{
    Line2, LineGeometry, LineSegments2, LineSegmentsGeometry, Wireframe, WireframeGeometry2,
};
use three_rs::geometries::icosahedron_geometry;
use three_rs::objects::Background;
use three_rs::{
    Color, MeshBasicNodeMaterial, ObjectRef, PerspectiveCamera, Renderer, RendererParameters, Scene,
};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// The border's half extent: inside the frame at z = 0 under the camera.
const BORDER: (f64, f64) = (3.75, 2.25);

pub struct App {
    pub renderer: Renderer,
    pub camera: PerspectiveCamera,
    pub scene: Scene,
    /// The outer gauge: dashes marching round it.
    pub gauge: ObjectRef,
    /// The tick ring, turning against the gauge.
    pub ticks: ObjectRef,
    pub wireframe: ObjectRef,
    pub border: ObjectRef,
    /// The world-units scan bar.
    pub scan: ObjectRef,
}

/// A dashed fat-line material: `alphaToCoverage` off (no MSAA here), dashed.
fn dashed(color: u32, linewidth: f64, dash: f64, gap: f64, offset: f64) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::line2(Color::from_hex(color));
    material.alpha_to_coverage = false;
    material.dashed = true;
    material.linewidth = linewidth;
    material.dash_size = dash;
    material.gap_size = gap;
    material.dash_offset = offset;
    material
}

/// The points of an arc of `radius` from `start` through `sweep` radians, in
/// `segments` pieces, at z = 0.
fn arc(radius: f64, start: f64, sweep: f64, segments: usize) -> Vec<f32> {
    (0..=segments)
        .flat_map(|i| {
            let a = start + sweep * i as f64 / segments as f64;
            [(radius * a.cos()) as f32, (radius * a.sin()) as f32, 0.0]
        })
        .collect()
}

fn polyline(points: &[f32], material: MeshBasicNodeMaterial) -> ObjectRef {
    let mut geometry = LineGeometry::new();
    geometry.set_positions(points);
    let line = Line2::new(&geometry, material);
    Line2::compute_line_distances(&line);
    line
}

fn segments(points: Vec<f32>, material: MeshBasicNodeMaterial) -> ObjectRef {
    let mut geometry = LineSegmentsGeometry::new();
    geometry.set_positions(points);
    let line = LineSegments2::new(&geometry, material);
    LineSegments2::compute_line_distances(&line);
    line
}

pub fn init() -> App {
    init_with(true)
}

/// The frame with its dashed lines dashed (`dashed`, the page's), or every
/// line solid: the same geometry, distances and offsets, only `dashed` off.
pub fn init_with(dashed_lines: bool) -> App {
    let mut camera = PerspectiveCamera::new(35.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 50.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 8.0);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(0x05080d)));

    // The gauge: a closed ring, its distances running on round it.
    let gauge = polyline(
        &arc(1.85, 0.0, 2.0 * PI, 160),
        dashed(0x4fd8ff, 4.0, 0.22, 0.12, 0.05),
    );
    scene.add(&gauge);

    // The ticks: three quarters of a ring, short dashes far apart, thick.
    let ticks = polyline(
        &arc(1.5, 0.0, 1.5 * PI, 120),
        dashed(0xff7a1a, 9.0, 0.025, 0.09, 0.01),
    );
    scene.add(&ticks);

    let wireframe = Wireframe::new(
        WireframeGeometry2::new(&icosahedron_geometry(0.95, 1)).as_segments(),
        dashed(0xbfefff, 1.6, 0.08, 0.05, 0.02),
    );
    Wireframe::compute_line_distances(&wireframe);
    scene.add(&wireframe);

    // The border: four sides as one LineSegments2, whose distances run on
    // from each segment's end to the next one's start, so the ants march on
    // round the corners.
    let (w, h) = BORDER;
    let corners = [(-w, -h), (w, -h), (w, h), (-w, h)];
    let border_points: Vec<f32> = (0..4)
        .flat_map(|i| {
            let (x0, y0) = corners[i];
            let (x1, y1) = corners[(i + 1) % 4];
            [x0 as f32, y0 as f32, 0.0, x1 as f32, y1 as f32, 0.0]
        })
        .collect();
    let border = segments(border_points, dashed(0xe8e4dc, 2.0, 0.2, 0.14, 0.03));
    scene.add(&border);

    // The scan bar: world units, 0.05 wide, across the gauge.
    let mut scan_material = dashed(0x7dffb0, 0.05, 0.12, 0.06, 0.04);
    scan_material.world_units = true;
    let scan = segments(vec![-2.6, 0.0, 0.0, 2.6, 0.0, 0.0], scan_material);
    scene.add(&scan);

    // The crosshair: solid, the other program.
    let mut solid = MeshBasicNodeMaterial::line2(Color::from_hex(0x2f5d73));
    solid.alpha_to_coverage = false;
    solid.linewidth = 1.0;
    let crosshair = segments(
        vec![
            -2.3, 0.0, -0.01, 2.3, 0.0, -0.01, 0.0, -2.3, -0.01, 0.0, 2.3, -0.01,
        ],
        solid,
    );
    scene.add(&crosshair);

    for line in [&gauge, &ticks, &wireframe, &border, &scan] {
        if let Some(material) = line.borrow_mut().payload.material_mut() {
            material.dashed = dashed_lines;
        }
    }

    let mut app = App {
        renderer,
        camera,
        scene,
        gauge,
        ticks,
        wireframe,
        border,
        scan,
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

/// Everything at `t` seconds: the gauge's dashes march round in 6 s a lap of
/// their period, the ticks turn backwards once in 24 s, the icosahedron turns
/// in 14 s about y and rocks about x, the border's ants march, and the scan
/// bar sweeps up and down in 5 s.
fn pose(app: &mut App, t: f64) {
    march(&app.gauge, 0.05 + 0.34 * t / 1.5);
    app.ticks
        .borrow_mut()
        .set_rotation(0.0, 0.0, -2.0 * PI * t / 24.0);
    app.wireframe.borrow_mut().set_rotation(
        0.35 * (2.0 * PI * t / 9.0).sin(),
        2.0 * PI * t / 14.0,
        0.0,
    );
    march(&app.border, 0.03 + 0.5 * t);
    march(&app.wireframe, 0.02 + 0.1 * t);
    app.scan.borrow_mut().position.y = 1.7 * (2.0 * PI * t / 5.0).sin();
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
        .unwrap_or_else(|| "target/dashed_fat_lines.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
