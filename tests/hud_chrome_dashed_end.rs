//! The heads-up chrome builder's dashed exact end (`addons::hud_chrome`,
//! TRS69).
//!
//! [`Hud::set_value_exact`] draws the share of the last chord a value reaches
//! into as the part's tail ([`TAIL`]), a one-chord line from `( 0, 0, 0 )` to
//! `( 1, 0, 0 )` placed by its transform alone (TRS68). On a dashed part the
//! tail now carries the part's dashes through that partial chord: it is drawn
//! with the part's own dashed material (`LineDashedNodeMaterial`, or a dashed
//! `Line2NodeMaterial` for a fat part), its distances run 0 to 1 along its
//! chord, and its `dashOffset` and `scale` are set to where the part's dash
//! pattern stands at the chord's start and how far the tail stretches, so the
//! dash coordinate (`scale * lineDistance + dashOffset`) runs on from the last
//! whole chord to the value's point without a jump. Both are uniforms, so
//! nothing is rebuilt, and no vertex is written.
//!
//! A `dashOffset` of exactly zero builds the literal `0.0` into the program in
//! place of the uniform (`MaterialNode`), so a later offset would be lost:
//! the tail never takes it, writing one whole period (`dashSize + gapSize`,
//! the same dashes) in its place.
//!
//! No GPU: this reads the built objects. The pages crate's
//! `the_hud_chrome_dashed_gauge_moves_without_a_rebuild` holds the same on a
//! renderer.

use std::f64::consts::PI;

use three_rs::addons::hud_chrome::{Hud, HudChrome, Piece, Stroke, TAIL};
use three_rs::core::{BufferGeometry, ObjectRef};
use three_rs::materials::MaterialKind;
use three_rs::math::Color;

const DASH: f64 = 0.06;
const GAP: f64 = 0.035;
const PERIOD: f64 = DASH + GAP;

fn amber() -> Color {
    Color::from_hex(0xffd166)
}

/// A faceted gauge: sixteen chords over 0.7 of a turn, so a chord is long
/// enough to hold more than one period of dashes.
fn gauge() -> Piece {
    Piece::Gauge {
        radius: 0.62,
        start: 0.5 * PI,
        sweep: -1.4 * PI,
        segments: 16,
        value: 1.0,
    }
}

fn dashed() -> Stroke {
    Stroke::dashed(amber(), DASH, GAP).offset(0.01).scale(1.3)
}

/// A line object's geometry: a one-pixel line's, or a fat line's instanced
/// one.
fn geometry(object: &ObjectRef) -> std::rc::Rc<BufferGeometry> {
    let node = object.borrow();
    match node.payload.line() {
        Some(line) => line.geometry.clone(),
        None => node.payload.mesh().expect("a fat line").geometry.clone(),
    }
}

/// The distance measured to point (or instance start) `i` of a part.
fn distance(object: &ObjectRef, i: usize) -> f64 {
    let geometry = geometry(object);
    match geometry.get_attribute("lineDistance") {
        Some(distances) => distances.get_x(i),
        None => geometry
            .get_attribute("instanceDistanceStart")
            .expect("a fat line's distances")
            .get_x(i),
    }
}

/// The distances at a tail's two ends.
fn tail_distances(tail: &ObjectRef) -> (f64, f64) {
    let geometry = geometry(tail);
    match geometry.get_attribute("lineDistance") {
        Some(d) => (d.get_x(0), d.get_x(1)),
        None => (
            geometry.get_attribute("instanceDistanceStart").unwrap().get_x(0),
            geometry.get_attribute("instanceDistanceEnd").unwrap().get_x(0),
        ),
    }
}

fn find_tail(object: &ObjectRef) -> ObjectRef {
    object
        .borrow()
        .children
        .iter()
        .find(|child| child.borrow().name == TAIL)
        .expect("a tail")
        .clone()
}

/// What stays the same while a tail is moved: its material's id and version
/// (its program), its geometry's id and its position buffer's version.
fn tail_identity(tail: &ObjectRef) -> (String, u32, usize) {
    let node = tail.borrow();
    let material = node.material().expect("a material");
    (
        format!("{:?}", material.id),
        material.version,
        geometry(tail).id.get(),
    )
}

/// `a` and `b` name the same point of the dash pattern: equal, or a whole
/// number of periods apart.
fn same_phase(a: f64, b: f64, what: &str) {
    let off = (a - b).rem_euclid(PERIOD);
    assert!(
        off < 1e-5 || PERIOD - off < 1e-5,
        "{what}: {a} against {b} ({off} into the period)"
    );
}

