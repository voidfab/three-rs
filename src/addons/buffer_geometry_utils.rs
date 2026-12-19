//! Port of the merging half of `three.js/examples/jsm/utils/BufferGeometryUtils.js`:
//! `mergeGeometries()` and `mergeAttributes()`, plus `mergeVertices()` and
//! `computeMikkTSpaceTangents()` (over [`super::mikktspace`]).
//!
//! Ported from three.js r187 (5f610f5), MIT; see `LICENSE-three.js`.
//!
//! Three returns `null` (after a `console.error`) where the inputs cannot be
//! merged; the port returns `None` in the same places. Two cases three
//! handles are refused here instead, with `None`: morph attributes (no caller
//! merges morphed geometry yet) and interleaved attributes (`mergeAttributes()`
//! reads those component by component into a plain array; nothing here passes
//! one). Everything else is three's: the first geometry decides whether the
//! result is indexed and which attributes it has, every other geometry must
//! agree, indices are offset by the vertex counts before them, attributes are
//! concatenated in geometry order keeping their array type, `itemSize` and
//! `normalized`, and with `use_groups` each geometry becomes one group whose
//! material index is its position in the list.

use crate::core::{BufferAttribute, BufferGeometry, Index, TypedArray};

/// `mergeGeometries( geometries, useGroups )`: one geometry holding every
/// vertex of `geometries`, in order. `None` where three's returns `null`
/// (an indexed geometry beside a non-indexed one, a different set of
/// attributes, attributes that disagree on type, `itemSize` or `normalized`,
/// an empty list) and where the port does not merge (morph or interleaved
/// attributes; see the module docs).
pub fn merge_geometries(
    geometries: &[&BufferGeometry],
    use_groups: bool,
) -> Option<BufferGeometry> {
    let first = geometries.first()?;
    let is_indexed = first.index.is_some();

    let attributes_used: Vec<&str> = first.attributes().map(|(name, _)| name).collect();

    let mut merged = BufferGeometry::new();
    merged.morph_targets_relative = first.morph_targets_relative;

    let mut offset = 0;

    for geometry in geometries {
        if geometry.morph_attributes().next().is_some() {
            return None;
        }

        // ensure that all geometries are indexed, or none

        if is_indexed != geometry.index.is_some() {
            return None;
        }

        // gather attributes, exit early if they're different

        let mut attributes_count = 0;
        for (name, _) in geometry.attributes() {
            if !attributes_used.contains(&name) {
                return None;
            }
            attributes_count += 1;
        }

        // ensure geometries have the same number of attributes

        if attributes_count != attributes_used.len() {
            return None;
        }

        if use_groups {
            let count = match geometry.index.as_ref() {
                Some(index) => index.count(),
                None => geometry.get_attribute("position")?.count(),
            };
            merged.add_group(offset, count, merged.groups.len());
            offset += count;
        }
    }

    // merge indices

    if is_indexed {
        let mut index_offset = 0u32;
        let mut merged_index: Vec<u32> = Vec::new();

        for geometry in geometries {
            let index = geometry.index.as_ref()?;
            match index {
                Index::U16(v) => {
                    merged_index.extend(v.iter().map(|&i| u32::from(i) + index_offset))
                }
                Index::U32(v) => merged_index.extend(v.iter().map(|&i| i + index_offset)),
            }
            index_offset += geometry.get_attribute("position")?.count() as u32;
        }

        merged.set_index(&merged_index);
    }

    // merge attributes, in the first geometry's order

    for name in attributes_used {
        let parts: Vec<&BufferAttribute> = geometries
            .iter()
            .map(|geometry| geometry.get_attribute(name))
            .collect::<Option<_>>()?;
        let attribute = merge_attributes(&parts)?;
        merged.set_attribute(name, attribute);
    }

    Some(merged)
}

/// `mergeAttributes( attributes )`: the attributes' arrays end to end, as one
/// attribute of the same array type, `itemSize` and `normalized`. `None` where
/// three's returns `null` (they disagree on any of the three, or the list is
/// empty) and for an interleaved attribute (see the module docs).
pub fn merge_attributes(attributes: &[&BufferAttribute]) -> Option<BufferAttribute> {
    let first = attributes.first()?;
    let item_size = first.item_size;
    let normalized = first.normalized;
    let kind = first.kind();

    let mut arrays: Vec<TypedArray> = Vec::with_capacity(attributes.len());
    for attribute in attributes {
        if attribute.is_interleaved() {
            return None;
        }
        if attribute.kind() != kind
            || attribute.item_size != item_size
            || attribute.normalized != normalized
        {
            return None;
        }
        arrays.push(attribute.data().clone());
    }

    let array = concat(arrays)?;
    Some(BufferAttribute::from_typed(array, item_size, normalized))
}

