//! Port of `three.js/examples/jsm/geometries/LoftGeometry.js`.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! A surface skinned (lofted) through a list of cross sections, each a list
//! of points in 3D with the same count: the general case of `LatheGeometry`
//! (a fixed profile revolved) and `TubeGeometry` (a circle swept along a
//! path). The sections may change shape, size, place and orientation from one
//! to the next.
//!
//! Sections wind around the loft so the face normals point outwards when
//! each section runs counterclockwise seen from the loft's end looking back
//! to its start; reverse each section's points if the surface is inside out.
//!
//! The uvs follow arc length: `u` along the loft (the mean distance between
//! consecutive sections' points), `v` around each section. A closed section
//! repeats its first point so the surface wraps with continuous uvs, and the
//! two seam vertices' computed normals are averaged so the seam shades
//! smoothly. Caps are flat: their own vertices (not shared with the wall), a
//! Newell normal pointing away from the neighbouring section, the section
//! projected onto that plane and triangulated with `ShapeUtils`, uvs from the
//! projection's bounding box.
//!
//! Three's `LoftGeometry` keeps its arguments in `geometry.parameters`; the
//! port returns [`LoftGeometry`], the built `BufferGeometry` beside those
//! parameters.

use crate::core::{BufferAttribute, BufferGeometry};
use crate::extras::shape_utils;
use crate::math::{Vector2, Vector3};

/// `LoftGeometry`'s `options`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoftOptions {
    /// `closed`: each section is a closed ring (a fuselage) rather than an
    /// open strip (a ribbon). Three's default is `true`.
    pub closed: bool,
    /// `capStart`: close the first section with a cap. Default `false`.
    pub cap_start: bool,
    /// `capEnd`: close the last section with a cap. Default `false`.
    pub cap_end: bool,
}

impl Default for LoftOptions {
    fn default() -> Self {
        Self {
            closed: true,
            cap_start: false,
            cap_end: false,
        }
    }
}

/// A built loft: three's `LoftGeometry`, a `BufferGeometry` whose
/// `parameters` hold what it was built from.
#[derive(Clone, Debug)]
pub struct LoftGeometry {
    /// The surface.
    pub geometry: BufferGeometry,
    /// `geometry.parameters.sections`.
    pub sections: Vec<Vec<Vector3>>,
    /// `geometry.parameters.closed`, `.capStart`, `.capEnd`.
    pub options: LoftOptions,
}

impl LoftGeometry {
    /// `geometry.type`.
    pub const TYPE: &'static str = "LoftGeometry";
}

/// `new LoftGeometry( sections, options )`.
///
/// Like three, fewer than two sections, or sections of differing lengths,
/// print an error (three's `console.error`, with its text) and give an empty
/// geometry.
pub fn loft_geometry(sections: &[Vec<Vector3>], options: LoftOptions) -> LoftGeometry {
    let built = build(sections, options);
    LoftGeometry {
        geometry: built,
        sections: sections.to_vec(),
        options,
    }
}

fn build(sections: &[Vec<Vector3>], options: LoftOptions) -> BufferGeometry {
    let LoftOptions {
        closed,
        cap_start,
        cap_end,
    } = options;

    let rows = sections.len();

    if rows < 2 {
        eprintln!("THREE.LoftGeometry: At least two sections are required.");
        return BufferGeometry::new();
    }

    let columns = sections[0].len();

    for section in &sections[1..] {
        if section.len() != columns {
            eprintln!("THREE.LoftGeometry: All sections must have the same number of points.");
            return BufferGeometry::new();
        }
    }

    // closed sections repeat their first point so the surface can wrap
    // around with continuous uvs

    let points_per_row = if closed { columns + 1 } else { columns };

    // buffers

    let mut indices: Vec<u32> = Vec::new();
    let mut vertices: Vec<f32> = Vec::new();
    let mut uvs: Vec<f32> = Vec::new();

    // uvs follow arc length so uneven sections and points map evenly

    let mut row_u = vec![0.0_f64];

    for i in 1..rows {
        let mut distance = 0.0;

        // every section has `columns` points (checked above)
        for (point, previous) in sections[i].iter().zip(&sections[i - 1]) {
            distance += point.distance_to(previous);
        }

        row_u.push(row_u[i - 1] + distance / columns as f64);
    }

    let total_u = row_u[rows - 1];

    // generate vertices and uvs

    for (i, section) in sections.iter().enumerate() {
        // distance around the section

        let mut col_v = vec![0.0_f64];

        for j in 1..points_per_row {
            col_v
                .push(col_v[j - 1] + section[j % columns].distance_to(&section[(j - 1) % columns]));
        }

        let total_v = col_v[points_per_row - 1];

        for (j, v) in col_v.iter().enumerate() {
            let point = section[j % columns];

            vertices.push(point.x as f32);
            vertices.push(point.y as f32);
            vertices.push(point.z as f32);
            uvs.push(if total_u > 0.0 {
                (row_u[i] / total_u) as f32
            } else {
                (i as f64 / (rows - 1) as f64) as f32
            });
            uvs.push(if total_v > 0.0 {
                (v / total_v) as f32
            } else {
                (j as f64 / (points_per_row - 1) as f64) as f32
            });
        }
    }

    // generate indices

    for i in 0..rows - 1 {
        for j in 0..points_per_row.saturating_sub(1) {
            let a = (i * points_per_row + j) as u32;
            let b = (i * points_per_row + j + 1) as u32;
            let c = ((i + 1) * points_per_row + j + 1) as u32;
            let d = ((i + 1) * points_per_row + j) as u32;

            // faces one and two

            indices.extend_from_slice(&[a, b, d]);
            indices.extend_from_slice(&[b, c, d]);
        }
    }

    // generate caps

    if cap_start {
        generate_cap(sections, 0, &mut vertices, &mut uvs, &mut indices);
    }
    if cap_end {
        generate_cap(sections, rows - 1, &mut vertices, &mut uvs, &mut indices);
    }

    // build geometry

    let mut geometry = BufferGeometry::new();
    geometry.set_index(&indices);
    geometry.set_attribute("position", BufferAttribute::new(vertices, 3));
    geometry.set_attribute("uv", BufferAttribute::new(uvs, 2));
    geometry.compute_vertex_normals();

    // the seam vertices of closed sections are duplicated so their computed
    // normals must be averaged to achieve smooth shading across the seam

    if closed {
        let normals = geometry
            .get_attribute_mut("normal")
            .expect("three-rs: computeVertexNormals() made one");

        for i in 0..rows {
            let a = i * points_per_row;
            let b = i * points_per_row + (points_per_row - 1);

            let mut vector = Vector3::new(
                normals.get_x(a) + normals.get_x(b),
                normals.get_y(a) + normals.get_y(b),
                normals.get_z(a) + normals.get_z(b),
            );
            vector.normalize();

            normals.set_xyz(a, vector.x, vector.y, vector.z);
            normals.set_xyz(b, vector.x, vector.y, vector.z);
        }
    }

    geometry
}

