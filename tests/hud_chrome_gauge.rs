//! The heads-up chrome builder's value-driven gauge (`addons::hud_chrome`,
//! TRS67): [`Piece::Gauge`], an arc built whole once, of which a value in
//! `0..=1` shows the leading share through `geometry.drawRange`, and
//! [`Hud::set_value`], which moves that share on any built part (a strip by
//! whole chords, a `LineSegments` by whole pairs, so a tick ring becomes a
//! segmented gauge) without rebuilding anything: the geometry keeps its id,
//! its `Rc`, its attributes and their versions, so the renderer uploads
//! nothing and builds no program when a value moves.
//!
//! No GPU: this reads the built objects' geometry. The pages crate's
//! `the_hud_chrome_gauge_moves_without_a_rebuild` holds the same on a
//! renderer (no program, pipeline, geometry or buffer built per frame).

use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::addons::hud_chrome::{Hud, HudChrome, Piece, Stroke, GAUGE_SEGMENTS_PER_TURN};
use three_rs::core::{BufferGeometry, DrawRange, ObjectRef};
use three_rs::math::Color;

fn orange() -> Color {
    Color::from_hex(0xff7a1a)
}

/// The built part's geometry handle (the very `Rc` the line holds).
fn geometry(object: &ObjectRef) -> Rc<BufferGeometry> {
    object
        .borrow()
        .payload
        .line()
        .expect("a line")
        .geometry
        .clone()
}

