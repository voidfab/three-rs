//! The heads-up chrome builder's fat-line twin and exact gauge end
//! (`addons::hud_chrome`, TRS68).
//!
//! A [`Stroke`] with a width ([`Stroke::width`]) builds its piece as a fat
//! line: a strip as a `Line2`, pairs as a `LineSegments2`, drawn with
//! `Line2NodeMaterial` at that many pixels (dashed when the stroke is). Its
//! value moves the same way a one-pixel part's does, with nothing rebuilt:
//! [`Hud::set_value`] sets the fat line's `geometry.instanceCount` (three's
//! `InstancedBufferGeometry.instanceCount`, one instance a chord or a pair)
//! through `&self`, so the geometry keeps its id, its `Rc`, its instanced
//! buffers and their versions.
//!
//! [`Hud::set_value_exact`] stops a strip exactly at its value: the whole
//! chords below it through the draw range (or the instance count), and the
//! last chord's drawn part as the part's tail, a one-chord line under it
//! ([`TAIL`]) placed by its transform alone, from the last whole chord's end
//! to the value's point on the next chord. No vertex is written.
//!
//! No GPU: this reads the built objects. The pages crate's
//! `the_hud_chrome_fat_gauge_moves_without_a_rebuild` holds the same on a
//! renderer.

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::hud_chrome::{HudChrome, Piece, Stroke, TAIL};
use three_rs::core::{BufferGeometry, ObjectRef};
use three_rs::materials::MaterialKind;
use three_rs::math::Color;

fn cyan() -> Color {
    Color::from_hex(0x4fd8ff)
}

/// The fat part's geometry handle (the very `Rc` its mesh holds).
fn fat_geometry(object: &ObjectRef) -> Rc<BufferGeometry> {
    object
        .borrow()
        .payload
        .mesh()
        .expect("a fat line is a mesh")
        .geometry
        .clone()
}

/// What a rebuild would change on a fat line: its geometry's id and address,
/// and its instanced attributes' ids and versions.
fn fat_identity(object: &ObjectRef) -> (usize, usize, Vec<(String, usize, u32)>) {
    let geometry = fat_geometry(object);
    let attributes = ["instanceStart", "instanceEnd", "instanceDistanceStart"]
        .iter()
        .map(|name| {
            let a = geometry.get_attribute(name).expect(name);
            (name.to_string(), a.id.get(), a.version())
        })
        .collect();
    (
        geometry.id.get(),
        Rc::as_ptr(&geometry) as usize,
        attributes,
    )
}

/// The one-pixel part's geometry handle.
fn thin_geometry(object: &ObjectRef) -> Rc<BufferGeometry> {
    object
        .borrow()
        .payload
        .line()
        .expect("a line")
        .geometry
        .clone()
}

fn gauge(segments: usize, value: f64) -> Piece {
    Piece::Gauge {
        radius: 1.2,
        start: 0.5 * PI,
        sweep: -1.4 * PI,
        segments,
        value,
    }
}

/// The part's tail, if it has one: its visibility, and where its transform
/// takes its chord's two ends ((0, 0, 0) and (1, 0, 0)) in the part's space.
fn tail(object: &ObjectRef) -> Option<(bool, [f64; 3], [f64; 3])> {
    let node = object.borrow();
    let tail = node
        .children
        .iter()
        .find(|child| child.borrow().name == TAIL)?
        .clone();
    drop(node);
    let tail = tail.borrow();
    let (p, angle, length) = (tail.position, tail.rotation.z, tail.scale.x);
    Some((
        tail.visible,
        [p.x, p.y, p.z],
        [p.x + length * angle.cos(), p.y + length * angle.sin(), p.z],
    ))
}

fn close(a: [f64; 3], b: [f32; 3], what: &str) {
    for k in 0..3 {
        assert!(
            (a[k] - f64::from(b[k])).abs() < 1e-5,
            "{what}: {a:?} against {b:?}"
        );
    }
}

fn lerp(a: [f32; 3], b: [f32; 3], t: f64) -> [f32; 3] {
    [0, 1, 2].map(|k| (f64::from(a[k]) + (f64::from(b[k]) - f64::from(a[k])) * t) as f32)
}

