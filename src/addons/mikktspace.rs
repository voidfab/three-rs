//! MikkTSpace tangents: a port of `three.js/examples/jsm/libs/mikktspace.module.js`
//! (r187, 5f610f5), three's JavaScript port of Morten S. Mikkelsen's MikkTSpace
//! reference implementation (mmikk/MikkTSpace 3e895b4).
//!
//! The reference's notice, as three's file carries it (zlib; also in
//! `THIRD_PARTY_NOTICES.md`, "MikkTSpace"):
//!
//! ```text
//! Copyright (C) 2011 by Morten S. Mikkelsen
//!
//! This software is provided 'as-is', without any express or implied
//! warranty. In no event will the authors be held liable for any damages
//! arising from the use of this software.
//!
//! Permission is granted to anyone to use this software for any purpose,
//! including commercial applications, and to alter it and redistribute it
//! freely, subject to the following restrictions:
//!
//! 1. The origin of this software must not be misrepresented; you must not
//!    claim that you wrote the original software. If you use this software
//!    in a product, an acknowledgment in the product documentation would be
//!    appreciated but is not required.
//! 2. Altered source versions must be plainly marked as such, and must not be
//!    misrepresented as being the original software.
//! 3. This notice may not be removed or altered from any source distribution.
//! ```
//!
//! **This is an altered source version**: three's JavaScript specialisation
//! (unindexed triangles, the default 180-degree threshold, tangent and sign
//! output, hash tables in place of the reference's sorting) ported to Rust
//! for three-rs, TRS49.
//!
//! Every step is three's, in three's order. three rounds each step to float32
//! with `Math.fround` to keep the reference's C arithmetic; the port computes
//! in `f32`, whose `+ - * / sqrt` are the same correctly rounded results. The
//! one transcendental, the corner angle, is `acos` in `f64` rounded to `f32`,
//! as three's `Math.acos` stored into a `Float32Array` is.
//!
//! [`generate_tangents`] is `generateTangents( position, normal, texcoord )`;
//! `BufferGeometryUtils.computeMikkTSpaceTangents()` is
//! [`compute_mikk_tspace_tangents`](super::buffer_geometry_utils::compute_mikk_tspace_tangents).

/// `FLOAT_MIN`, the reference's `FLT_MIN` zero test.
const FLOAT_MIN: f32 = f32::MIN_POSITIVE;

const GROUP_WITH_ANY: u8 = 4;
const ORIENTATION_PRESERVING: u8 = 8;

/// Why [`generate_tangents`] refused its input (three throws).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MikkTSpaceError {
    /// "Expected matching unindexed triangle attributes.": `position` is not
    /// whole triangles, or `normal` / `texcoord` hold another vertex count.
    Mismatched,
    /// `computeMikkTSpaceTangents()`'s 'Tangents require "position",
    /// "normal", and "uv" attributes.'
    MissingAttributes,
}

impl std::fmt::Display for MikkTSpaceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Mismatched => {
                f.write_str("THREE.MikkTSpace: Expected matching unindexed triangle attributes.")
            }
            Self::MissingAttributes => f.write_str(
                "THREE.BufferGeometryUtils: Tangents require \"position\", \"normal\", and \"uv\" attributes.",
            ),
        }
    }
}

impl std::error::Error for MikkTSpaceError {}

fn dot(ax: f32, ay: f32, az: f32, bx: f32, by: f32, bz: f32) -> f32 {
    ax * bx + ay * by + az * bz
}

fn vector_length(x: f32, y: f32, z: f32) -> f32 {
    dot(x, y, z, x, y, z).sqrt()
}

fn is_non_zero(x: f32, y: f32, z: f32) -> bool {
    x.abs() > FLOAT_MIN || y.abs() > FLOAT_MIN || z.abs() > FLOAT_MIN
}

/// `projectAndNormalize( target, offset, x, y, z, nx, ny, nz )`: `v` less its
/// part along `n`, normalised unless it is zero.
#[allow(clippy::too_many_arguments)]
fn project_and_normalize(
    target: &mut [f32],
    offset: usize,
    x: f32,
    y: f32,
    z: f32,
    nx: f32,
    ny: f32,
    nz: f32,
) {
    let d = dot(x, y, z, nx, ny, nz);
    let (mut x, mut y, mut z) = (x - d * nx, y - d * ny, z - d * nz);
    if is_non_zero(x, y, z) {
        let s = 1.0 / vector_length(x, y, z);
        x *= s;
        y *= s;
        z *= s;
    }
    target[offset] = x;
    target[offset + 1] = y;
    target[offset + 2] = z;
}

