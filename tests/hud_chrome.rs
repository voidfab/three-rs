//! The fork's heads-up chrome builder (`three_rs::addons::hud_chrome`, TRS66):
//! rings, arcs, tick rings, bracket arcs, crop-mark corners, a floor grid and
//! any line geometry as data, built into one-pixel `Line` / `LineSegments`
//! whose `lineDistance` attribute `computeLineDistances()` wrote, drawn with
//! `LineDashedNodeMaterial` or, for a solid stroke, `LineBasicNodeMaterial`.
//! No GPU: this reads the pieces' points, the built objects' geometry and
//! their materials.
//!
//! Not a port (three.js has no such helper); what it is held to is its own
//! geometry and three's two rules it stands on: `computeLineDistances()`
//! measures only a non-indexed geometry (so an indexed wire is de-indexed by
//! `BufferGeometry.toNonIndexed()` first), and a strip's distances run on
//! round it while a `LineSegments`' carry on from one pair to the next.

use std::f64::consts::{PI, TAU};
use std::rc::Rc;

use three_rs::addons::hud_chrome::{measured_line, HudChrome, Piece, Stroke};
use three_rs::core::{BufferAttribute, BufferGeometry, ObjectRef};
use three_rs::materials::{MaterialKind, MeshBasicNodeMaterial};
use three_rs::math::Color;
use three_rs::objects::LineSegments;

const EPS: f64 = 1e-5;

fn radius(p: &[f32; 3]) -> f64 {
    f64::from(p[0]).hypot(f64::from(p[1]))
}

fn angle(p: &[f32; 3]) -> f64 {
    f64::from(p[1]).atan2(f64::from(p[0]))
}

/// The smallest turn from `a` to `b`, in (-PI, PI].
fn turn(a: f64, b: f64) -> f64 {
    let d = (b - a).rem_euclid(TAU);
    if d > PI {
        d - TAU
    } else {
        d
    }
}

fn length(a: &[f32; 3], b: &[f32; 3]) -> f64 {
    let d = |i: usize| f64::from(b[i]) - f64::from(a[i]);
    (d(0) * d(0) + d(1) * d(1) + d(2) * d(2)).sqrt()
}

/// The built object's geometry: its positions and its `lineDistance` values.
fn measured(object: &ObjectRef) -> (Vec<[f32; 3]>, Option<Vec<f32>>, bool, bool) {
    let node = object.borrow();
    let line = node.payload.line().expect("a line");
    let geometry = &line.geometry;
    let position = geometry.position().expect("positions");
    let points = (0..position.count())
        .map(|i| {
            let v = position.get_vector3(i);
            [v.x as f32, v.y as f32, v.z as f32]
        })
        .collect();
    let distances = geometry
        .get_attribute("lineDistance")
        .map(|a| (0..a.count()).map(|i| a.get_x(i) as f32).collect());
    (
        points,
        distances,
        line.is_line_segments,
        geometry.index.is_some(),
    )
}

fn material(object: &ObjectRef) -> MeshBasicNodeMaterial {
    object
        .borrow()
        .payload
        .material()
        .expect("a material")
        .clone()
}

fn cyan() -> Color {
    Color::from_hex(0x4fd8ff)
}

/// A unit cube's twelve edges over its eight corners, indexed: what a host
/// builds when it shares corners, and what `computeLineDistances()` refuses.
fn indexed_cube_edges() -> BufferGeometry {
    let mut corners = Vec::new();
    for i in 0..8 {
        corners.extend_from_slice(&[
            if i & 1 == 0 { -0.5 } else { 0.5 },
            if i & 2 == 0 { -0.5 } else { 0.5 },
            if i & 4 == 0 { -0.5 } else { 0.5 },
        ]);
    }
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(corners, 3));
    geometry.set_index(&[
        0, 1, 1, 3, 3, 2, 2, 0, // back face
        4, 5, 5, 7, 7, 6, 6, 4, // front face
        0, 4, 1, 5, 2, 6, 3, 7, // the four struts
    ]);
    geometry
}

