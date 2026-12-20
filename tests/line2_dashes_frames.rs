//! `Line2NodeMaterial`'s dashes (`dashed: true`, upstream three's
//! `_useDash`) over one frame of the scene in
//! `tools/dump-pages/line2_dashes.html`: four dashed fat lines across an
//! 800×500 black canvas and a dashed wireframe icosahedron under them.
//!
//! Each line runs along x from -3.5 to 3.5 at z = 0, so a pixel's distance
//! along it is its x plus 3.5, and the frame can be checked pixel by pixel
//! against three's rule: lit where
//! `( scale · d + dashOffset ) mod ( dashSize + gapSize ) <= dashSize`, black
//! elsewhere, and black past both ends (the round caps are discarded under
//! dashes). Pixels within 1.5 of a dash edge or an end are not judged. The
//! rows:
//!
//! - A: one segment, 8 px, dash 0.5, gap 0.5, scale 1, offset 0;
//! - B: the same with dashOffset 0.25 (a short dash at each end);
//! - C: a `Line2` of three collinear segments joined at x = -1.1 and 1.3,
//!   6 px, dash 0.3, gap 0.2, scale 2: the distances run on across the joins
//!   (2.4 and 4.8 are mid-period, so a restart at a join would show);
//! - D: world units, 0.1 wide, dash 0.4, gap 0.4.
//!
//! three's own frame of the page (`node tools/dump-webgpu.mjs line2_dashes
//! --html tools/dump-pages/line2_dashes.html`, `actual_full.png`) passes the
//! same check: point `LINE2_DASHES_THREE_FRAME` at it and the test judges it
//! too (TRS64: 0 misjudged pixels on all four rows at 5f610f5).
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use three_rs::addons::lines::{
    Line2, LineGeometry, LineSegments2, LineSegmentsGeometry, Wireframe, WireframeGeometry2,
};
use three_rs::geometries::icosahedron_geometry;
use three_rs::objects::Background;
use three_rs::{
    Color, MeshBasicNodeMaterial, PerspectiveCamera, Renderer, RendererParameters, Scene,
};

const WIDTH: u32 = 800;
const HEIGHT: u32 = 500;

/// One dashed row of the page: its height, and the dash rule along it.
struct Row {
    name: &'static str,
    y: f64,
    dash: f64,
    gap: f64,
    scale: f64,
    offset: f64,
}

const ROWS: [Row; 4] = [
    Row {
        name: "A: segment, offset 0",
        y: 1.8,
        dash: 0.5,
        gap: 0.5,
        scale: 1.0,
        offset: 0.0,
    },
    Row {
        name: "B: segment, offset 0.25",
        y: 1.2,
        dash: 0.5,
        gap: 0.5,
        scale: 1.0,
        offset: 0.25,
    },
    Row {
        name: "C: Line2 across two joins, scale 2",
        y: 0.4,
        dash: 0.3,
        gap: 0.2,
        scale: 2.0,
        offset: 0.0,
    },
    Row {
        name: "D: world units",
        y: -0.6,
        dash: 0.4,
        gap: 0.4,
        scale: 1.0,
        offset: 0.0,
    },
];

/// The page's `dashed( color, … )`: alphaToCoverage off, dashed on.
fn dashed(color: u32, linewidth: f64, row: &Row) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::line2(Color::from_hex(color));
    material.alpha_to_coverage = false;
    material.dashed = true;
    material.linewidth = linewidth;
    material.dash_size = row.dash;
    material.gap_size = row.gap;
    material.dash_scale = row.scale;
    material.dash_offset = row.offset;
    material
}

fn segment(scene: &mut Scene, y: f64, material: MeshBasicNodeMaterial) {
    let mut geometry = LineSegmentsGeometry::new();
    geometry.set_positions(vec![-3.5, y as f32, 0.0, 3.5, y as f32, 0.0]);
    let line = LineSegments2::new(&geometry, material);
    LineSegments2::compute_line_distances(&line);
    scene.add(&line);
}

