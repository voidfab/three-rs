//! A heads-up ring instrument and a framed wireframe, every line built by the
//! fork's heads-up chrome builder (`addons::hud_chrome`, TRS66) as data
//! rather than by hand. On the left, an instrument of rings: an outer ring
//! whose dashes march round it, a tick ring with longer majors, a fine ring
//! marching the other way, a gauge on a spring with a needle at its end,
//! inward ticks and three bracket arcs turning outside it all. The gauge
//! (TRS67) is built whole once and drawn to its value through
//! `geometry.drawRange` ([`Hud::set_value`]); the value is an underdamped
//! spring chasing a new target every two seconds ([`gauge_value`]), so it
//! overshoots, rings and settles, and pegs at either end when it overshoots
//! past them. Inside it all, the gauge's fat-line twin (TRS68): the same
//! value on a cyan gauge 1.5 pixels wide, a `Line2` drawn to its value by its
//! instance count, which stops exactly at the value: the share of the chord
//! the value reaches into is the part's tail, placed by its transform
//! ([`Hud::set_value_exact`]). Inside the twin, a dashed gauge on the same
//! value (TRS69): amber, 1.5 pixels wide and faceted, sixteen chords over its
//! sweep, so a chord is long and holds more than one period of dashes. Its
//! end glides with the value through the partial last chord, the tail, which
//! carries the dashes on in phase, so they stay put on the facets as the end
//! sweeps over them rather than the tail drawing one solid stroke.
//! [`init_smooth`] builds the page on a renderer with `antialias` (four
//! samples) and the fat strokes with `alphaToCoverage`, for a host that
//! times what smooth fat chrome costs. On the right, crop marks frame a dashed
//! wireframe cube that turns and marches; the cube is an indexed geometry
//! (twelve edges over eight shared corners), which `computeLineDistances()`
//! alone would leave undashed, so the builder de-indexes it first. Under both,
//! a dashed floor grid whose dashes run off from the viewer.
//!
//! It is not a port; three.js has no page or helper for it. Dashed strokes are
//! `LineDashedNodeMaterial`, solid ones `LineBasicNodeMaterial`; the marching
//! is `dashOffset` moving each frame, a uniform read per draw, so no program is
//! rebuilt (every marching part starts its offset off zero, see the builder's
//! notes); the gauge's range and its twin's instance count are read per draw
//! and the needle and the twin's tail are moved objects, so a moving value
//! uploads nothing either. Nothing is read from three.js's assets. [`init_with`] builds the
//! same frame with every line solid, for a host that times what the dashes
//! cost a frame.

use std::f64::consts::PI;

use three_rs::addons::controls::OrbitControls;
use three_rs::addons::hud_chrome::{Hud, HudChrome, Piece, Stroke};
use three_rs::core::{BufferAttribute, BufferGeometry};
use three_rs::objects::Background;
use three_rs::{Color, PerspectiveCamera, Renderer, RendererParameters, Scene};

pub const INNER_WIDTH: f64 = 800.0;
pub const INNER_HEIGHT: f64 = 500.0;
/// `renderer.setPixelRatio( window.devicePixelRatio )`.
pub const DPR: f64 = 1.0;

/// The instrument's parts, in the order the builder adds them.
pub const OUTER_RING: usize = 0;
pub const FINE_RING: usize = 2;
pub const GAUGE: usize = 3;
pub const BRACKETS: usize = 5;
pub const NEEDLE: usize = 6;
/// The gauge's fat-line twin (TRS68), and its radius and width.
pub const FAT_GAUGE: usize = 7;
pub const FAT_GAUGE_RADIUS: f64 = 0.82;
pub const FAT_WIDTH: f64 = 1.5;
/// The dashed gauge (TRS69): its part, radius, chords over its sweep and its
/// dash and gap (world units).
pub const DASHED_GAUGE: usize = 8;
pub const DASHED_GAUGE_RADIUS: f64 = 0.62;
pub const DASHED_GAUGE_SEGMENTS: usize = 16;
pub const DASHED_GAUGE_DASH: (f64, f64) = (0.06, 0.035);

/// The gauge: where it starts (the top) and how far it turns when full
/// (clockwise, 0.7 of a turn).
pub const GAUGE_START: f64 = 0.5 * PI;
pub const GAUGE_SWEEP: f64 = -1.4 * PI;

/// The gauge's spring: its damping ratio and natural frequency (Hz), and the
/// targets it chases, one every [`TARGET_SECONDS`], round and round.
const SPRING_DAMPING: f64 = 0.42;
const SPRING_HZ: f64 = 1.15;
const TARGETS: [f64; 5] = [0.30, 0.78, 0.52, 0.92, 0.12];
const TARGET_SECONDS: f64 = 2.0;

