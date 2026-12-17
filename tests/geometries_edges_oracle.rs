//! `EdgesGeometry` against three.js' own, segment for segment and bit for bit.
//!
//! `tools/edges_geometry_reference.mjs` runs three's `EdgesGeometry` under
//! node over ten source geometries (indexed and not, segmented boxes, a
//! sphere at two thresholds, a cylinder, a torus knot, a flat plane, a strip
//! with a degenerate triangle, a shallow fold under the threshold and a
//! steep one over it, and a fin of three triangles on one edge, whose third
//! does not add the edge again after the second matched it);
//! `tests/fixtures/edges_geometry.json` is what it
//! wrote, inputs included. Each case here builds the source from those same
//! `f32`s and must give the same segments in the same order: the matched
//! pairs as the walk meets them, then the unmatched edges in the order they
//! were first seen.

use three_rs::core::{BufferAttribute, BufferGeometry};
use three_rs::geometries::edges_geometry;

fn fixture() -> serde_json::Value {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/edges_geometry.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("the edges fixture"))
        .expect("the edges fixture is JSON")
}

fn floats(value: &serde_json::Value) -> Vec<f32> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap() as f32)
        .collect()
}

#[test]
fn every_scenario_matches_three_s_edges() {
    let want = fixture();
    let scenarios = want.as_object().unwrap();
    assert_eq!(scenarios.len(), 10, "the fixture's scenarios");

    for (name, case) in scenarios {
        let mut source = BufferGeometry::new();
        source.set_attribute(
            "position",
            BufferAttribute::new(floats(&case["position"]), 3),
        );
        if let Some(index) = case["index"].as_array() {
            let index: Vec<u32> = index.iter().map(|i| i.as_u64().unwrap() as u32).collect();
            source.set_index(&index);
        }

        let threshold = case["thresholdAngle"].as_f64().unwrap();
        let edges = edges_geometry(&source, threshold);
        let got = edges.get_attribute("position").unwrap().array().clone();
        let expected = floats(&case["edges"]);

        assert_eq!(
            got.len(),
            expected.len(),
            "{name}: {} segments, three has {}",
            got.len() / 6,
            expected.len() / 6
        );
        for (i, (g, e)) in got.iter().zip(&expected).enumerate() {
            assert_eq!(
                g.to_bits(),
                e.to_bits(),
                "{name}: segment {} float {}: {g} vs three's {e}",
                i / 6,
                i % 6
            );
        }
    }
}