/// `generateCap( sectionIndex )`.
fn generate_cap(
    sections: &[Vec<Vector3>],
    section_index: usize,
    vertices: &mut Vec<f32>,
    uvs: &mut Vec<f32>,
    indices: &mut Vec<u32>,
) {
    let rows = sections.len();
    let columns = sections[0].len();
    let section = &sections[section_index];

    // compute the centroid of the section and the normal of its plane
    // via Newell's method

    let mut centroid = Vector3::ZERO;
    let mut normal = Vector3::ZERO;

    for i in 0..columns {
        let p = section[i];
        let q = section[(i + 1) % columns];

        centroid.add(&p);

        normal.x += (p.y - q.y) * (p.z + q.z);
        normal.y += (p.z - q.z) * (p.x + q.x);
        normal.z += (p.x - q.x) * (p.y + q.y);
    }

    centroid.divide_scalar(columns as f64);
    normal.normalize();

    // make sure the cap faces away from the rest of the surface

    let neighbor = &sections[if section_index == 0 { 1 } else { rows - 2 }];

    let mut vector = Vector3::ZERO;

    for point in neighbor.iter().take(columns) {
        vector.add(point);
    }

    vector.divide_scalar(columns as f64);
    vector.sub(&centroid);

    if normal.dot(&vector) > 0.0 {
        normal.negate();
    }

    // project the section onto the cap plane

    let mut tangent = Vector3::new(1.0, 0.0, 0.0);

    if normal.x.abs() > 0.9 {
        tangent = Vector3::new(0.0, 1.0, 0.0);
    }

    let mut bitangent = Vector3::ZERO;
    bitangent.cross_vectors(&normal, &tangent);
    bitangent.normalize();
    tangent.cross_vectors(&bitangent, &normal);

    let mut contour: Vec<Vector2> = Vec::with_capacity(columns);
    let mut points: Vec<Vector3> = section.clone();

    for point in points.iter().take(columns) {
        vector.sub_vectors(point, &centroid);
        contour.push(Vector2::new(vector.dot(&tangent), vector.dot(&bitangent)));
    }

    // triangulateShape() expects contours in counterclockwise order

    if shape_utils::is_clock_wise(&contour) {
        contour.reverse();
        points.reverse();
    }

    // Three hands `triangulateShape()` the contour itself, which drops a last
    // point equal to the first; the loop below then reads past the shortened
    // array. A copy keeps every point here, which differs from three only for
    // a section whose last point repeats its first.
    let faces = shape_utils::triangulate_shape(&mut contour.clone(), &mut []);

    // compute the bounding box of the contour for uv generation

    let mut min = Vector2::new(f64::INFINITY, f64::INFINITY);
    let mut max = Vector2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);

    for point in contour.iter().take(columns) {
        min.min(point);
        max.max(point);
    }

    let width = (max.x - min.x).max(f64::EPSILON);
    let height = (max.y - min.y).max(f64::EPSILON);

    // generate vertices, uvs and indices; cap vertices are not shared
    // with the wall so the cap is flat shaded with a hard edge

    let index_offset = (vertices.len() / 3) as u32;

    for (point, projected) in points.iter().zip(&contour).take(columns) {
        vertices.push(point.x as f32);
        vertices.push(point.y as f32);
        vertices.push(point.z as f32);
        uvs.push(((projected.x - min.x) / width) as f32);
        uvs.push(((projected.y - min.y) / height) as f32);
    }

    for face in faces {
        indices.push(index_offset + face[0] as u32);
        indices.push(index_offset + face[1] as u32);
        indices.push(index_offset + face[2] as u32);
    }
}