#[test]
fn a_stroke_with_a_width_builds_a_fat_line() {
    assert_eq!(
        Stroke::solid(cyan()).width,
        None,
        "a stroke starts one pixel"
    );
    let stroke = Stroke::solid(cyan()).width(1.5);
    assert_eq!(stroke.width, Some(1.5));
    let material = stroke.material();
    assert_eq!(material.kind, MaterialKind::Line2);
    assert_eq!(material.linewidth, 1.5);
    assert!(!material.dashed && !material.alpha_to_coverage);
    let dashed = Stroke::dashed(cyan(), 0.1, 0.05)
        .offset(0.02)
        .width(2.0)
        .material();
    assert_eq!(dashed.kind, MaterialKind::Line2);
    assert!(dashed.dashed);
    assert_eq!(
        (
            dashed.dash_size,
            dashed.gap_size,
            dashed.dash_offset,
            dashed.linewidth
        ),
        (0.1, 0.05, 0.02, 2.0)
    );

    let hud = HudChrome::new()
        .piece(gauge(100, 1.0), stroke)
        .ticks(1.05, 24, -0.08, Stroke::solid(cyan()).width(1.5))
        .ring(1.7, Stroke::solid(cyan()))
        .build();
    // a strip is a Line2: one instance a chord, the arc's 101 points as 100 segments
    let strip = hud.parts[0].borrow();
    assert_eq!(strip.object_type, "Line2");
    let mesh = strip.payload.mesh().expect("a fat line is a mesh");
    assert!(mesh.line_segments.is_some());
    assert_eq!(mesh.geometry.instance_count(), Some(100));
    let ends = mesh.geometry.get_attribute("instanceStart").unwrap();
    assert_eq!(ends.count(), 100);
    // the chords are the gauge's own: segment i runs from point i to point i + 1
    let points = gauge(100, 1.0).points();
    let start = mesh.geometry.get_attribute("instanceStart").unwrap();
    let end = mesh.geometry.get_attribute("instanceEnd").unwrap();
    for i in [0, 37, 99] {
        let s = start.get_vector3(i);
        let e = end.get_vector3(i);
        close([s.x, s.y, s.z], points[i], "chord start");
        close([e.x, e.y, e.z], points[i + 1], "chord end");
    }
    // measured: the distances run on along the arc
    assert!(mesh
        .geometry
        .get_attribute("instanceDistanceStart")
        .is_some());
    drop(strip);
    // pairs are a LineSegments2, one instance a tick; a stroke with no width is the one-pixel line as before
    let ticks = hud.parts[1].borrow();
    assert_eq!(ticks.object_type, "LineSegments2");
    assert_eq!(
        ticks.payload.mesh().unwrap().geometry.instance_count(),
        Some(24)
    );
    assert!(hud.parts[2].borrow().payload.line().is_some());
}

#[test]
fn set_value_moves_a_fat_gauge_by_its_instance_count_and_rebuilds_nothing() {
    let hud = HudChrome::new()
        .piece(
            gauge(200, 1.0),
            Stroke::dashed(cyan(), 0.08, 0.04).width(1.5),
        )
        .ticks(1.05, 24, -0.08, Stroke::solid(cyan()).width(1.5))
        .build();
    let held = fat_geometry(&hud.parts[0]);
    let seen = Rc::downgrade(&held);
    let before = fat_identity(&hud.parts[0]);
    // (value, the chords drawn, the share drawn): whole chords of 200, as a one-pixel gauge
    for (value, chords, shown) in [
        (0.5, 100, 0.5),
        (0.123, 25, 0.125),
        (0.0, 0, 0.0),
        (1.0, 200, 1.0),
        (0.7771, 155, 0.775),
        (-0.4, 0, 0.0),
        (1.6, 200, 1.0),
        (f64::NAN, 0, 0.0),
    ] {
        assert_eq!(hud.set_value(0, value), Some(shown), "value {value}");
        assert_eq!(held.instance_count(), Some(chords), "value {value}");
        assert_eq!(
            fat_identity(&hud.parts[0]),
            before,
            "value {value}: the same geometry, buffers and versions"
        );
    }
    assert!(
        Rc::ptr_eq(&seen.upgrade().expect("still live"), &held),
        "set in place: a Weak on the geometry still names it"
    );
    // a fat tick ring lights whole ticks
    for (value, ticks) in [(0.5, 12), (0.53, 13), (0.01, 0), (1.0, 24)] {
        hud.set_value(1, value);
        assert_eq!(
            fat_geometry(&hud.parts[1]).instance_count(),
            Some(ticks),
            "value {value}"
        );
    }
}