/// `getHashTableSize( vertexCount )`.
fn hash_table_size(count: usize) -> usize {
    let mut n = 16;
    while n < count * 2 {
        n *= 2;
    }
    n
}

/// A component's bits for the hash, with `-0` hashed as `+0` ("equality in
/// the reference treats positive and negative zero alike").
fn bits(v: f32) -> u32 {
    if v == 0.0 {
        0
    } else {
        v.to_bits()
    }
}

/// `weldVertices( position, normal, texcoord, vertexCount )`: each vertex's
/// first earlier vertex with the same position, normal and uv (itself if
/// none), compared by `===` as three does, so a `NaN` welds to nothing.
fn weld_vertices(position: &[f32], normal: &[f32], texcoord: &[f32], count: usize) -> Vec<usize> {
    let mut table = vec![0usize; hash_table_size(count)];
    let mask = table.len() - 1;
    let mut result = vec![0usize; count];
    for (v, welded) in result.iter_mut().enumerate() {
        let (p, t) = (v * 3, v * 2);
        let mut hash: u32 = 2_166_136_261;
        for c in 0..3 {
            hash = (hash ^ bits(position[p + c])).wrapping_mul(16_777_619);
            hash = (hash ^ bits(normal[p + c])).wrapping_mul(16_777_619);
        }
        for c in 0..2 {
            hash = (hash ^ bits(texcoord[t + c])).wrapping_mul(16_777_619);
        }
        hash ^= hash >> 16;
        let mut slot = hash as usize & mask;
        while table[slot] != 0 {
            let r = table[slot] - 1;
            let (q, u) = (r * 3, r * 2);
            if position[p..p + 3] == position[q..q + 3]
                && normal[p..p + 3] == normal[q..q + 3]
                && texcoord[t..t + 2] == texcoord[u..u + 2]
            {
                break;
            }
            slot = (slot + 1) & mask;
        }
        if table[slot] == 0 {
            table[slot] = v + 1;
        }
        *welded = table[slot] - 1;
    }
    result
}

/// `generateTangents( position, normal, texcoord )`: MikkTSpace tangents for
/// unindexed triangles at the default 180-degree angular threshold, four
/// components per vertex (xyz and the handedness, `1` or `-1`). Normals are
/// expected normalised and every component finite. The inputs are not
/// modified.
pub fn generate_tangents(
    position: &[f32],
    normal: &[f32],
    texcoord: &[f32],
) -> Result<Vec<f32>, MikkTSpaceError> {
    let vertex_count = position.len() / 3;
    if !position.len().is_multiple_of(9)
        || normal.len() != position.len()
        || texcoord.len() != vertex_count * 2
    {
        return Err(MikkTSpaceError::Mismatched);
    }
    let mut output = [1.0f32, 0.0, 0.0, -1.0].repeat(vertex_count);
    if vertex_count == 0 {
        return Ok(output);
    }

    let welded = weld_vertices(position, normal, texcoord, vertex_count);
    let triangle_count = vertex_count / 3;
    let mut triangle_vertices = vec![0usize; vertex_count];
    let mut original_triangles = vec![0usize; triangle_count];

    // "Remove triangles with coincident positions, preserving the order of
    // surviving triangles. Their tangents are copied from surviving vertices
    // after all connected groups have been evaluated."
    let mut degenerate = vec![false; triangle_count];
    let mut active = 0;
    for (f, degenerate) in degenerate.iter_mut().enumerate() {
        let (a, b, c) = (f * 9, f * 9 + 3, f * 9 + 6);
        let same = |i: usize, j: usize| position[i..i + 3] == position[j..j + 3];
        if same(a, b) || same(a, c) || same(b, c) {
            *degenerate = true;
            continue;
        }
        original_triangles[active] = f;
        triangle_vertices[active * 3..active * 3 + 3].copy_from_slice(&welded[f * 3..f * 3 + 3]);
        active += 1;
    }

    let corner_count = active * 3;
    let mut flags = vec![0u8; active];
    let derivatives = face_derivatives(&triangle_vertices, active, position, texcoord, &mut flags);
    let neighbors = build_neighbors(&triangle_vertices, corner_count);
    generate_tangent_spaces(
        &triangle_vertices,
        &original_triangles,
        &mut flags,
        &derivatives,
        &neighbors,
        position,
        normal,
        &mut output,
        corner_count,
    );

    if active != triangle_count {
        // "Match the reference's first surviving corner with identical
        // attributes."
        let mut first = vec![None; vertex_count];
        for (c, &vertex) in triangle_vertices[..corner_count].iter().enumerate() {
            let slot = &mut first[vertex];
            if slot.is_none() {
                *slot = Some((original_triangles[c / 3] * 3 + c % 3) * 4);
            }
        }
        for f in (0..triangle_count).filter(|&f| degenerate[f]) {
            for c in 0..3 {
                let v = f * 3 + c;
                if let Some(src) = first[welded[v]] {
                    let dst = v * 4;
                    output.copy_within(src..src + 4, dst);
                }
            }
        }
    }
    Ok(output)
}

