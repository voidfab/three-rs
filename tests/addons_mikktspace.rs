//! `BufferGeometryUtils.computeMikkTSpaceTangents()` over three's MikkTSpace
//! (`examples/jsm/libs/mikktspace.module.js`), held to three's own output
//! under node, bit for bit (`tests/fixtures/mikktspace.json`, written by
//! `tools/mikktspace_reference.mjs`; TRS49, for the MaterialX page's
//! normal-mapped shader balls).

use three_rs::addons::buffer_geometry_utils::compute_mikk_tspace_tangents;
use three_rs::addons::mikktspace::MikkTSpaceError;
use three_rs::core::{BufferAttribute, BufferGeometry};
use three_rs::geometries::{box_geometry, sphere_geometry, torus_knot_geometry};

/// The tool's `crafted()`: a quad whose second triangle mirrors its uv, a
/// triangle with two coincident corners and one whose uv has no area.
fn crafted() -> BufferGeometry {
    let mut geometry = BufferGeometry::new();
    geometry.set_attribute(
        "position",
        BufferAttribute::new(
            vec![
                0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, //
                0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.25, //
                2.0, 0.0, 0.0, 2.0, 0.0, 0.0, 3.0, 1.0, 0.0, //
                0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 0.0, 1.0, 1.0,
            ],
            3,
        ),
    );
    geometry.set_attribute(
        "normal",
        BufferAttribute::new(
            vec![
                0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, //
                0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.2425356, 0.9701425, //
                0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, //
                0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0,
            ],
            3,
        ),
    );
    geometry.set_attribute(
        "uv",
        BufferAttribute::new(
            vec![
                0.0, 0.0, 1.0, 0.0, 1.0, 1.0, //
                0.0, 0.0, 1.0, 1.0, 1.0, 0.5, //
                0.0, 0.0, 0.0, 0.0, 1.0, 1.0, //
                0.5, 0.5, 0.5, 0.5, 0.5, 0.5,
            ],
            2,
        ),
    );
    geometry
}

#[test]
fn compute_mikk_tspace_tangents_matches_three_to_the_bit() {
    let fixture: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string("tests/fixtures/mikktspace.json").expect("fixture"),
    )
    .expect("json");
    for (name, mut geometry) in [
        ("sphere", sphere_geometry(1.0, 6, 4)),
        ("knot", torus_knot_geometry(1.0, 0.3, 8, 3, 2.0, 3.0)),
        ("box", box_geometry(1.0, 2.0, 3.0, 2, 1, 1)),
        ("crafted", crafted()),
    ] {
        compute_mikk_tspace_tangents(&mut geometry, true).expect(name);
        assert!(geometry.index.is_none(), "{name}: made non-indexed");
        let tangent = geometry
            .get_attribute("tangent")
            .expect("a tangent attribute");
        assert_eq!(tangent.item_size, 4, "{name}");
        let expected: Vec<f32> = fixture[name]
            .as_array()
            .expect(name)
            .iter()
            .map(|v| v.as_f64().unwrap() as f32)
            .collect();
        let actual = tangent.array().to_vec();
        assert_eq!(actual.len(), expected.len(), "{name}");
        let differ: Vec<String> = actual
            .iter()
            .zip(&expected)
            .enumerate()
            .filter(|(_, (a, e))| a.to_bits() != e.to_bits())
            .map(|(i, (a, e))| format!("[{i}] port {a} three {e}"))
            .collect();
        assert!(
            differ.is_empty(),
            "{name}: {} of {} differ: {}",
            differ.len(),
            actual.len(),
            differ
                .iter()
                .take(8)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
}

/// three throws without a `position`, a `normal` or a `uv`.
#[test]
fn compute_mikk_tspace_tangents_refuses_what_three_refuses() {
    let mut geometry = sphere_geometry(1.0, 6, 4);
    geometry.delete_attribute("uv");
    assert_eq!(
        compute_mikk_tspace_tangents(&mut geometry, true),
        Err(MikkTSpaceError::MissingAttributes)
    );
    assert!(!geometry.has_attribute("tangent"));
}