#[test]
fn a_ring_is_a_closed_strip_on_its_radius() {
    let piece = Piece::Ring {
        radius: 1.9,
        segments: 96,
    };
    assert!(piece.is_strip());
    let points = piece.points();
    assert_eq!(points.len(), 97, "segments + 1 points");
    assert_eq!(
        points.first(),
        points.last(),
        "closed: it ends where it began"
    );
    for p in &points {
        assert!((radius(p) - 1.9).abs() < EPS, "{p:?}");
        assert_eq!(p[2], 0.0);
    }
}

#[test]
fn an_arc_runs_from_its_start_through_its_sweep() {
    let piece = Piece::Arc {
        radius: 1.2,
        start: 0.25 * PI,
        sweep: -0.5 * PI,
        segments: 10,
    };
    assert!(piece.is_strip());
    let points = piece.points();
    assert_eq!(points.len(), 11);
    assert!(turn(0.25 * PI, angle(&points[0])).abs() < EPS);
    assert!(turn(-0.25 * PI, angle(&points[10])).abs() < EPS);
    // the sweep's sign is its direction: every step turns the same way
    for w in points.windows(2) {
        assert!(turn(angle(&w[0]), angle(&w[1])) < 0.0);
        assert!((radius(&w[1]) - 1.2).abs() < EPS);
    }
}

#[test]
fn ticks_run_radially_and_the_majors_are_longer() {
    let piece = Piece::Ticks {
        radius: 1.5,
        count: 60,
        length: 0.08,
        major_every: 5,
        major_length: 0.2,
    };
    assert!(!piece.is_strip());
    let points = piece.points();
    assert_eq!(points.len(), 120, "a pair per tick");
    for (i, pair) in points.as_chunks::<2>().0.iter().enumerate() {
        let want = TAU * i as f64 / 60.0;
        assert!(
            turn(want, angle(&pair[0])).abs() < 1e-5,
            "tick {i} sits at its angle"
        );
        assert!(
            turn(want, angle(&pair[1])).abs() < 1e-5,
            "tick {i} is radial"
        );
        assert!(
            (radius(&pair[0]) - 1.5).abs() < EPS,
            "tick {i} starts on the radius"
        );
        let long = if i % 5 == 0 { 0.2 } else { 0.08 };
        assert!(
            (radius(&pair[1]) - (1.5 + long)).abs() < EPS,
            "tick {i}'s length"
        );
    }
    // a negative length points the ticks inward
    let inward = Piece::Ticks {
        radius: 1.5,
        count: 4,
        length: -0.1,
        major_every: 0,
        major_length: 0.0,
    }
    .points();
    for pair in inward.as_chunks::<2>().0.iter() {
        assert!((radius(&pair[1]) - 1.4).abs() < EPS);
    }
}

#[test]
fn brackets_are_centred_on_their_angles_and_carry_their_sweep() {
    let sweep = 50f64.to_radians();
    let piece = Piece::Brackets {
        radius: 1.25,
        count: 4,
        start: 0.25 * PI,
        sweep,
        segments: 12,
    };
    assert!(!piece.is_strip());
    let points = piece.points();
    assert_eq!(points.len(), 4 * 12 * 2, "each arc's segments as pairs");
    for (k, arc) in points.as_chunks::<24>().0.iter().enumerate() {
        let centre = 0.25 * PI + TAU * k as f64 / 4.0;
        let first = angle(&arc[0]);
        let last = angle(&arc[23]);
        assert!(
            turn(centre - sweep / 2.0, first).abs() < 1e-5,
            "bracket {k} begins"
        );
        assert!(
            turn(centre + sweep / 2.0, last).abs() < 1e-5,
            "bracket {k} ends"
        );
        // the pairs join end to start: one arc, drawn as segments
        for pair in arc.as_chunks::<2>().0.windows(2) {
            assert_eq!(pair[0][1], pair[1][0]);
        }
        for p in arc {
            assert!((radius(p) - 1.25).abs() < EPS);
        }
    }
}

