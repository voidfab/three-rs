//! `LineDashedNodeMaterial` (one-pixel lines cut into dashes by its
//! `setupVariants()`) over one frame of the scene in
//! `tools/dump-pages/line_dashed.html`: a dashed `Line` strip, a dashed
//! `LineSegments` and a dashed ring across an 800×500 black canvas.
//!
//! Rows A and B run along x at z = 0, so a pixel's distance along its line is
//! known from its x, and the frame can be checked pixel by pixel against
//! three's rule: lit where
//! `( scale · d + dashOffset ) mod ( dashSize + gapSize ) <= dashSize`, black
//! elsewhere and black off the line. A one-pixel line falls in one pixel row
//! or its neighbour, so a column counts as lit when any of the three rows
//! round the line's height is lit. Pixels within 1.5 of a dash edge or a
//! segment's end are not judged. The rows:
//!
//! - A: a `Line` (a strip) of three collinear segments joined at x = -1.1 and
//!   1.3, dash 0.5, gap 0.25, scale 1, offset 0: `Line.computeLineDistances()`
//!   runs on across the joins (2.4 and 4.8 are mid-period, so a restart at a
//!   join would show);
//! - B: a `LineSegments` of three segments with space between them (x -3.5 ..
//!   -1.5, -1 .. 1, 1.5 .. 3.5), dash 0.3, gap 0.2, scale 2, offset 0.15:
//!   `LineSegments.computeLineDistances()` starts each segment where the last
//!   one ended (2 and 4), the space between them not counted.
//!
//! three's own frame of the page (`node tools/dump-webgpu.mjs line_dashed
//! --html tools/dump-pages/line_dashed.html`, `actual_full.png`) passes the
//! same check: point `LINE_DASHED_THREE_FRAME` at it and the test judges it
//! too.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use std::rc::Rc;

use three_rs::core::{BufferAttribute, BufferGeometry};
use three_rs::objects::{Background, Line, LineSegments};
use three_rs::{
    Color, MeshBasicNodeMaterial, PerspectiveCamera, Renderer, RendererParameters, Scene,
};

const WIDTH: u32 = 800;
const HEIGHT: u32 = 500;

/// One dashed row of the page: its height, its spans along x (each with the
/// line distance at its start), and the dash rule along it.
struct Row {
    name: &'static str,
    y: f64,
    /// `(x0, x1, d0)`: a piece of the line from x0 to x1 whose distance at x0
    /// is d0.
    spans: &'static [(f64, f64, f64)],
    dash: f64,
    gap: f64,
    scale: f64,
    offset: f64,
}

const ROWS: [Row; 2] = [
    Row {
        name: "A: Line strip across two joins, offset 0",
        y: 1.6,
        spans: &[(-3.5, 3.5, 0.0)],
        dash: 0.5,
        gap: 0.25,
        scale: 1.0,
        offset: 0.0,
    },
    Row {
        name: "B: LineSegments, three apart, scale 2, offset 0.15",
        y: 0.8,
        spans: &[(-3.5, -1.5, 0.0), (-1.0, 1.0, 2.0), (1.5, 3.5, 4.0)],
        dash: 0.3,
        gap: 0.2,
        scale: 2.0,
        offset: 0.15,
    },
];

fn geometry(points: Vec<f32>) -> Rc<BufferGeometry> {
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(points, 3));
    Rc::new(geometry)
}

/// The page's `new LineDashedNodeMaterial( { color, dashSize, gapSize,
/// scale, dashOffset } )`.
fn dashed(color: u32, row: &Row) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::line_dashed(Color::from_hex(color));
    material.dash_size = row.dash;
    material.gap_size = row.gap;
    material.dash_scale = row.scale;
    material.dash_offset = row.offset;
    material
}

