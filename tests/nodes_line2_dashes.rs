//! `Line2NodeMaterial` with `dashed: true` (`_useDash`) against three's own
//! dump of `tools/dump-pages/line2_dashes.html`, and
//! `LineSegments2.computeLineDistances()`. No GPU: this reads the generated
//! WGSL and the geometry.
//!
//! The fixtures in `tests/fixtures/line2_dashes/` are `node
//! tools/dump-webgpu.mjs line2_dashes --html tools/dump-pages/line2_dashes.html`'
//! modules at three 5f610f5, verbatim (TRS64, on the Air): `screen` the
//! screen-space line with `dashOffset: 0` (`m00` / `m01`, the program the
//! page's lines A, C and E share), `offset` the same with `dashOffset: 0.25`
//! (`m02` / `m03`, line B), `world` the world-units line (`m04` / `m05`,
//! line D).
//!
//! Not a whole-file diff, for the reasons `tests/nodes_line2_world_units.rs`
//! gives (r187dev's `let nodeConstN` against the port's hoisted
//! `nodeVarN`; the `VERTEX_` sub-build names). What is compared, with every
//! temporary, uniform, varying and function renumbered by first appearance:
//!
//! - the fragment `main` body in full: the property assignments, the two
//!   `discard`s (the caps, the gaps), and for world units the distance with
//!   no coverage after it;
//! - every vertex line that reads or writes a distance (`distanceStart`,
//!   `distanceEnd`, their trim at the near plane, `lineDistance` and the
//!   scaled pick that feeds it, with the offset a literal 0 or a uniform);
//! - the vertex inputs, the two distance attributes among them;
//! - for world units, every write to the `world*` varyings: no cap
//!   extension under dashes.

use std::collections::HashMap;

use three_rs::addons::lines::{Line2, LineGeometry, LineSegments2, LineSegmentsGeometry};
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::math::Color;
use three_rs::nodes::{NodeBuilder, NodeProgram};

const SCREEN_VERTEX: &str = include_str!("fixtures/line2_dashes/screen.vert.wgsl");
const SCREEN_FRAGMENT: &str = include_str!("fixtures/line2_dashes/screen.frag.wgsl");
const OFFSET_VERTEX: &str = include_str!("fixtures/line2_dashes/offset.vert.wgsl");
const OFFSET_FRAGMENT: &str = include_str!("fixtures/line2_dashes/offset.frag.wgsl");
const WORLD_VERTEX: &str = include_str!("fixtures/line2_dashes/world.vert.wgsl");
const WORLD_FRAGMENT: &str = include_str!("fixtures/line2_dashes/world.frag.wgsl");

/// The page's `dashed( color, { linewidth, dashSize, gapSize, scale,
/// dashOffset } )` with `alphaToCoverage: false`, built over a segment whose
/// distances `computeLineDistances()` gave.
fn program(dash_offset: f64, world_units: bool) -> NodeProgram {
    let mut geometry = LineSegmentsGeometry::new();
    geometry.set_positions(vec![-3.5, 1.8, 0.0, 3.5, 1.8, 0.0]);
    let mut material = MeshBasicNodeMaterial::line2(Color::from_hex(0xff8040));
    material.alpha_to_coverage = false;
    material.dashed = true;
    material.linewidth = if world_units { 0.1 } else { 8.0 };
    material.dash_size = 0.5;
    material.gap_size = 0.5;
    material.dash_offset = dash_offset;
    material.world_units = world_units;
    let line = LineSegments2::new(&geometry, material.clone());
    LineSegments2::compute_line_distances(&line);
    let attributes = line
        .borrow()
        .payload
        .mesh()
        .expect("a fat line is a mesh")
        .geometry
        .attribute_descs();
    let flow = setup(
        &material,
        &SetupContext {
            geometry_attributes: attributes,
            ..SetupContext::default()
        },
        None,
    );
    NodeBuilder::new().build(&flow)
}

/// Fold `nodeConstN` / `nodeVarN` into one `tmpN` namespace, renumber every
/// counter by first appearance, drop `let`, and drop blank lines (r187 leaves
/// a tab-only line after each assignment inside an `If`).
fn canonical(lines: &[&str]) -> Vec<String> {
    let mut out = lines
        .iter()
        .map(|line| line.trim_end())
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
        .replace("nodeVarying", "VARYING")
        .replace("nodeConst", "tmp9999")
        .replace("nodeVar", "tmp")
        .replace("VARYING", "nodeVarying")
        .replace("let ", "");
    for prefix in ["nodeUniform", "nodeVarying", "tmp", "fn"] {
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut result = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(at) = rest.find(prefix) {
            result.push_str(&rest[..at]);
            let after = &rest[at + prefix.len()..];
            let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
            if digits.is_empty() {
                result.push_str(prefix);
                rest = after;
                continue;
            }
            let next = seen.len();
            let n = *seen.entry(digits.clone()).or_insert(next);
            result.push_str(&format!("{prefix}{n}"));
            rest = &after[digits.len()..];
        }
        result.push_str(rest);
        out = result;
    }
    out.lines().map(str::to_string).collect()
}

/// The lines between `start` (exclusive) and the next line equal to `}`.
fn section<'a>(wgsl: &'a str, start: &str) -> Vec<&'a str> {
    wgsl.lines()
        .skip_while(|line| !line.starts_with(start))
        .skip(1)
        .take_while(|line| *line != "}")
        .collect()
}

#[track_caller]
fn assert_lines(port: Vec<String>, three: Vec<String>, what: &str) {
    if port == three {
        return;
    }
    let mut report = String::new();
    for (i, (a, b)) in port.iter().zip(&three).enumerate() {
        if a != b {
            report.push_str(&format!(
                "line {}:\n  port : {a:?}\n  three: {b:?}\n",
                i + 1
            ));
        }
    }
    report.push_str(&format!(
        "lines: port {} three {}\n",
        port.len(),
        three.len()
    ));
    panic!("{what} differs from three.js\n{report}");
}