/// `computeFaceDerivatives( … )`: each surviving triangle's unit position
/// derivatives along u and v (signed by its uv orientation), six floats a
/// face, and its flags.
fn face_derivatives(
    triangle_vertices: &[usize],
    active: usize,
    position: &[f32],
    texcoord: &[f32],
    flags: &mut [u8],
) -> Vec<f32> {
    let mut out = vec![0.0f32; active * 6];
    for (f, flag) in flags.iter_mut().enumerate().take(active) {
        let (a, b, c) = (
            triangle_vertices[f * 3],
            triangle_vertices[f * 3 + 1],
            triangle_vertices[f * 3 + 2],
        );
        let x1 = texcoord[b * 2] - texcoord[a * 2];
        let y1 = texcoord[b * 2 + 1] - texcoord[a * 2 + 1];
        let x2 = texcoord[c * 2] - texcoord[a * 2];
        let y2 = texcoord[c * 2 + 1] - texcoord[a * 2 + 1];
        let dx1 = position[b * 3] - position[a * 3];
        let dy1 = position[b * 3 + 1] - position[a * 3 + 1];
        let dz1 = position[b * 3 + 2] - position[a * 3 + 2];
        let dx2 = position[c * 3] - position[a * 3];
        let dy2 = position[c * 3 + 1] - position[a * 3 + 1];
        let dz2 = position[c * 3 + 2] - position[a * 3 + 2];
        let area = x1 * y2 - y1 * x2;
        *flag = GROUP_WITH_ANY
            | if area > 0.0 {
                ORIENTATION_PRESERVING
            } else {
                0
            };
        // `! ( Math.abs( area ) > FLOAT_MIN )`, which a NaN area also takes.
        if area.abs() <= FLOAT_MIN || area.is_nan() {
            continue;
        }
        let sx = y2 * dx1 - y1 * dx2;
        let sy = y2 * dy1 - y1 * dy2;
        let sz = y2 * dz1 - y1 * dz2;
        let tx = -x2 * dx1 + x1 * dx2;
        let ty = -x2 * dy1 + x1 * dy2;
        let tz = -x2 * dz1 + x1 * dz2;
        let sl = vector_length(sx, sy, sz);
        let tl = vector_length(tx, ty, tz);
        let sign: f32 = if area > 0.0 { 1.0 } else { -1.0 };
        let d = f * 6;
        if sl.abs() > FLOAT_MIN {
            let scale = sign / sl;
            out[d] = sx * scale;
            out[d + 1] = sy * scale;
            out[d + 2] = sz * scale;
        }
        if tl.abs() > FLOAT_MIN {
            let scale = sign / tl;
            out[d + 3] = tx * scale;
            out[d + 4] = ty * scale;
            out[d + 5] = tz * scale;
        }
        if (sl / area.abs()).abs() > FLOAT_MIN && (tl / area.abs()).abs() > FLOAT_MIN {
            *flag &= !GROUP_WITH_ANY;
        }
    }
    out
}