#[test]
fn corners_mark_the_frame_at_its_four_corners() {
    let piece = Piece::Corners {
        width: 2.4,
        height: 1.6,
        length: 0.3,
    };
    assert!(!piece.is_strip());
    let points = piece.points();
    assert_eq!(points.len(), 16, "two marks a corner");
    let mut corners_seen = 0;
    for pair in points.as_chunks::<2>().0.iter() {
        let [a, b] = [pair[0], pair[1]];
        // each mark starts at a corner of the frame and runs along one edge into it
        assert!(
            (f64::from(a[0]).abs() - 1.2).abs() < EPS && (f64::from(a[1]).abs() - 0.8).abs() < EPS,
            "{a:?}"
        );
        assert!((length(&a, &b) - 0.3).abs() < EPS);
        let along_x = a[1] == b[1];
        let along_y = a[0] == b[0];
        assert!(
            along_x != along_y,
            "a mark runs along one edge: {a:?} {b:?}"
        );
        assert!(
            f64::from(b[0]).abs() <= 1.2 + EPS && f64::from(b[1]).abs() <= 0.8 + EPS,
            "inside: {b:?}"
        );
        corners_seen += 1;
    }
    assert_eq!(corners_seen, 8);
}

#[test]
fn the_grid_lies_on_the_floor_with_its_lines() {
    let piece = Piece::Grid {
        width: 12.0,
        depth: 8.0,
        columns: 6,
        rows: 4,
    };
    assert!(!piece.is_strip());
    let points = piece.points();
    assert_eq!(
        points.len(),
        2 * (7 + 5),
        "columns + 1 lines away, rows + 1 across"
    );
    for p in &points {
        assert_eq!(p[1], 0.0, "on the y = 0 floor");
        assert!(f64::from(p[0]).abs() <= 6.0 + EPS && f64::from(p[2]).abs() <= 4.0 + EPS);
    }
    // the lines running away start at the near edge (+z), so their dashes run off from the viewer
    let away = &points[..14];
    for pair in away.as_chunks::<2>().0.iter() {
        assert_eq!(pair[0][0], pair[1][0]);
        assert!(pair[0][2] > pair[1][2]);
    }
}

#[test]
fn the_built_chrome_is_a_group_of_measured_lines() {
    let hud = HudChrome::new()
        .ring(1.9, Stroke::dashed(cyan(), 0.16, 0.1).offset(0.05))
        .ticks(1.5, 36, 0.08, Stroke::solid(Color::from_hex(0xe8e4dc)))
        .brackets(
            1.25,
            4,
            0.25 * PI,
            50f64.to_radians(),
            Stroke::dashed(cyan(), 0.09, 0.05),
        )
        .build();
    assert_eq!(hud.parts.len(), 3);
    assert_eq!(
        hud.group.children().len(),
        3,
        "every part is the group's child"
    );
    for (part, child) in hud.parts.iter().zip(hud.group.children()) {
        assert!(
            ObjectRef::ptr_eq(part, &child),
            "in the order they were added"
        );
    }

    // the ring: a strip (a Line), its distances running on round it to its perimeter
    let (points, distances, segments, indexed) = measured(&hud.parts[0]);
    assert!(!segments && !indexed);
    let distances = distances.expect("computeLineDistances() ran on the ring");
    assert_eq!(distances.len(), points.len());
    assert_eq!(distances[0], 0.0);
    let n = (points.len() - 1) as f64;
    let perimeter = 2.0 * n * 1.9 * (PI / n).sin(); // the chords' sum
    assert!((f64::from(*distances.last().unwrap()) - perimeter).abs() < 1e-4);
    let ring = material(&hud.parts[0]);
    assert_eq!(ring.kind, MaterialKind::LineDashed);
    assert_eq!(
        (ring.dash_size, ring.gap_size, ring.dash_offset),
        (0.16, 0.1, 0.05)
    );
    assert_eq!(ring.color, cyan());

    // the ticks: solid, so LineBasicNodeMaterial, still measured (a host may dash it later)
    let (_, distances, segments, _) = measured(&hud.parts[1]);
    assert!(segments);
    assert!(distances.is_some());
    assert_eq!(
        material(&hud.parts[1]).kind,
        MeshBasicNodeMaterial::line(cyan()).kind
    );

    // the brackets: LineSegments, each pair carrying on from where the last one ended
    let (points, distances, segments, _) = measured(&hud.parts[2]);
    assert!(segments);
    let distances = distances.unwrap();
    let mut run = 0.0_f64;
    for (i, pair) in points.as_chunks::<2>().0.iter().enumerate() {
        assert!((f64::from(distances[2 * i]) - run).abs() < 1e-4);
        run += length(&pair[0], &pair[1]);
        assert!((f64::from(distances[2 * i + 1]) - run).abs() < 1e-4);
    }
}