/// The gauge's value at `t` seconds: an underdamped spring (the closed form of
/// `x'' = -w^2 (x - target) - 2 z w x'`) that starts each lap at rest on the
/// last target and chases [`TARGETS`] in turn, a new one every two seconds;
/// the state carries from one target to the next. Its overshoot passes 0 and
/// 1 (`Hud::set_value` pegs it there). A pure function of `t`, so a film and
/// a host's frame at the same time agree; a lap is ten seconds, and a spring
/// at these values has settled to within a quarter of a percent of its target
/// by the lap's seam.
pub fn gauge_value(t: f64) -> f64 {
    let w = 2.0 * PI * SPRING_HZ;
    let sigma = SPRING_DAMPING * w;
    let wd = w * (1.0 - SPRING_DAMPING * SPRING_DAMPING).sqrt();
    let lap = TARGET_SECONDS * TARGETS.len() as f64;
    let tau = t.rem_euclid(lap);
    let (mut x, mut v) = (TARGETS[TARGETS.len() - 1], 0.0);
    for (k, &target) in TARGETS.iter().enumerate() {
        let span = (tau - k as f64 * TARGET_SECONDS).min(TARGET_SECONDS);
        if span <= 0.0 {
            break;
        }
        let a = x - target;
        let b = (v + sigma * a) / wd;
        let (decay, cos, sin) = ((-sigma * span).exp(), (wd * span).cos(), (wd * span).sin());
        x = target + decay * (a * cos + b * sin);
        v = decay * ((b * wd - sigma * a) * cos - (a * wd + sigma * b) * sin);
    }
    x
}
/// The frame's wireframe cube.
pub const CUBE: usize = 1;

pub struct App {
    pub renderer: Renderer,
    pub camera: PerspectiveCamera,
    pub scene: Scene,
    /// The ring instrument, left of centre.
    pub instrument: Hud,
    /// The crop-marked frame and its cube, right of centre.
    pub frame: Hud,
    /// The floor grid.
    pub floor: Hud,
    /// `Some( value )` holds both gauges still at it (for a host that times
    /// what a moving value costs); `None` drives them by [`gauge_value`].
    pub hold: Option<f64>,
}

fn hex(color: u32) -> Color {
    Color::from_hex(color)
}

/// A cube's twelve edges over its eight corners, indexed.
fn cube_edges(size: f32) -> BufferGeometry {
    let h = size / 2.0;
    let corners: Vec<f32> = (0..8)
        .flat_map(|i| {
            [
                if i & 1 == 0 { -h } else { h },
                if i & 2 == 0 { -h } else { h },
                if i & 4 == 0 { -h } else { h },
            ]
        })
        .collect();
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(corners, 3));
    geometry.set_index(&[
        0, 1, 1, 3, 3, 2, 2, 0, 4, 5, 5, 7, 7, 6, 6, 4, 0, 4, 1, 5, 2, 6, 3, 7,
    ]);
    geometry
}

/// The instrument: nine pieces, concentric at its origin.
fn instrument() -> HudChrome {
    HudChrome::new()
        .ring(1.7, Stroke::dashed(hex(0x4fd8ff), 0.16, 0.1).offset(0.05))
        .piece(
            Piece::Ticks {
                radius: 1.7,
                count: 72,
                length: 0.07,
                major_every: 6,
                major_length: 0.18,
            },
            Stroke::solid(hex(0xe8e4dc)),
        )
        .ring(1.42, Stroke::dashed(hex(0xff7a1a), 0.035, 0.06).offset(4.0))
        .gauge(
            1.2,
            GAUGE_START,
            GAUGE_SWEEP,
            gauge_value(0.0),
            Stroke::solid(hex(0xff7a1a)),
        )
        .ticks(1.05, 24, -0.08, Stroke::solid(hex(0x2f5d73)))
        .brackets(
            1.95,
            3,
            0.5 * PI,
            40f64.to_radians(),
            Stroke::dashed(hex(0xe8e4dc), 0.09, 0.05).offset(0.02),
        )
        // the needle: one radial tick across the gauge, turned to its end
        .piece(
            Piece::Ticks {
                radius: 1.12,
                count: 1,
                length: 0.16,
                major_every: 0,
                major_length: 0.16,
            },
            Stroke::solid(hex(0xe8e4dc)),
        )
        // the gauge's fat-line twin: the same value, 1.5 pixels wide, stopping exactly at it
        .gauge(
            FAT_GAUGE_RADIUS,
            GAUGE_START,
            GAUGE_SWEEP,
            gauge_value(0.0),
            Stroke::solid(hex(0x4fd8ff)).width(FAT_WIDTH),
        )
        // the dashed gauge: faceted, 1.5 pixels wide, its dashes carried through the partial last chord
        .piece(
            Piece::Gauge {
                radius: DASHED_GAUGE_RADIUS,
                start: GAUGE_START,
                sweep: GAUGE_SWEEP,
                segments: DASHED_GAUGE_SEGMENTS,
                value: gauge_value(0.0),
            },
            Stroke::dashed(hex(0xffd166), DASHED_GAUGE_DASH.0, DASHED_GAUGE_DASH.1)
                .width(FAT_WIDTH),
        )
}