/// What a rebuild would change: the geometry's id and address, and every
/// attribute's id and version, by name.
fn identity(object: &ObjectRef) -> (usize, usize, Vec<(String, usize, u32)>) {
    let geometry = geometry(object);
    let attributes = ["position", "lineDistance"]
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

fn draw_range(object: &ObjectRef) -> DrawRange {
    geometry(object).draw_range()
}

fn vertices(object: &ObjectRef) -> usize {
    geometry(object).position().expect("positions").count()
}

#[test]
fn a_gauge_is_its_whole_arc_drawn_to_its_value() {
    let gauge = Piece::Gauge {
        radius: 1.2,
        start: 0.5 * PI,
        sweep: -1.4 * PI,
        segments: 100,
        value: 0.25,
    };
    let arc = Piece::Arc {
        radius: 1.2,
        start: 0.5 * PI,
        sweep: -1.4 * PI,
        segments: 100,
    };
    // the whole sweep is built, whatever the value: the value only picks how much of it is drawn
    assert!(gauge.is_strip());
    assert_eq!(gauge.points(), arc.points());

    let hud = HudChrome::new()
        .piece(gauge.clone(), Stroke::solid(orange()))
        .build();
    assert_eq!(vertices(&hud.parts[0]), 101, "the whole arc's vertices");
    // a quarter of 100 chords: 25 chords, 26 vertices, from the start
    assert_eq!(
        draw_range(&hud.parts[0]),
        DrawRange {
            start: 0,
            count: Some(26)
        }
    );

    for (value, count) in [(0.0, 0), (1.0, 101), (0.504, 51), (0.006, 2), (0.004, 0)] {
        let piece = Piece::Gauge {
            radius: 1.2,
            start: 0.5 * PI,
            sweep: -1.4 * PI,
            segments: 100,
            value,
        };
        let hud = HudChrome::new()
            .piece(piece, Stroke::dashed(orange(), 0.1, 0.05))
            .build();
        assert_eq!(
            draw_range(&hud.parts[0]).count,
            Some(count),
            "value {value}: whole chords from the start (none at all below half a chord)"
        );
    }

    // the shorthand: GAUGE_SEGMENTS_PER_TURN chords a turn, so a 0.7-turn gauge moves in half-degree steps
    let hud = HudChrome::new()
        .gauge(1.2, 0.5 * PI, -1.4 * PI, 0.5, Stroke::solid(orange()))
        .build();
    let chords = vertices(&hud.parts[0]) - 1;
    assert!(
        (chords as f64 - 0.7 * GAUGE_SEGMENTS_PER_TURN as f64).abs() <= 1.0,
        "{chords} chords for 0.7 turn"
    );
    let step_degrees = 252.0 / chords as f64;
    assert!(
        step_degrees <= 0.5,
        "at most half a degree a step: {step_degrees}"
    );
    assert_eq!(
        draw_range(&hud.parts[0]).count,
        Some((0.5 * chords as f64).round() as usize + 1)
    );
}

#[test]
fn set_value_moves_the_draw_range_and_rebuilds_nothing() {
    let hud: Hud = HudChrome::new()
        .ring(1.7, Stroke::dashed(orange(), 0.16, 0.1).offset(0.05))
        .piece(
            Piece::Gauge {
                radius: 1.2,
                start: 0.5 * PI,
                sweep: -1.4 * PI,
                segments: 200,
                value: 1.0,
            },
            Stroke::dashed(orange(), 0.08, 0.04),
        )
        .build();
    let before = identity(&hud.parts[1]);
    let ring_before = (identity(&hud.parts[0]), draw_range(&hud.parts[0]));

    // (value, the vertices drawn, the share actually drawn: whole chords of 200)
    for (value, count, shown) in [
        (0.5, 101, 0.5),
        (0.123, 26, 0.125),
        (0.0, 0, 0.0),
        (1.0, 201, 1.0),
        (0.7771, 156, 0.775),
        (-0.4, 0, 0.0),
        (1.6, 201, 1.0),
        (f64::NAN, 0, 0.0),
    ] {
        let drawn = hud.set_value(1, value);
        assert_eq!(
            draw_range(&hud.parts[1]),
            DrawRange {
                start: 0,
                count: Some(count)
            },
            "value {value}"
        );
        assert_eq!(drawn, Some(shown), "value {value}: the share drawn");
        assert_eq!(
            identity(&hud.parts[1]),
            before,
            "value {value}: the same geometry, attributes and versions, nothing to upload"
        );
    }
    // the other parts are untouched, and a part that is not there is no part
    assert_eq!(
        (identity(&hud.parts[0]), draw_range(&hud.parts[0])),
        ring_before
    );
    assert_eq!(hud.set_value(7, 0.5), None);
}

#[test]
fn set_value_on_a_tick_ring_lights_whole_ticks() {
    // a segmented gauge: 24 ticks, a LineSegments of 48 vertices; a value lights whole ticks from angle 0
    let hud = HudChrome::new()
        .ticks(1.05, 24, -0.08, Stroke::solid(orange()))
        .build();
    let before = identity(&hud.parts[0]);
    for (value, count, shown) in [
        (0.5, 24, 0.5),
        (0.51, 24, 0.5),
        (0.53, 26, 13.0 / 24.0),
        (1.0, 48, 1.0),
        (0.01, 0, 0.0),
    ] {
        let drawn = hud.set_value(0, value);
        assert_eq!(
            draw_range(&hud.parts[0]).count,
            Some(count),
            "value {value}: two vertices a tick"
        );
        let shown: f64 = shown;
        assert!(
            (drawn.expect("a part") - shown).abs() < 1e-12,
            "value {value}"
        );
    }
    assert_eq!(identity(&hud.parts[0]), before);
}

#[test]
fn the_value_moves_in_place_on_a_geometry_the_renderer_has_seen() {
    // after a render the renderer holds a `Weak` on the part's geometry (its upload cache's liveness signal), and a
    // host may hold its own `Rc`: the range is still set on that one geometry, in place. (`Rc::get_mut` refuses past
    // either handle, and `Rc::make_mut` moves the geometry away from the `Weak`, which the renderer then sweeps and
    // uploads again: a rebuild per set.)
    let hud = HudChrome::new()
        .gauge(1.2, 0.0, PI, 1.0, Stroke::solid(orange()))
        .build();
    let held = geometry(&hud.parts[0]);
    let seen = Rc::downgrade(&held);
    let full = held.position().unwrap().count();
    let before = identity(&hud.parts[0]);
    assert_eq!(hud.set_value(0, 0.5), Some(0.5));
    assert_eq!(
        held.draw_range().count,
        Some((full - 1) / 2 + 1),
        "the host's handle is the line's geometry, half drawn"
    );
    assert!(
        Rc::ptr_eq(
            &seen.upgrade().expect("the renderer's Weak still live"),
            &held
        ),
        "the renderer's Weak still names the geometry the line draws"
    );
    assert_eq!(identity(&hud.parts[0]), before);
}