/// `buildNeighbors( triangleVertices, cornerCount )`: for each corner's edge
/// (the corner to the next one), the face across it, or `None`. Edges are
/// matched in ascending order, each to the first unmatched later edge that
/// runs the other way, as three's bucket chains do.
fn build_neighbors(triangle_vertices: &[usize], corner_count: usize) -> Vec<Option<usize>> {
    let end = |e: usize| e - e % 3 + (e + 1) % 3;
    // `next[ e ]`: the next edge after `e` over the same pair of vertices.
    let mut next = vec![None; corner_count];
    let mut heads: std::collections::HashMap<(usize, usize), usize> =
        std::collections::HashMap::with_capacity(corner_count);
    for e in (0..corner_count).rev() {
        let (a, b) = (triangle_vertices[e], triangle_vertices[end(e)]);
        let key = (a.min(b), a.max(b));
        next[e] = heads.insert(key, e);
    }
    let mut neighbors = vec![None; corner_count];
    for e in 0..corner_count {
        if neighbors[e].is_some() {
            continue;
        }
        let base = e - e % 3;
        let (a, b) = (triangle_vertices[e], triangle_vertices[end(e)]);
        let mut other = next[e];
        while let Some(o) = other {
            if neighbors[o].is_none() && a == triangle_vertices[end(o)] && b == triangle_vertices[o]
            {
                neighbors[e] = Some(o / 3);
                neighbors[o] = Some(base / 3);
                break;
            }
            other = next[o];
        }
    }
    neighbors
}