#[test]
fn built_solid_the_chrome_keeps_its_lines_and_drops_its_dashes() {
    let chrome = HudChrome::new()
        .ring(1.9, Stroke::dashed(cyan(), 0.16, 0.1).offset(0.05))
        .corners(2.0, 2.0, 0.25, Stroke::dashed(cyan(), 0.05, 0.05));
    let dashed = chrome.build();
    let solid = chrome.build_with(false);
    for (d, s) in dashed.parts.iter().zip(&solid.parts) {
        assert_eq!(measured(d).0, measured(s).0, "the same lines");
        assert_eq!(measured(d).1, measured(s).1, "the same distances");
        let (d, s) = (material(d), material(s));
        assert_eq!(d.kind, MaterialKind::LineDashed);
        assert_eq!(s.kind, MeshBasicNodeMaterial::line(cyan()).kind);
        assert_eq!(d.color, s.color, "the same colour");
    }
}

#[test]
fn an_indexed_wire_is_de_indexed_before_it_is_measured() {
    // three's rule, kept: computeLineDistances() leaves an indexed geometry undashed
    let plain = LineSegments::new(
        Rc::new(indexed_cube_edges()),
        MeshBasicNodeMaterial::line_dashed(cyan()),
    );
    LineSegments::compute_line_distances(&plain);
    assert!(
        measured(&plain).1.is_none(),
        "three's warning, no distances"
    );

    // the builder's wire goes through toNonIndexed() first, so it dashes
    let hud = HudChrome::new()
        .wire(indexed_cube_edges(), Stroke::dashed(cyan(), 0.1, 0.05))
        .build();
    let (points, distances, segments, indexed) = measured(&hud.parts[0]);
    assert!(segments && !indexed);
    assert_eq!(points.len(), 24, "one vertex per index");
    let distances = distances.expect("measured once de-indexed");
    assert_eq!(distances.len(), 24);
    // twelve unit edges, carried on from one to the next
    for (i, pair) in distances.as_chunks::<2>().0.iter().enumerate() {
        assert!((f64::from(pair[0]) - i as f64).abs() < 1e-5);
        assert!((f64::from(pair[1]) - (i + 1) as f64).abs() < 1e-5);
    }

    // measured_line is the same step for a host's own geometry and material
    let line = measured_line(
        &indexed_cube_edges(),
        MeshBasicNodeMaterial::line_dashed(cyan()),
        true,
    );
    assert_eq!(measured(&line).1.as_deref(), Some(&distances[..]));
    // a non-indexed strip is measured as it is
    let strip = measured_line(
        &Piece::Ring {
            radius: 1.0,
            segments: 8,
        }
        .geometry(),
        MeshBasicNodeMaterial::line_dashed(cyan()),
        false,
    );
    let (points, distances, segments, _) = measured(&strip);
    assert!(!segments);
    assert_eq!(distances.unwrap().len(), points.len());
}

#[test]
fn a_part_marches_by_its_dash_offset() {
    let hud = HudChrome::new()
        .ring(1.0, Stroke::dashed(cyan(), 0.1, 0.1).offset(0.02))
        .ring(0.8, Stroke::solid(cyan()))
        .build();
    hud.set_dash_offset(0, 0.37);
    assert_eq!(material(&hud.parts[0]).dash_offset, 0.37);
    // a solid part has no dashes to move: left as built
    hud.set_dash_offset(1, 0.5);
    assert_eq!(material(&hud.parts[1]).dash_offset, 0.0);
}
