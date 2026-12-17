//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/src/geometries/EdgesGeometry.js`: the edges of a
//! geometry where its two faces meet at more than a threshold angle, plus
//! every edge only one face has, as `LineSegments` pairs.

use std::collections::hash_map::Entry;
use std::collections::HashMap;

use crate::core::{BufferAttribute, BufferGeometry};
use crate::math::{Triangle, Vector3};

/// One corner as the page's hash sees it: `Math.round( v * 1e4 )` per axis.
/// The template string prints the rounded integers, so `-0` and `0` are one
/// key, as they are here.
type VertexHash = [i64; 3];

/// `Math.round( x )`: the nearest integer, a half rounding up towards +∞
/// (`Math.round( -2.5 )` is `-2`, where Rust's `round()` gives `-3`).
fn js_round(x: f64) -> i64 {
    let floor = x.floor();
    let rounded = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    rounded as i64
}

fn push(v: &Vector3, vertices: &mut Vec<f32>) {
    vertices.extend_from_slice(&[v.x as f32, v.y as f32, v.z as f32]);
}

fn hash(v: &Vector3, precision: f64) -> VertexHash {
    [
        js_round(v.x * precision),
        js_round(v.y * precision),
        js_round(v.z * precision),
    ]
}

/// An edge the walk has seen once: its two corners' indices and the normal of
/// the face it came from.
struct EdgeData {
    index0: usize,
    index1: usize,
    normal: Vector3,
}

/// `new EdgesGeometry( geometry, thresholdAngle )` — `thresholdAngle` in
/// degrees (three's default is 1).
///
/// Every triangle (of the index, else every vertex triple) is hashed corner by
/// corner at four decimal places; a triangle with two equal corners is
/// skipped. Each of its edges either meets its reverse, seen before from the
/// neighbouring face — then it is kept when the two faces' normals are at
/// least `thresholdAngle` apart (`dot <= cos( thresholdAngle )`) and the pair
/// is spent — or is remembered with its face's normal. The edges no second
/// face claimed follow, in the order they were first seen: three walks the
/// object's keys, which are its insertion order here because no key is an
/// array index.
pub fn edges_geometry(geometry: &BufferGeometry, threshold_angle: f64) -> BufferGeometry {
    let mut out = BufferGeometry::new();
    let Some(position) = geometry.get_attribute("position") else {
        out.set_attribute("position", BufferAttribute::new(Vec::new(), 3));
        return out;
    };

    let precision_points = 4;
    let precision = 10f64.powi(precision_points);
    let threshold_dot = (std::f64::consts::PI / 180.0 * threshold_angle).cos();

    let index = geometry.index.as_ref();
    let index_count = index.map_or(position.count(), |index| index.count());
    let point = |i: usize| Vector3::new(position.get_x(i), position.get_y(i), position.get_z(i));

    // `edgeData`, in insertion order: a spent pair stays as `None`.
    let mut order: Vec<Option<EdgeData>> = Vec::new();
    let mut slots: HashMap<[VertexHash; 2], usize> = HashMap::new();
    let mut vertices: Vec<f32> = Vec::new();

    let mut i = 0;
    while i < index_count {
        let index_arr = match index {
            Some(index) => [index.get_x(i), index.get_x(i + 1), index.get_x(i + 2)],
            None => [i, i + 1, i + 2],
        };
        let triangle = Triangle {
            a: point(index_arr[0]),
            b: point(index_arr[1]),
            c: point(index_arr[2]),
        };
        i += 3;
        let normal = triangle.get_normal();
        let corners = [&triangle.a, &triangle.b, &triangle.c];

        // create hashes for the edge from the vertices
        let hashes = corners.map(|v| hash(v, precision));

        // skip degenerate triangles
        if hashes[0] == hashes[1] || hashes[1] == hashes[2] || hashes[2] == hashes[0] {
            continue;
        }

        // iterate over every edge
        for j in 0..3 {
            // get the first and next vertex making up the edge
            let j_next = (j + 1) % 3;
            let key = [hashes[j], hashes[j_next]];
            let reverse = [hashes[j_next], hashes[j]];

            let sibling = slots
                .get(&reverse)
                .copied()
                .filter(|&slot| order[slot].is_some());
            if let Some(slot) = sibling {
                // if we found a sibling edge add it into the vertex array if
                // it meets the angle threshold and delete the edge from the map.
                let sibling_normal = order[slot].as_ref().map(|edge| edge.normal);
                if sibling_normal.is_some_and(|n| normal.dot(&n) <= threshold_dot) {
                    push(corners[j], &mut vertices);
                    push(corners[j_next], &mut vertices);
                }
                order[slot] = None;
            } else if let Entry::Vacant(slot) = slots.entry(key) {
                // if we've already got an edge here then skip adding a new one
                // (one matched earlier too: three sets it to null and keeps its key)
                slot.insert(order.len());
                order.push(Some(EdgeData {
                    index0: index_arr[j],
                    index1: index_arr[j_next],
                    normal,
                }));
            }
        }
    }

    // iterate over all remaining, unmatched edges and add them to the vertex array
    for edge in order.iter().flatten() {
        push(&point(edge.index0), &mut vertices);
        push(&point(edge.index1), &mut vertices);
    }

    out.set_attribute("position", BufferAttribute::new(vertices, 3));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometries::box_geometry_default;

    /// `Math.round` rounds a half towards +∞.
    #[test]
    fn js_round_takes_a_half_up() {
        assert_eq!(js_round(2.5), 3);
        assert_eq!(js_round(-2.5), -2);
        assert_eq!(js_round(-2.6), -3);
        assert_eq!(js_round(-0.4), 0);
    }

    /// A box's faces meet at right angles: its twelve edges, and none of the
    /// six face diagonals, whose two triangles are coplanar.
    #[test]
    fn a_box_keeps_its_twelve_edges() {
        let edges = edges_geometry(&box_geometry_default(), 1.0);
        assert_eq!(edges.get_attribute("position").unwrap().count(), 24);
    }
}
