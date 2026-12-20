//! `LineDashedNodeMaterial` against three's own dump of
//! `tools/dump-pages/line_dashed.html`, and `Line.computeLineDistances()` /
//! `LineSegments.computeLineDistances()`. No GPU: this reads the generated
//! WGSL and the geometry.
//!
//! The fixtures in `tests/fixtures/line_dashed/` are `node
//! tools/dump-webgpu.mjs line_dashed --html tools/dump-pages/line_dashed.html`'
//! modules at three 5f610f5, verbatim (TRS65, on the MBP): `zero` the program
//! of a material built at `dashOffset: 0` (the page's strip A and ring C),
//! `offset` the one built at `dashOffset: 0.15` (the segments B).
//!
//! Not a whole-file diff, for the reasons `tests/nodes_line2_world_units.rs`
//! gives (r187dev's `let nodeConstN` against the port's hoisted `nodeVarN`).
//! What is compared, with every temporary, uniform, varying and function
//! renumbered by first appearance:
//!
//! - the fragment `main` body in full: the colour, the `dashSize` / `gapSize`
//!   assignments, the `discard` past `dashSize` in each period, the output;
//! - the vertex `main`'s write of the scaled distance varying, and the
//!   vertex inputs (`lineDistance` among them);
//! - the offset term: the literal `0.0` for `dashOffset: 0`, as three's
//!   `MaterialNode` makes it, and a uniform otherwise.

use std::collections::HashMap;
use std::rc::Rc;

use three_rs::core::{BufferAttribute, BufferGeometry};
use three_rs::materials::{setup, MeshBasicNodeMaterial, SetupContext};
use three_rs::math::Color;
use three_rs::nodes::{NodeBuilder, NodeProgram};
use three_rs::objects::{Line, LineSegments};

const ZERO_VERTEX: &str = include_str!("fixtures/line_dashed/zero.vert.wgsl");
const ZERO_FRAGMENT: &str = include_str!("fixtures/line_dashed/zero.frag.wgsl");
const OFFSET_VERTEX: &str = include_str!("fixtures/line_dashed/offset.vert.wgsl");
const OFFSET_FRAGMENT: &str = include_str!("fixtures/line_dashed/offset.frag.wgsl");

fn geometry(points: Vec<f32>) -> Rc<BufferGeometry> {
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(points, 3));
    Rc::new(geometry)
}