/// The typed arrays end to end; `None` if they are not all one kind.
fn concat(arrays: Vec<TypedArray>) -> Option<TypedArray> {
    macro_rules! join {
        ($first:expr, $rest:expr, $variant:ident) => {{
            let mut out = $first;
            for array in $rest {
                match array {
                    TypedArray::$variant(v) => out.extend(v),
                    _ => return None,
                }
            }
            TypedArray::$variant(out)
        }};
    }

    let mut iter = arrays.into_iter();
    let first = iter.next()?;
    Some(match first {
        TypedArray::F32(v) => join!(v, iter, F32),
        TypedArray::F16(v) => join!(v, iter, F16),
        TypedArray::I8(v) => join!(v, iter, I8),
        TypedArray::U8(v) => join!(v, iter, U8),
        TypedArray::U8Clamped(v) => join!(v, iter, U8Clamped),
        TypedArray::I16(v) => join!(v, iter, I16),
        TypedArray::U16(v) => join!(v, iter, U16),
        TypedArray::I32(v) => join!(v, iter, I32),
        TypedArray::U32(v) => join!(v, iter, U32),
    })
}

/// `mergeVertices( geometry, tolerance = 1e-4 )`: welds vertices whose every
/// attribute agrees to `tolerance`, and indexes the result.
///
/// Three's walk: each vertex (through the index, if there is one) is keyed by
/// `Math.trunc( value * 10 ** log10( 1 / tolerance ) + tolerance / 2 * … )`
/// of every component of every attribute, in attribute order; the first
/// vertex with a key keeps its own values and later ones point at it. The
/// result is a copy of `geometry` with the welded attributes, same `itemSize`
/// and `normalized`, as `f32`, and the new index. `None` where the port does
/// not weld: morph attributes (three welds those too; nothing here has any).
pub fn merge_vertices(geometry: &BufferGeometry, tolerance: f64) -> Option<BufferGeometry> {
    if geometry.morph_attributes().next().is_some() {
        return None;
    }
    let tolerance = tolerance.max(f64::EPSILON);
    let indices = geometry.index.as_ref();
    let positions = geometry.get_attribute("position")?;
    let vertex_count = indices.map_or(positions.count(), Index::count);

    let names: Vec<(String, usize, bool)> = geometry
        .attributes()
        .map(|(name, a)| (name.to_string(), a.item_size, a.normalized))
        .collect();
    let mut arrays: Vec<Vec<f32>> = vec![Vec::new(); names.len()];

    let half_tolerance = tolerance * 0.5;
    let exponent = (1.0 / tolerance).log10();
    let hash_multiplier = 10f64.powf(exponent);
    let hash_additive = half_tolerance * hash_multiplier;

    let get = |a: &BufferAttribute, k: usize, i: usize| match k {
        0 => a.get_x(i),
        1 => a.get_y(i),
        2 => a.get_z(i),
        _ => a.get_w(i),
    };

    let mut hash_to_index = std::collections::HashMap::<Vec<i64>, u32>::new();
    let mut new_indices = Vec::with_capacity(vertex_count);
    let mut next_index = 0u32;
    for i in 0..vertex_count {
        let index = indices.map_or(i, |x| x.get_x(i));
        let mut hash = Vec::new();
        for (name, item_size, _) in &names {
            let attribute = geometry.get_attribute(name)?;
            for k in 0..*item_size {
                hash.push(
                    (get(attribute, k, index) * hash_multiplier + hash_additive).trunc() as i64,
                );
            }
        }
        if let Some(&existing) = hash_to_index.get(&hash) {
            new_indices.push(existing);
        } else {
            for (j, (name, item_size, _)) in names.iter().enumerate() {
                let attribute = geometry.get_attribute(name)?;
                for k in 0..*item_size {
                    arrays[j].push(get(attribute, k, index) as f32);
                }
            }
            hash_to_index.insert(hash, next_index);
            new_indices.push(next_index);
            next_index += 1;
        }
    }

    let mut result = geometry.clone();
    for ((name, item_size, normalized), array) in names.iter().zip(arrays) {
        let mut attribute = BufferAttribute::new(array, *item_size);
        attribute.normalized = *normalized;
        result.set_attribute(name, attribute);
    }
    result.set_index(&new_indices);
    Some(result)
}