/// `generateTangentSpaces( … )`: one connected orientation group at a time,
/// each split into angular subgroups, each subgroup's tangent the
/// angle-weighted sum of its corners' projected derivatives.
#[allow(clippy::too_many_arguments)]
fn generate_tangent_spaces(
    triangle_vertices: &[usize],
    original_triangles: &[usize],
    flags: &mut [u8],
    derivatives: &[f32],
    neighbors: &[Option<usize>],
    position: &[f32],
    normal: &[f32],
    output: &mut [f32],
    corner_count: usize,
) {
    let mut assigned = vec![false; corner_count];
    let mut stack: Vec<usize> = Vec::with_capacity(corner_count / 3 + 1);
    let mut members: Vec<usize> = Vec::with_capacity(corner_count / 3);
    let mut projected: Vec<f32> = Vec::new();
    let mut angles: Vec<f32> = Vec::new();
    let mut subgroup: Vec<usize> = Vec::new();
    let mut previous_subgroup: Vec<usize> = Vec::new();
    let mut edges = [0.0f32; 6];

    for seed in 0..corner_count {
        let seed_triangle = seed / 3;
        if assigned[seed] || flags[seed_triangle] & GROUP_WITH_ANY != 0 {
            continue;
        }
        let representative = triangle_vertices[seed];
        let orientation = flags[seed_triangle] & ORIENTATION_PRESERVING;
        members.clear();
        stack.clear();
        stack.push(seed_triangle);
        while let Some(f) = stack.pop() {
            let base = f * 3;
            let c = if triangle_vertices[base] == representative {
                0
            } else if triangle_vertices[base + 1] == representative {
                1
            } else {
                2
            };
            let corner = base + c;
            if assigned[corner] {
                continue;
            }
            // "The first group reaching a UV-degenerate triangle fixes its
            // orientation."
            if flags[f] & GROUP_WITH_ANY != 0
                && !assigned[base]
                && !assigned[base + 1]
                && !assigned[base + 2]
            {
                flags[f] = (flags[f] & !ORIENTATION_PRESERVING) | orientation;
            }
            if flags[f] & ORIENTATION_PRESERVING != orientation {
                continue;
            }
            assigned[corner] = true;
            members.push(corner);
            let left = neighbors[corner];
            let right = neighbors[base + (c + 2) % 3];
            if let Some(right) = right {
                stack.push(right);
            }
            if let Some(left) = left {
                stack.push(left);
            }
        }

        // "Evaluation accumulates in ascending face order, as in the
        // reference C."
        members.sort_unstable();
        let size = members.len();
        projected.clear();
        projected.resize(size * 6, 0.0);
        angles.clear();
        angles.resize(size, 0.0);

        let n = representative * 3;
        let (nx, ny, nz) = (normal[n], normal[n + 1], normal[n + 2]);
        for (i, &corner) in members.iter().enumerate() {
            let f = corner / 3;
            let (d, p) = (f * 6, i * 6);
            project_and_normalize(
                &mut projected,
                p,
                derivatives[d],
                derivatives[d + 1],
                derivatives[d + 2],
                nx,
                ny,
                nz,
            );
            project_and_normalize(
                &mut projected,
                p + 3,
                derivatives[d + 3],
                derivatives[d + 4],
                derivatives[d + 5],
                nx,
                ny,
                nz,
            );
            if flags[f] & GROUP_WITH_ANY != 0 {
                angles[i] = 0.0;
                continue;
            }
            let c = corner % 3;
            let base = corner - c;
            let prev = triangle_vertices[base + (c + 2) % 3] * 3;
            let after = triangle_vertices[base + (c + 1) % 3] * 3;
            project_and_normalize(
                &mut edges,
                0,
                position[prev] - position[n],
                position[prev + 1] - position[n + 1],
                position[prev + 2] - position[n + 2],
                nx,
                ny,
                nz,
            );
            project_and_normalize(
                &mut edges,
                3,
                position[after] - position[n],
                position[after + 1] - position[n + 1],
                position[after + 2] - position[n + 2],
                nx,
                ny,
                nz,
            );
            let cosine = dot(edges[0], edges[1], edges[2], edges[3], edges[4], edges[5]);
            // `Math.acos( Math.max( - 1, Math.min( 1, cosine ) ) )`, stored
            // into a `Float32Array`.
            angles[i] = f64::from(cosine).clamp(-1.0, 1.0).acos() as f32;
        }

        // "At the default threshold, a group only splits for opposite
        // projected derivatives. Reuse the previous subgroup's result when
        // its members match, so the usual unsplit group is evaluated only
        // once."
        previous_subgroup.clear();
        let mut evaluated = false;
        let (mut tangent_x, mut tangent_y, mut tangent_z) = (0.0f32, 0.0f32, 0.0f32);
        for (i, &corner) in members.iter().enumerate() {
            let f = corner / 3;
            let p = i * 6;
            subgroup.clear();
            for (j, &other) in members.iter().enumerate() {
                let t = other / 3;
                let q = j * 6;
                if i == j
                    || (flags[f] | flags[t]) & GROUP_WITH_ANY != 0
                    || (dot(
                        projected[p],
                        projected[p + 1],
                        projected[p + 2],
                        projected[q],
                        projected[q + 1],
                        projected[q + 2],
                    ) > -1.0
                        && dot(
                            projected[p + 3],
                            projected[p + 4],
                            projected[p + 5],
                            projected[q + 3],
                            projected[q + 4],
                            projected[q + 5],
                        ) > -1.0)
                {
                    subgroup.push(j);
                }
            }
            if !evaluated || subgroup != previous_subgroup {
                let (mut x, mut y, mut z) = (0.0f32, 0.0f32, 0.0f32);
                for &index in &subgroup {
                    // "Degenerate derivatives do not contribute, even if they
                    // contain NaNs."
                    if flags[members[index] / 3] & GROUP_WITH_ANY != 0 {
                        continue;
                    }
                    let q = index * 6;
                    let a = angles[index];
                    x += a * projected[q];
                    y += a * projected[q + 1];
                    z += a * projected[q + 2];
                }
                if is_non_zero(x, y, z) {
                    let s = 1.0 / vector_length(x, y, z);
                    x *= s;
                    y *= s;
                    z *= s;
                }
                evaluated = true;
                std::mem::swap(&mut previous_subgroup, &mut subgroup);
                tangent_x = x;
                tangent_y = y;
                tangent_z = z;
            }
            let dst = (original_triangles[f] * 3 + corner % 3) * 4;
            output[dst] = tangent_x;
            output[dst + 1] = tangent_y;
            output[dst + 2] = tangent_z;
            output[dst + 3] = if orientation != 0 { 1.0 } else { -1.0 };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One quad as two triangles in the xy plane, uv = xy: the tangent is
    /// +x everywhere, right-handed.
    #[test]
    fn a_flat_quad_has_the_u_axis_for_its_tangent() {
        let position = [
            0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, //
            0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0,
        ];
        let normal = [0.0, 0.0, 1.0].repeat(6);
        let uv = [0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0];
        let out = generate_tangents(&position, &normal, &uv).unwrap();
        for v in 0..6 {
            let t = &out[v * 4..v * 4 + 4];
            let want = [1.0, 0.0, 0.0, 1.0];
            assert!(
                t.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-6),
                "vertex {v}: {t:?}"
            );
        }
    }

    #[test]
    fn mismatched_attributes_are_refused() {
        let position = [0.0; 9];
        assert_eq!(
            generate_tangents(&position, &[0.0; 6], &[0.0; 6]),
            Err(MikkTSpaceError::Mismatched)
        );
    }
}