#[test]
fn set_value_exact_stops_a_thin_gauge_at_its_value() {
    let hud = HudChrome::new()
        .piece(gauge(100, 1.0), Stroke::solid(cyan()))
        .build();
    let geometry = thin_geometry(&hud.parts[0]);
    let position = geometry.get_attribute("position").unwrap();
    let before = (geometry.id.get(), position.id.get(), position.version());
    let points = gauge(100, 1.0).points();
    // 0.2537 of 100 chords: 25 whole (26 points drawn), and the tail 0.37 of the way along chord 25
    assert_eq!(hud.set_value_exact(0, 0.2537), Some(0.2537));
    assert_eq!(geometry.draw_range().count, Some(26));
    let (visible, from, to) = tail(&hud.parts[0]).expect("a tail");
    assert!(visible);
    close(
        from,
        points[25],
        "the tail starts at the last whole chord's end",
    );
    close(
        to,
        lerp(points[25], points[26], 0.37),
        "and ends at the value",
    );
    // below one chord: no whole chord, the tail alone from the start
    assert_eq!(hud.set_value_exact(0, 0.004), Some(0.004));
    assert_eq!(geometry.draw_range().count, Some(0));
    let (visible, from, to) = tail(&hud.parts[0]).unwrap();
    assert!(visible);
    close(from, points[0], "from the start");
    close(
        to,
        lerp(points[0], points[1], 0.4),
        "0.4 of the first chord",
    );
    // on a whole chord, at either end, and out of range: no tail drawn
    for (value, count) in [(0.25_f64, 26), (0.0, 0), (1.0, 101), (1.7, 101), (-1.0, 0)] {
        let shown = hud.set_value_exact(0, value).unwrap();
        assert_eq!(shown, value.clamp(0.0, 1.0));
        assert_eq!(geometry.draw_range().count, Some(count), "value {value}");
        assert!(!tail(&hud.parts[0]).unwrap().0, "value {value}: no tail");
    }
    // set_value takes it back to whole chords and hides the tail
    hud.set_value_exact(0, 0.613);
    assert!(tail(&hud.parts[0]).unwrap().0);
    assert_eq!(hud.set_value(0, 0.613), Some(0.61));
    assert!(!tail(&hud.parts[0]).unwrap().0);
    // no vertex written, nothing rebuilt; one tail, made once
    assert_eq!(
        (geometry.id.get(), position.id.get(), position.version()),
        before
    );
    let tails = hud.parts[0]
        .borrow()
        .children
        .iter()
        .filter(|c| c.borrow().name == TAIL)
        .count();
    assert_eq!(tails, 1);
}

#[test]
fn set_value_exact_stops_a_fat_gauge_at_its_value() {
    let hud = HudChrome::new()
        .piece(gauge(100, 1.0), Stroke::solid(cyan()).width(1.5))
        .ticks(1.05, 24, -0.08, Stroke::solid(cyan()))
        .build();
    let before = fat_identity(&hud.parts[0]);
    let points = gauge(100, 1.0).points();
    assert_eq!(hud.set_value_exact(0, 0.6612), Some(0.6612));
    assert_eq!(fat_geometry(&hud.parts[0]).instance_count(), Some(66));
    let (visible, from, to) = tail(&hud.parts[0]).expect("a tail");
    assert!(visible);
    close(from, points[66], "from the last whole chord's end");
    close(to, lerp(points[66], points[67], 0.12), "to the value");
    // the tail is the stroke's fat line: a one-chord Line2 at the part's width
    let node = hud.parts[0].borrow();
    let tail_node = node
        .children
        .iter()
        .find(|c| c.borrow().name == TAIL)
        .unwrap()
        .borrow();
    assert_eq!(tail_node.object_type, "Line2");
    let material = tail_node.material().expect("a material");
    assert_eq!(
        (material.kind, material.linewidth),
        (MaterialKind::Line2, 1.5)
    );
    drop(tail_node);
    drop(node);
    assert_eq!(fat_identity(&hud.parts[0]), before, "no instance written");
    // pairs have no partial pair: whole ticks, as set_value, and no tail
    assert_eq!(hud.set_value_exact(1, 0.53), Some(13.0 / 24.0));
    assert!(tail(&hud.parts[1]).is_none());
    assert_eq!(hud.set_value_exact(9, 0.5), None);
}