/// `computeMikkTSpaceTangents( geometry, MikkTSpace, negateSign )`: a
/// MikkTSpace `tangent` (four components) for `geometry`, which needs a
/// `position`, a `normal` and a `uv`. "MikkTSpace algorithm requires
/// non-indexed input": an indexed geometry becomes its `toNonIndexed()` copy,
/// in place (`geometry.copy( _geometry )`). With
/// `negate_sign` (three's default, `true`) the handedness is flipped, because
/// "texture coordinate convention of glTF differs from the apparent default
/// of the MikkTSpace library".
///
/// Each attribute is read as three's `getAttributeArray()` reads it, into
/// `f32`: a normalized or interleaved one through `getX()`/`getY()`/`getZ()`,
/// any other by value.
pub fn compute_mikk_tspace_tangents(
    geometry: &mut BufferGeometry,
    negate_sign: bool,
) -> Result<(), super::mikktspace::MikkTSpaceError> {
    if !(geometry.has_attribute("position")
        && geometry.has_attribute("normal")
        && geometry.has_attribute("uv"))
    {
        return Err(super::mikktspace::MikkTSpaceError::MissingAttributes);
    }
    let array = |geometry: &BufferGeometry, name: &str| -> Vec<f32> {
        let attribute = geometry.get_attribute(name).expect("checked above");
        let mut out = Vec::with_capacity(attribute.count() * attribute.item_size.min(3));
        for i in 0..attribute.count() {
            out.push(attribute.get_x(i) as f32);
            out.push(attribute.get_y(i) as f32);
            if attribute.item_size > 2 {
                out.push(attribute.get_z(i) as f32);
            }
        }
        out
    };
    if geometry.index.is_some() {
        // `geometry.copy( _geometry )`. three's object keeps its identity; the
        // port's `GeometryId` is the renderer's upload key, and a geometry
        // whose index and attributes were replaced takes a fresh one, as any
        // rebuilt geometry does.
        *geometry = geometry.to_non_indexed();
    }
    let mut tangents = super::mikktspace::generate_tangents(
        &array(geometry, "position"),
        &array(geometry, "normal"),
        &array(geometry, "uv"),
    )?;
    if negate_sign {
        for w in tangents.iter_mut().skip(3).step_by(4) {
            *w *= -1.0;
        }
    }
    geometry.set_attribute("tangent", BufferAttribute::new(tangents, 4));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometries::{box_geometry, plane_geometry};

    #[test]
    fn non_indexed_geometries_concatenate_in_order() {
        let a = plane_geometry(1.0, 1.0, 1, 1).to_non_indexed();
        let b = box_geometry(1.0, 2.0, 3.0, 1, 1, 1).to_non_indexed();
        let merged = merge_geometries(&[&a, &b], false).expect("mergeable");
        assert!(merged.index.is_none());
        assert!(merged.groups.is_empty());
        for name in ["position", "normal", "uv"] {
            let got = merged.get_attribute(name).unwrap().array().clone();
            let mut want = a.get_attribute(name).unwrap().array().clone();
            want.extend(b.get_attribute(name).unwrap().array().iter());
            assert_eq!(got, want, "{name}");
        }
    }

    #[test]
    fn indices_are_offset_and_groups_follow_the_inputs() {
        let a = plane_geometry(1.0, 1.0, 1, 1);
        let b = plane_geometry(2.0, 2.0, 1, 1);
        let merged = merge_geometries(&[&a, &b], true).expect("mergeable");
        let Some(Index::U16(index)) = merged.index.as_ref() else {
            panic!("a small merge keeps a Uint16 index");
        };
        assert_eq!(index, &vec![0, 2, 1, 2, 3, 1, 4, 6, 5, 6, 7, 5]);
        let groups: Vec<_> = merged
            .groups
            .iter()
            .map(|g| (g.start, g.count, g.material_index))
            .collect();
        assert_eq!(groups, vec![(0, 6, 0), (6, 6, 1)]);
    }

    #[test]
    fn mixed_indexing_and_attribute_sets_are_refused() {
        let indexed = plane_geometry(1.0, 1.0, 1, 1);
        let flat = indexed.to_non_indexed();
        assert!(merge_geometries(&[&indexed, &flat], false).is_none());

        let mut fewer = flat.clone();
        fewer.delete_attribute("uv");
        assert!(merge_geometries(&[&flat, &fewer], false).is_none());
        assert!(merge_geometries(&[], false).is_none());
    }
}