/// The page's `new LineDashedNodeMaterial( { color, dashSize, gapSize,
/// scale, dashOffset } )` on a strip whose distances
/// `computeLineDistances()` gave.
fn program(dash_offset: f64) -> NodeProgram {
    let mut material = MeshBasicNodeMaterial::line_dashed(Color::from_hex(0xff8040));
    material.dash_size = 0.5;
    material.gap_size = 0.25;
    material.dash_offset = dash_offset;
    let line = Line::new(
        geometry(vec![
            -3.5, 1.6, 0.0, -1.1, 1.6, 0.0, 1.3, 1.6, 0.0, 3.5, 1.6, 0.0,
        ]),
        material.clone(),
    );
    Line::compute_line_distances(&line);
    let attributes = line
        .borrow()
        .payload
        .line()
        .expect("a line")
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
/// counter by first appearance, drop `let`, and drop blank lines.
fn canonical(lines: &[&str]) -> Vec<String> {
    let mut out = lines
        .iter()
        .map(|line| line.trim_end())
        .filter(|line| !line.trim().is_empty())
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

/// The vertex main's writes of a node varying: the scaled distance (the
/// clip-space write is left out, its `VERTEX_` sub-build name being one of
/// the divergences `tests/nodes_line2_world_units.rs` lists).
fn varying_writes(wgsl: &str) -> Vec<String> {
    let main = section(wgsl, "fn main(");
    let writes: Vec<&str> = main
        .iter()
        .copied()
        .filter(|line| line.trim_start().starts_with("varyings.nodeVarying"))
        .collect();
    canonical(&writes)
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
fn fragment_matches_three() {
    for (offset, three, what) in [
        (0.0, ZERO_FRAGMENT, "fragment main (dashOffset 0)"),
        (0.15, OFFSET_FRAGMENT, "fragment main (dashOffset 0.15)"),
    ] {
        let program = program(offset);
        assert_lines(
            canonical(&section(&program.fragment_wgsl, "fn main(")),
            canonical(&section(three, "fn main(")),
            what,
        );
    }
}

#[test]
fn vertex_varyings_and_inputs_match_three() {
    for (offset, three, what) in [
        (0.0, ZERO_VERTEX, "vertex varyings (dashOffset 0)"),
        (0.15, OFFSET_VERTEX, "vertex varyings (dashOffset 0.15)"),
    ] {
        let program = program(offset);
        let port = varying_writes(&program.vertex_wgsl);
        assert!(!port.is_empty(), "{}", program.vertex_wgsl);
        assert_lines(port, varying_writes(three), what);
        let three = signature(three);
        assert!(three.contains("lineDistance : f32"), "{three}");
        assert_eq!(signature(&program.vertex_wgsl), three, "{what}");
    }
}

/// three's `MaterialNode`: an offset of 0 is the literal, not a uniform.
#[test]
fn a_zero_offset_is_the_literal() {
    let adds_zero = |wgsl: &str| wgsl.contains(" + 0.0 )");
    assert!(adds_zero(ZERO_FRAGMENT));
    assert!(adds_zero(&program(0.0).fragment_wgsl));
    assert!(!adds_zero(OFFSET_FRAGMENT));
    assert!(!adds_zero(&program(0.15).fragment_wgsl));
}

fn distances(object: &three_rs::ObjectRef) -> Option<Vec<f64>> {
    let node = object.borrow();
    let attribute = node
        .payload
        .line()?
        .geometry
        .get_attribute("lineDistance")?;
    assert_eq!(attribute.item_size, 1);
    Some((0..attribute.count()).map(|i| attribute.get_x(i)).collect())
}

#[track_caller]
fn assert_close(got: Option<Vec<f64>>, want: &[f64]) {
    let got = got.expect("a lineDistance attribute");
    assert!(
        got.len() == want.len() && got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-5),
        "{got:?} != {want:?}"
    );
}

/// `Line.computeLineDistances()`: each vertex's distance from the first, run
/// on across the strip's joins.
#[test]
fn line_distances_run_on_across_the_joins() {
    let strip = Line::new(
        geometry(vec![
            -3.5, 0.0, 0.0, -1.1, 0.0, 0.0, 1.3, 0.0, 0.0, 1.3, 3.0, 4.0,
        ]),
        MeshBasicNodeMaterial::line_dashed(Color::from_hex(0xffffff)),
    );
    Line::compute_line_distances(&strip);
    assert_close(distances(&strip), &[0.0, 2.4, 4.8, 9.8]);
}

/// `LineSegments.computeLineDistances()`: pairs, each segment starting where
/// the last one ended; the space between segments is not counted.
#[test]
fn line_segments_distances_carry_on_from_the_last_end() {
    let pairs = LineSegments::new(
        geometry(vec![
            -3.5, 0.0, 0.0, -1.5, 0.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.5, 0.0, 0.0, 3.5, 0.0,
            0.0,
        ]),
        MeshBasicNodeMaterial::line_dashed(Color::from_hex(0xffffff)),
    );
    LineSegments::compute_line_distances(&pairs);
    assert_close(distances(&pairs), &[0.0, 2.0, 2.0, 4.0, 4.0, 6.0]);
}

/// As in three, an indexed geometry is not measured.
#[test]
fn an_indexed_line_is_left_alone() {
    let mut indexed = BufferGeometry::new();
    indexed.set_attribute(
        "position",
        BufferAttribute::new(vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0], 3),
    );
    indexed.set_index(&[0, 1, 1, 2]);
    let line = LineSegments::new(
        Rc::new(indexed),
        MeshBasicNodeMaterial::line_dashed(Color::from_hex(0xffffff)),
    );
    LineSegments::compute_line_distances(&line);
    assert!(distances(&line).is_none());
}

/// The material's defaults are `LineDashedMaterial`'s: scale 1, dashSize 3,
/// gapSize 1, dashOffset 0.
#[test]
fn defaults_are_line_dashed_materials() {
    let material = MeshBasicNodeMaterial::line_dashed(Color::from_hex(0x123456));
    assert_eq!(
        (
            material.dash_scale,
            material.dash_size,
            material.gap_size,
            material.dash_offset
        ),
        (1.0, 3.0, 1.0, 0.0)
    );
    assert!(material.unsupported_fields().is_empty());
}
