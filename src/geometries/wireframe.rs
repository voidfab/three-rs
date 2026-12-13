//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/src/geometries/WireframeGeometry.js`: every triangle edge
//! of a geometry once, as `LineSegments` pairs.

use std::collections::HashSet;

use crate::core::{BufferAttribute, BufferGeometry, Group};

/// One endpoint as `isUniqueEdge()`'s template string sees it: `${x}` prints
/// `-0` as `0`, so the two zeros are one key.
fn key(x: f64, y: f64, z: f64) -> [u64; 3] {
    let bits = |v: f64| if v == 0.0 { 0 } else { v.to_bits() };
    [bits(x), bits(y), bits(z)]
}

/// `new WireframeGeometry( geometry )`: the edges of every triangle (each
/// group of an indexed geometry, else the whole index; every vertex triple of
/// a non-indexed one), an edge kept only the first time it or its reverse is
/// seen, as `position` pairs in that order.
pub fn wireframe_geometry(geometry: &BufferGeometry) -> BufferGeometry {
    let mut vertices: Vec<f32> = Vec::new();
    let mut edges: HashSet<[u64; 6]> = HashSet::new();
    let mut out = BufferGeometry::new();

    let Some(position) = geometry.get_attribute("position") else {
        out.set_attribute("position", BufferAttribute::new(vertices, 3));
        return out;
    };
    let point = |i: usize| (position.get_x(i), position.get_y(i), position.get_z(i));

    // `isUniqueEdge( start, end, edges )`
    let mut push = |start: (f64, f64, f64), end: (f64, f64, f64)| {
        let a = key(start.0, start.1, start.2);
        let b = key(end.0, end.1, end.2);
        let hash1 = [a[0], a[1], a[2], b[0], b[1], b[2]];
        let hash2 = [b[0], b[1], b[2], a[0], a[1], a[2]];
        if edges.contains(&hash1) || edges.contains(&hash2) {
            return;
        }
        edges.insert(hash1);
        edges.insert(hash2);
        vertices.extend_from_slice(&[
            start.0 as f32,
            start.1 as f32,
            start.2 as f32,
            end.0 as f32,
            end.1 as f32,
            end.2 as f32,
        ]);
    };

    if let Some(indices) = &geometry.index {
        // indexed BufferGeometry
        let groups = if geometry.groups.is_empty() {
            vec![Group {
                start: 0,
                count: indices.count(),
                material_index: 0,
            }]
        } else {
            geometry.groups.clone()
        };

        for group in &groups {
            let mut i = group.start;
            while i < group.start + group.count {
                for j in 0..3 {
                    let index1 = indices.get_x(i + j);
                    let index2 = indices.get_x(i + (j + 1) % 3);
                    push(point(index1), point(index2));
                }
                i += 3;
            }
        }
    } else {
        // non-indexed BufferGeometry: three edges per triangle, (0,1), (1,2), (2,0)
        for i in 0..position.count() / 3 {
            for j in 0..3 {
                let index1 = 3 * i + j;
                let index2 = 3 * i + (j + 1) % 3;
                push(point(index1), point(index2));
            }
        }
    }

    out.set_attribute("position", BufferAttribute::new(vertices, 3));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometries::{box_geometry_default, icosahedron_geometry};

    fn positions(geometry: &BufferGeometry) -> Vec<f64> {
        let position = geometry.get_attribute("position").unwrap();
        (0..position.count())
            .flat_map(|i| [position.get_x(i), position.get_y(i), position.get_z(i)])
            .collect()
    }

    /// An icosahedron of detail 1 has 80 faces and 120 edges, each shared by
    /// two faces and kept once.
    #[test]
    fn a_detail_one_icosahedron_has_one_hundred_and_twenty_edges() {
        let wireframe = wireframe_geometry(&icosahedron_geometry(20.0, 1));
        assert_eq!(wireframe.get_attribute("position").unwrap().count(), 240);
    }

    /// The indexed branch walks the box's six groups: 12 triangles' 36 edges,
    /// of which the 18 that close each face's two triangles and its four sides
    /// are unique on that face (the cube's edges are not shared across faces
    /// because each face has its own vertices with the same positions, and a
    /// position match is what counts: 12 cube edges + 6 diagonals).
    #[test]
    fn a_box_keeps_its_twelve_edges_and_six_diagonals() {
        let wireframe = wireframe_geometry(&box_geometry_default());
        assert_eq!(wireframe.get_attribute("position").unwrap().count(), 36);
    }

    /// The first edge of a non-indexed geometry is its first vertex to its
    /// second, in that order.
    #[test]
    fn the_first_edge_is_the_first_triangles_first_side() {
        let source = icosahedron_geometry(20.0, 1);
        let wireframe = wireframe_geometry(&source);
        let source = positions(&source);
        let out = positions(&wireframe);
        let f32s = |v: &[f64]| v.iter().map(|x| *x as f32 as f64).collect::<Vec<_>>();
        assert_eq!(f32s(&out[..6]), f32s(&source[..6]));
    }
}