/// The vertex main's lines that read or write a distance along the line:
/// the two `distance*` vars and their trims, and the `if` / `else` the
/// scaled pick hoists into (the `tmp` it assigns, then `lineDistance`).
fn distance_lines(wgsl: &str) -> Vec<String> {
    let main = section(wgsl, "fn main(");
    let picks: Vec<&str> = main
        .iter()
        .copied()
        .filter(|line| line.contains("istance"))
        .collect();
    canonical(&picks)
}

/// The vertex entry point's inputs, whitespace folded.
fn signature(wgsl: &str) -> String {
    let start = wgsl.find("fn main(").expect("a vertex main");
    let end = start + wgsl[start..].find('{').expect("a body");
    wgsl[start..end]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn screen_space_fragment_matches_three() {
    for (offset, three, what) in [
        (0.0, SCREEN_FRAGMENT, "fragment main (dashOffset 0)"),
        (0.25, OFFSET_FRAGMENT, "fragment main (dashOffset 0.25)"),
    ] {
        let program = program(offset, false);
        assert_lines(
            canonical(&section(&program.fragment_wgsl, "fn main(")),
            canonical(&section(three, "fn main(")),
            what,
        );
    }
}

#[test]
fn screen_space_distances_match_three() {
    for (offset, three, what) in [
        (0.0, SCREEN_VERTEX, "vertex distances (dashOffset 0)"),
        (0.25, OFFSET_VERTEX, "vertex distances (dashOffset 0.25)"),
    ] {
        let program = program(offset, false);
        let port = distance_lines(&program.vertex_wgsl);
        assert!(port.len() >= 7, "{}", program.vertex_wgsl);
        assert_lines(port, distance_lines(three), what);
    }
    // three's `MaterialNode`: an offset of 0 is the literal, not a uniform
    // (the var's name is the builder's, so only the sum's tail is compared).
    let offset_term = |wgsl: &str| {
        let line = wgsl
            .lines()
            .find(|l| l.contains("varyings.lineDistance ="))
            .expect("the lineDistance write")
            .trim()
            .to_string();
        line.ends_with(" + 0.0 );")
    };
    assert!(offset_term(SCREEN_VERTEX));
    assert!(offset_term(&program(0.0, false).vertex_wgsl));
    assert!(!offset_term(&program(0.25, false).vertex_wgsl));
    assert!(!offset_term(OFFSET_VERTEX));
}

#[test]
fn vertex_inputs_match_three() {
    for (world_units, three) in [(false, SCREEN_VERTEX), (true, WORLD_VERTEX)] {
        let three = signature(three);
        assert!(
            three.contains("@location( 3 ) instanceDistanceStart : f32"),
            "{three}"
        );
        assert_eq!(signature(&program(0.0, world_units).vertex_wgsl), three);
    }
}

#[test]
fn world_units_fragment_matches_three() {
    let program = program(0.0, true);
    assert_lines(
        canonical(&section(&program.fragment_wgsl, "fn main(")),
        canonical(&section(WORLD_FRAGMENT, "fn main(")),
        "world-units fragment main",
    );
}

/// Under dashes a world-units ribbon keeps its height offset and loses its
/// cap extension, its added width and its endcap fold: two writes to
/// `worldPos`, not five.
#[test]
fn world_units_vertex_writes_match_three() {
    let program = program(0.0, true);
    let writes = |wgsl: &str| -> Vec<String> {
        let lines: Vec<&str> = wgsl
            .lines()
            .filter(|line| line.trim_start().starts_with("varyings.world"))
            .collect();
        canonical(&lines)
    };
    let port = writes(&program.vertex_wgsl);
    assert_eq!(port.len(), 4, "{}", program.vertex_wgsl);
    assert_lines(port, writes(WORLD_VERTEX), "world* writes under dashes");
    assert_lines(
        distance_lines(&program.vertex_wgsl),
        distance_lines(WORLD_VERTEX),
        "world-units vertex distances",
    );
}

/// `computeLineDistances()` on a `Line2`: the cumulative length runs on
/// across the polyline's joins, two floats per segment, in one interleaved
/// instanced buffer read as `instanceDistanceStart` / `instanceDistanceEnd`.
#[test]
fn line_distances_run_on_across_the_joins() {
    let mut polyline = LineGeometry::new();
    polyline.set_positions(&[-3.5, 0.4, 0.0, -1.1, 0.4, 0.0, 1.3, 0.4, 0.0, 3.5, 0.4, 0.0]);
    let line = Line2::new(
        &polyline,
        MeshBasicNodeMaterial::line2(Color::from_hex(0xffffff)),
    );
    Line2::compute_line_distances(&line);
    let object = line.borrow();
    let geometry = &object.payload.mesh().unwrap().geometry;
    let start = geometry
        .get_attribute("instanceDistanceStart")
        .expect("instanceDistanceStart");
    let end = geometry
        .get_attribute("instanceDistanceEnd")
        .expect("instanceDistanceEnd");
    let read = |attribute: &three_rs::core::BufferAttribute| -> Vec<f64> {
        (0..attribute.count()).map(|i| attribute.get_x(i)).collect()
    };
    let close = |got: Vec<f64>, want: [f64; 3]| {
        got.len() == 3 && got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-5)
    };
    let (starts, ends) = (read(start), read(end));
    assert!(close(starts.clone(), [0.0, 2.4, 4.8]), "{starts:?}");
    assert!(close(ends.clone(), [2.4, 4.8, 7.0]), "{ends:?}");
}