fn render() -> Vec<u8> {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(WIDTH as f64, HEIGHT as f64);

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(Color::from_hex(0x000000)));

    segment(&mut scene, ROWS[0].y, dashed(0xff8040, 8.0, &ROWS[0]));
    segment(&mut scene, ROWS[1].y, dashed(0x40c0ff, 8.0, &ROWS[1]));

    let mut polyline = LineGeometry::new();
    polyline.set_positions(&[-3.5, 0.4, 0.0, -1.1, 0.4, 0.0, 1.3, 0.4, 0.0, 3.5, 0.4, 0.0]);
    let line = Line2::new(&polyline, dashed(0x80ff60, 6.0, &ROWS[2]));
    Line2::compute_line_distances(&line);
    scene.add(&line);

    let mut world = dashed(0xffe040, 0.1, &ROWS[3]);
    world.world_units = true;
    segment(&mut scene, ROWS[3].y, world);

    let wire_row = Row {
        name: "E",
        y: -1.7,
        dash: 0.08,
        gap: 0.06,
        scale: 1.0,
        offset: 0.0,
    };
    let wireframe = Wireframe::new(
        WireframeGeometry2::new(&icosahedron_geometry(0.6, 1)).as_segments(),
        dashed(0xe0e0ff, 2.0, &wire_row),
    );
    {
        let mut node = wireframe.borrow_mut();
        node.position.set(0.0, wire_row.y, 0.0);
        node.set_rotation(0.4, 0.6, 0.0);
    }
    Wireframe::compute_line_distances(&wireframe);
    scene.add(&wireframe);

    let mut camera = PerspectiveCamera::new(30.0, WIDTH as f64 / HEIGHT as f64, 1.0, 30.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 10.0);
    camera.update_matrix_world();

    renderer.render(&scene, &mut camera);
    let (width, height, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (WIDTH, HEIGHT));
    pixels
}

/// Half the visible height and width at z = 0 under the page's camera.
fn half_extent() -> (f64, f64) {
    let half_h = 10.0 * (15.0f64).to_radians().tan();
    (half_h * WIDTH as f64 / HEIGHT as f64, half_h)
}

/// The rows each line is judged on and its misjudged pixels, as lines of a
/// report: `(row, column, wanted lit, got lit)`.
fn judge(pixels: &[u8]) -> Vec<String> {
    let (half_w, half_h) = half_extent();
    let mut misjudged = Vec::new();
    for row in &ROWS {
        let py = ((1.0 - row.y / half_h) / 2.0 * HEIGHT as f64).floor() as usize;
        let period = row.dash + row.gap;
        let px_per_unit = WIDTH as f64 / (2.0 * half_w);
        let mut judged = 0;
        let mut lit_count = 0;
        for px in 0..WIDTH as usize {
            let x = ((px as f64 + 0.5) / WIDTH as f64 * 2.0 - 1.0) * half_w;
            let d = x + 3.5;
            // Distance to the nearest dash edge or end, in pixels.
            let ld = row.scale * d + row.offset;
            let phase = ld.rem_euclid(period);
            let to_edge = [phase, (phase - row.dash).abs(), period - phase]
                .into_iter()
                .fold(f64::INFINITY, f64::min)
                / row.scale
                * px_per_unit;
            let to_end = d.abs().min((d - 7.0).abs()) * px_per_unit;
            if to_edge < 1.5 || to_end < 1.5 {
                continue;
            }
            let want = (0.0..=7.0).contains(&d) && phase <= row.dash;
            let i = 4 * (py * WIDTH as usize + px);
            let got = pixels[i..i + 3].iter().any(|&c| c > 60);
            judged += 1;
            lit_count += usize::from(got);
            if want != got {
                misjudged.push(format!(
                    "{}: pixel ({px}, {py}), d {d:.3}: want {}, got {:?}",
                    row.name,
                    if want { "lit" } else { "black" },
                    &pixels[i..i + 3]
                ));
            }
        }
        println!(
            "{}: row {py}, {judged} pixels judged, {lit_count} lit",
            row.name
        );
    }
    misjudged
}

/// `LINE2_DASHES_THREE_FRAME`: three's own frame of the page, judged by the
/// same rule.
fn three_frame() -> Option<Vec<u8>> {
    let path = std::env::var_os("LINE2_DASHES_THREE_FRAME")?;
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
fn dashed_fat_lines_cut_where_three_cuts_them() {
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