/// Sets `value` exactly on part 0 of `hud` and checks the tail continues the
/// part's dash coordinate: at its start, the part's at the last whole chord's
/// end; at its end, the part's at the value's point on the next chord.
fn holds_the_phase(hud: &Hud, value: f64, kind: MaterialKind) {
    let chords = 16;
    assert_eq!(hud.set_value_exact(0, value), Some(value));
    let part = &hud.parts[0];
    let tail = find_tail(part);
    let (offset, scale) = {
        let node = part.borrow();
        let m = node.material().unwrap();
        (m.dash_offset, m.dash_scale)
    };
    let node = tail.borrow();
    assert!(node.visible, "value {value}: the tail is drawn");
    let m = node.material().expect("the tail's material");
    assert_eq!(m.kind, kind, "value {value}: the part's kind");
    assert!(
        m.kind == MaterialKind::LineDashed || m.dashed,
        "value {value}: the tail of a dashed part is dashed"
    );
    assert_eq!((m.dash_size, m.gap_size), (DASH, GAP), "value {value}");
    assert_ne!(
        m.dash_offset, 0.0,
        "value {value}: never the literal zero"
    );
    let (tail_offset, tail_scale) = (m.dash_offset, m.dash_scale);
    drop(node);
    let (d0, d1) = tail_distances(&tail);
    let reach = value * chords as f64;
    let whole = reach.floor() as usize;
    let part_share = reach - whole as f64;
    let (start, next) = (distance(part, whole), {
        // the next point's distance: the chord's far end
        let g = geometry(part);
        match g.get_attribute("lineDistance") {
            Some(d) => d.get_x(whole + 1),
            None => g
                .get_attribute("instanceDistanceEnd")
                .unwrap()
                .get_x(whole),
        }
    });
    let at_value = start + (next - start) * part_share;
    same_phase(
        tail_scale * d0 + tail_offset,
        scale * start + offset,
        &format!("value {value}: the tail starts in the part's phase"),
    );
    same_phase(
        tail_scale * d1 + tail_offset,
        scale * at_value + offset,
        &format!("value {value}: and ends in it at the value"),
    );
}

#[test]
fn a_dashed_thin_gauges_tail_carries_its_dashes() {
    let hud = HudChrome::new().piece(gauge(), dashed()).build();
    hud.set_value_exact(0, 0.2537);
    let tail = find_tail(&hud.parts[0]);
    let made = tail_identity(&tail);
    let position = geometry(&tail).position().unwrap().version();
    for value in [0.2537, 0.6131, 0.004, 0.97, 0.4422] {
        holds_the_phase(&hud, value, MaterialKind::LineDashed);
        assert_eq!(
            tail_identity(&find_tail(&hud.parts[0])),
            made,
            "value {value}: the one tail, its material and geometry as made"
        );
        assert_eq!(geometry(&tail).position().unwrap().version(), position);
    }
}

#[test]
fn a_dashed_fat_gauges_tail_carries_its_dashes() {
    let hud = HudChrome::new()
        .piece(gauge(), dashed().width(1.5))
        .build();
    hud.set_value_exact(0, 0.2537);
    let made = tail_identity(&find_tail(&hud.parts[0]));
    for value in [0.2537, 0.6131, 0.004, 0.97, 0.4422] {
        holds_the_phase(&hud, value, MaterialKind::Line2);
        assert_eq!(
            tail_identity(&find_tail(&hud.parts[0])),
            made,
            "value {value}: the one tail, its material and geometry as made"
        );
    }
    let tail = find_tail(&hud.parts[0]);
    let node = tail.borrow();
    assert_eq!(node.object_type, "Line2");
    assert_eq!(node.material().unwrap().linewidth, 1.5);
}

#[test]
fn a_solid_gauges_tail_stays_solid() {
    let hud = HudChrome::new()
        .piece(gauge(), Stroke::solid(amber()))
        .piece(gauge(), Stroke::solid(amber()).width(1.5))
        .build();
    hud.set_value_exact(0, 0.3);
    hud.set_value_exact(1, 0.3);
    let thin = find_tail(&hud.parts[0]);
    assert_eq!(
        thin.borrow().material().unwrap().kind,
        MaterialKind::Basic
    );
    let fat = find_tail(&hud.parts[1]);
    let node = fat.borrow();
    let m = node.material().unwrap();
    assert_eq!(m.kind, MaterialKind::Line2);
    assert!(!m.dashed);
}

#[test]
fn the_tails_offset_is_never_the_literal_zero() {
    // a part at offset 0 and a value inside its first chord: the tail's offset works out at exactly 0, which a
    // first build would bake in as the literal; one whole period draws the same dashes
    for stroke in [
        Stroke::dashed(amber(), DASH, GAP),
        Stroke::dashed(amber(), DASH, GAP).width(1.5),
    ] {
        let hud = HudChrome::new().piece(gauge(), stroke).build();
        assert_eq!(hud.set_value_exact(0, 0.02), Some(0.02));
        let tail = find_tail(&hud.parts[0]);
        let node = tail.borrow();
        let offset = node.material().unwrap().dash_offset;
        assert_ne!(offset, 0.0, "never the literal zero");
        same_phase(offset, 0.0, "the same dashes as offset 0");
    }
}

#[test]
fn set_dash_offset_carries_the_tail_with_its_part() {
    for stroke in [dashed(), dashed().width(1.5)] {
        let hud = HudChrome::new().piece(gauge(), stroke).build();
        hud.set_value_exact(0, 0.4);
        // the part marches: its tail's dashes march with it, still in phase at the value
        hud.set_dash_offset(0, 0.25);
        let kind = hud.parts[0].borrow().material().unwrap().kind;
        let tail = find_tail(&hud.parts[0]);
        let before = tail.borrow().material().unwrap().dash_offset;
        holds_the_phase(&hud, 0.4, kind);
        let after = tail.borrow().material().unwrap().dash_offset;
        same_phase(after, before, "set_dash_offset already moved the tail");
    }
}