fn render() -> Vec<u8> {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(WIDTH as f64, HEIGHT as f64);

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(0x000000)));

    let y = ROWS[0].y as f32;
    let strip = Line::new(
        geometry(vec![
            -3.5, y, 0.0, -1.1, y, 0.0, 1.3, y, 0.0, 3.5, y, 0.0,
        ]),
        dashed(0xff8040, &ROWS[0]),
    );
    Line::compute_line_distances(&strip);
    scene.add(&strip);

    let y = ROWS[1].y as f32;
    let pairs = LineSegments::new(
        geometry(vec![
            -3.5, y, 0.0, -1.5, y, 0.0, -1.0, y, 0.0, 1.0, y, 0.0, 1.5, y, 0.0, 3.5, y, 0.0,
        ]),
        dashed(0x40c0ff, &ROWS[1]),
    );
    LineSegments::compute_line_distances(&pairs);
    scene.add(&pairs);

    let ring: Vec<f32> = (0..=96)
        .flat_map(|i| {
            let a = i as f64 / 96.0 * std::f64::consts::PI * 2.0;
            [(0.9 * a.cos()) as f32, (-1.2 + 0.9 * a.sin()) as f32, 0.0]
        })
        .collect();
    let ring_row = Row {
        name: "C",
        y: -1.2,
        spans: &[],
        dash: 0.12,
        gap: 0.08,
        scale: 1.0,
        offset: 0.0,
    };
    let circle = Line::new(geometry(ring), dashed(0x80ff60, &ring_row));
    Line::compute_line_distances(&circle);
    scene.add(&circle);

    let mut camera = PerspectiveCamera::new(30.0, WIDTH as f64 / HEIGHT as f64, 1.0, 30.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 10.0);
    camera.update_matrix_world();

    renderer.render(&scene, &mut camera);
    let (width, height, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (WIDTH, HEIGHT));
    pixels
}

/// Half the visible width and height at z = 0 under the page's camera.
fn half_extent() -> (f64, f64) {
    let half_h = 10.0 * (15.0f64).to_radians().tan();
    (half_h * WIDTH as f64 / HEIGHT as f64, half_h)
}

/// The misjudged pixels of every row, as lines of a report.
fn judge(pixels: &[u8]) -> Vec<String> {
    let (half_w, half_h) = half_extent();
    let px_per_unit = WIDTH as f64 / (2.0 * half_w);
    let lit_at = |px: usize, py: usize| {
        let i = 4 * (py * WIDTH as usize + px);
        pixels[i..i + 3].iter().any(|&c| c > 60)
    };
    let mut misjudged = Vec::new();
    for row in &ROWS {
        let py = ((1.0 - row.y / half_h) / 2.0 * HEIGHT as f64).floor() as usize;
        let period = row.dash + row.gap;
        let mut judged = 0;
        let mut lit_count = 0;
        for px in 0..WIDTH as usize {
            let x = ((px as f64 + 0.5) / WIDTH as f64 * 2.0 - 1.0) * half_w;
            let to_end = row
                .spans
                .iter()
                .flat_map(|&(x0, x1, _)| [(x - x0).abs(), (x - x1).abs()])
                .fold(f64::INFINITY, f64::min)
                * px_per_unit;
            if to_end < 1.5 {
                continue;
            }
            let span = row.spans.iter().find(|&&(x0, x1, _)| x0 <= x && x <= x1);
            let want = match span {
                None => false,
                Some(&(x0, _, d0)) => {
                    let d = d0 + (x - x0);
                    let ld = row.scale * d + row.offset;
                    let phase = ld.rem_euclid(period);
                    let to_edge = [phase, (phase - row.dash).abs(), period - phase]
                        .into_iter()
                        .fold(f64::INFINITY, f64::min)
                        / row.scale
                        * px_per_unit;
                    if to_edge < 1.5 {
                        continue;
                    }
                    phase <= row.dash
                }
            };
            let got = (py.saturating_sub(1)..=py + 1).any(|y| lit_at(px, y));
            judged += 1;
            lit_count += usize::from(got);
            if want != got {
                misjudged.push(format!(
                    "{}: column {px} (row {py}), x {x:.3}: want {}, got {}",
                    row.name,
                    if want { "lit" } else { "black" },
                    if got { "lit" } else { "black" },
                ));
            }
        }
        println!(
            "{}: row {py}, {judged} columns judged, {lit_count} lit",
            row.name
        );
    }
    misjudged
}

/// `LINE_DASHED_THREE_FRAME`: three's own frame of the page, judged by the
/// same rule.
fn three_frame() -> Option<Vec<u8>> {
    let path = std::env::var_os("LINE_DASHED_THREE_FRAME")?;
    let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap()));
    let mut reader = decoder.read_info().unwrap();
    let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buffer).unwrap();
    buffer.truncate(info.buffer_size());
    assert_eq!((info.width, info.height), (WIDTH, HEIGHT));
    let channels = info.color_type.samples();
    Some(
        buffer
            .chunks(channels)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
    )
}

#[test]
fn dashed_hairlines_cut_where_three_cuts_them() {
    if let Some(three) = three_frame() {
        let misjudged = judge(&three);
        assert!(
            misjudged.is_empty(),
            "three's own frame:\n{}",
            misjudged.join("\n")
        );
        println!("three's own frame: 0 misjudged");
    }
    let pixels = render();
    let misjudged = judge(&pixels);
    assert!(misjudged.is_empty(), "\n{}", misjudged.join("\n"));
}