/// The frame: crop marks round an indexed wireframe cube.
fn frame() -> HudChrome {
    HudChrome::new()
        .corners(2.6, 2.6, 0.35, Stroke::solid(hex(0xe8e4dc)))
        .wire(
            cube_edges(1.25),
            Stroke::dashed(hex(0xbfefff), 0.06, 0.04).offset(0.01),
        )
}

/// The floor: a 12 by 12 grid whose near edge is at the frame's front.
fn floor() -> HudChrome {
    HudChrome::new().grid(
        12.0,
        12.0,
        12,
        12,
        Stroke::dashed(hex(0x2f8f6f), 0.25, 0.2).offset(0.03),
    )
}

pub fn init() -> App {
    init_with(true)
}

/// The frame with its dashed strokes dashed (the page's), or every stroke
/// solid: the same pieces, distances and colours.
pub fn init_with(dashed: bool) -> App {
    build(dashed, false)
}

/// The page's frame on a renderer with `antialias` (`msaa`, four samples) and
/// its fat strokes built with `alphaToCoverage` on, so their edges resolve
/// smooth; `false` is the page as [`init`] builds it (TRS69).
pub fn init_smooth(msaa: bool) -> App {
    build(true, msaa)
}

fn build(dashed: bool, msaa: bool) -> App {
    let camera = PerspectiveCamera::new(35.0, INNER_WIDTH / INNER_HEIGHT, 0.1, 50.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 8.0);

    // `new THREE.WebGPURenderer( { antialias } )`: four samples when `msaa`
    let mut parameters = RendererParameters::default();
    parameters.antialias = msaa;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(DPR);
    renderer.set_size(INNER_WIDTH, INNER_HEIGHT);

    let mut scene = Scene::new();
    scene.background = Some(Background::Color(hex(0x05080d)));

    let instrument = instrument().alpha_to_coverage(msaa).build_with(dashed);
    instrument.group.borrow_mut().position.set(-1.85, 0.1, 0.0);
    scene.add(&instrument.group);

    let frame = frame().build_with(dashed);
    frame.group.borrow_mut().position.set(2.0, 0.1, 0.0);
    scene.add(&frame.group);

    let floor = floor().build_with(dashed);
    floor.group.borrow_mut().position.set(0.0, -2.2, -3.0);
    scene.add(&floor.group);

    let mut app = App {
        renderer,
        camera,
        scene,
        instrument,
        frame,
        floor,
        hold: None,
    };
    pose(&mut app, 0.0);
    app
}

/// The frame with its dashed strokes dashed, both gauges held still at
/// `value` (the cost row's base for a moving value).
pub fn init_held(value: f64) -> App {
    let mut app = init_with(true);
    app.hold = Some(value);
    pose(&mut app, 0.0);
    app
}

/// Everything at `t` seconds: the outer ring's dashes march round once a
/// period in 1.5 s and the fine ring's the other way, the brackets turn once
/// in 20 s against them, the gauge fills to its spring's value (or the held
/// one) with the needle at its end and its fat twin and the dashed gauge to
/// exactly the same value,
/// the cube turns in 12 s about y and rocks about x while its
/// dashes run along its edges, and the floor's dashes run off.
fn pose(app: &mut App, t: f64) {
    app.instrument
        .set_dash_offset(OUTER_RING, 0.05 + 0.26 * t / 1.5);
    app.instrument.set_dash_offset(FINE_RING, 4.0 - 0.095 * t);
    app.instrument.parts[BRACKETS]
        .borrow_mut()
        .set_rotation(0.0, 0.0, -2.0 * PI * t / 20.0);
    // the needle sits where the drawn arc ends (whole chords, as set_value drew it)
    let value = app.hold.unwrap_or_else(|| gauge_value(t));
    let shown = app.instrument.set_value(GAUGE, value).unwrap_or(0.0);
    app.instrument.set_value_exact(FAT_GAUGE, value);
    app.instrument.set_value_exact(DASHED_GAUGE, value);
    app.instrument.parts[NEEDLE].borrow_mut().set_rotation(
        0.0,
        0.0,
        GAUGE_START + GAUGE_SWEEP * shown,
    );
    app.frame.parts[CUBE].borrow_mut().set_rotation(
        0.5 + 0.35 * (2.0 * PI * t / 9.0).sin(),
        2.0 * PI * t / 12.0,
        0.0,
    );
    app.frame.set_dash_offset(CUBE, 0.01 + 0.08 * t);
    app.floor.set_dash_offset(0, 0.03 + 0.6 * t);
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
        .unwrap_or_else(|| "target/hud_chrome.png".to_string());
    three_rs::testing::write_png(&path, width, height, &pixels);
    println!("wrote {path} ({width}x{height})");
}
