//! Port of `three.js/examples/jsm/helpers/TextureHelperGPU.js`: a mesh that
//! shows any texture for debugging — a plane for a 2D texture, a stack of
//! see-through planes for an array or 3D texture (one per layer or slice), a
//! box for a cube texture.
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! The geometry is built on the CPU exactly as three's helper builds it and is
//! held to three's own arrays by `tests/addons_texture_helper.rs` (three's
//! helper run under node by `tools/texture_helper_reference.mjs`). Each vertex
//! carries a `uvw` attribute in place of `uv`: for a slice, `( u, v, w )` with
//! `v` flipped unless the texture's `flipY` is set and `w` the layer index (an
//! array texture) or the slice's place in `0..1` (a 3D texture); for the cube,
//! the corner's direction.
//!
//! One case is three's quirk, kept: a plain 2D texture is read with
//! `texture( texture )`, whose default `uv()` names the `uv` attribute the
//! helper has just deleted, and three's `AttributeNode` answers a missing
//! attribute with a zero constant. So three's helper paints a plain texture
//! with its texel at `( 0, 0 )`; the port samples the same coordinate.

use std::rc::Rc;

use crate::addons::buffer_geometry_utils::merge_geometries;
use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::geometries::{box_geometry, plane_geometry};
use crate::materials::{MeshBasicNodeMaterial, Side};
use crate::math::Vector3;
use crate::nodes::tsl::{
    attribute, cube_texture, float, texture_3d_sampled, texture_array, texture_uv, vec2, vec4_join,
};
use crate::nodes::{NodeRef, Type};
use crate::objects::Mesh;
use crate::textures::{CubeTexture, Data3DTexture, Texture};

/// The texture a [`TextureHelper`] shows: the classes three's helper branches
/// on. A [`Texture`] with array layers (`isDataArrayTexture`,
/// `isCompressedArrayTexture`, a render target's array texture) is an array;
/// any other [`Texture`] is a plain 2D texture.
#[derive(Clone)]
pub enum HelperTexture {
    /// A 2D texture, or a 2D texture with array layers.
    Texture(Texture),
    /// `isData3DTexture`.
    Volume(Data3DTexture),
    /// `isCubeTexture`.
    Cube(CubeTexture),
}

impl From<&Texture> for HelperTexture {
    fn from(texture: &Texture) -> Self {
        Self::Texture(texture.clone())
    }
}

impl From<&Data3DTexture> for HelperTexture {
    fn from(texture: &Data3DTexture) -> Self {
        Self::Volume(texture.clone())
    }
}

impl From<&CubeTexture> for HelperTexture {
    fn from(texture: &CubeTexture) -> Self {
        Self::Cube(texture.clone())
    }
}

impl HelperTexture {
    /// `texture.isArrayTexture || isDataArrayTexture || isCompressedArrayTexture`.
    fn is_array(&self) -> bool {
        matches!(self, Self::Texture(texture) if texture.borrow().depth > 0)
    }

    /// `getImageCount( texture )`: 6 for a cube, the layer or slice count for
    /// an array or 3D texture, else 1.
    pub fn image_count(&self) -> u32 {
        match self {
            Self::Cube(_) => 6,
            Self::Volume(texture) => texture.size().2,
            Self::Texture(texture) => texture.borrow().depth.max(1),
        }
    }

    /// `getAlpha( texture )`: 1 for a cube or a plain texture, else
    /// `max( 1 / depth, 0.25 )` — the stacked slices see through each other.
    pub fn alpha(&self) -> f64 {
        match self {
            Self::Cube(_) => 1.0,
            Self::Volume(_) => (1.0 / f64::from(self.image_count())).max(0.25),
            Self::Texture(_) if self.is_array() => (1.0 / f64::from(self.image_count())).max(0.25),
            Self::Texture(_) => 1.0,
        }
    }

    fn flip_y(&self) -> bool {
        match self {
            Self::Texture(texture) => texture.borrow().flip_y,
            // `Data3DTexture`'s constructor sets `flipY = false`, and the port's
            // volume has no other value.
            Self::Volume(_) => false,
            Self::Cube(texture) => texture.borrow().flip_y,
        }
    }

    /// The helper's `colorNode` before the alpha: the texel at `uvw`.
    fn color_node(&self) -> NodeRef {
        let uvw = attribute("uvw", Type::Vec3);
        match self {
            Self::Cube(texture) => cube_texture(texture, uvw),
            Self::Volume(texture) => texture_3d_sampled(texture).sample(uvw),
            Self::Texture(texture) if self.is_array() => texture_array(texture, uvw.xy(), uvw.z()),
            // `texture( texture )`: `uv()` is gone, so three reads `( 0, 0 )`
            // (see the module docs).
            Self::Texture(texture) => texture_uv(texture, vec2(0.0, 0.0)),
        }
    }
}

/// `class TextureHelper extends Mesh`.
pub struct TextureHelper {
    /// The `Mesh` itself, `type` `"TextureHelper"`.
    pub node: ObjectRef,
    /// `this.texture`.
    pub texture: HelperTexture,
}

impl TextureHelper {
    /// `new TextureHelper( texture, width = 1, height = 1, depth = 1 )`.
    ///
    /// The material is three's `NodeMaterial` with only a `colorNode`, which
    /// is unlit: here a [`MeshBasicNodeMaterial`] carrying the same
    /// `colorNode`, `side = DoubleSide`, `transparent = true` and the name
    /// `"TextureHelper"`.
    pub fn new(texture: impl Into<HelperTexture>, width: f64, height: f64, depth: f64) -> Self {
        let texture = texture.into();
        let mut material = MeshBasicNodeMaterial::new();
        material.side = Side::Double;
        material.transparent = true;
        material.name = "TextureHelper";
        material.color_node = Some(vec4_join(vec![
            texture.color_node().rgb(),
            float(texture.alpha()),
        ]));

        let geometry = texture_helper_geometry(&texture, width, height, depth);
        let node = Mesh::new(Rc::new(geometry), material);
        node.borrow_mut().object_type = "TextureHelper";
        Self { node, texture }
    }

    /// `helper.dispose()` — drops the handles; see
    /// [`CubeTexture::dispose`](crate::textures::CubeTexture::dispose).
    pub fn dispose(self) {}
}

/// The helper's geometry: `createCubeGeometry()` for a cube texture, else
/// `createSliceGeometry()`.
pub fn texture_helper_geometry(
    texture: &HelperTexture,
    width: f64,
    height: f64,
    depth: f64,
) -> BufferGeometry {
    match texture {
        HelperTexture::Cube(_) => cube_geometry(width, height, depth),
        _ => slice_geometry(texture, width, height, depth),
    }
}

/// `createCubeGeometry( width, height, depth )`: a box whose `uvw` is each
/// vertex's position, normalized.
fn cube_geometry(width: f64, height: f64, depth: f64) -> BufferGeometry {
    let mut geometry = box_geometry(width, height, depth, 1, 1, 1);
    let position = geometry
        .get_attribute("position")
        .expect("three-rs: a box has positions");
    let count = position.count();
    let mut uvw = Vec::with_capacity(count * 3);
    for j in 0..count {
        let direction =
            Vector3::new(position.get_x(j), position.get_y(j), position.get_z(j)).normalized();
        uvw.extend([direction.x as f32, direction.y as f32, direction.z as f32]);
    }
    geometry.delete_attribute("uv");
    geometry.set_attribute("uvw", BufferAttribute::new(uvw, 3));
    geometry
}

/// `createSliceGeometry( texture, width, height, depth )`: one plane per
/// layer or slice, spread evenly through `depth`, merged.
fn slice_geometry(texture: &HelperTexture, width: f64, height: f64, depth: f64) -> BufferGeometry {
    let slice_count = texture.image_count();
    let flip_y = texture.flip_y();
    let is_array = texture.is_array();

    let geometries: Vec<BufferGeometry> = (0..slice_count)
        .map(|i| {
            let mut geometry = plane_geometry(width, height, 1, 1);
            if slice_count > 1 {
                geometry.translate(
                    0.0,
                    0.0,
                    depth * (f64::from(i) / f64::from(slice_count - 1) - 0.5),
                );
            }
            let uv = geometry
                .get_attribute("uv")
                .expect("three-rs: a plane has uvs");
            let w = if slice_count == 1 {
                1.0
            } else if is_array {
                f64::from(i)
            } else {
                f64::from(i) / f64::from(slice_count - 1)
            };
            let mut uvw = Vec::with_capacity(uv.count() * 3);
            for j in 0..uv.count() {
                let u = uv.get_x(j);
                let v = if flip_y {
                    uv.get_y(j)
                } else {
                    1.0 - uv.get_y(j)
                };
                uvw.extend([u as f32, v as f32, w as f32]);
            }
            geometry.delete_attribute("uv");
            geometry.set_attribute("uvw", BufferAttribute::new(uvw, 3));
            geometry
        })
        .collect();

    let parts: Vec<&BufferGeometry> = geometries.iter().collect();
    merge_geometries(&parts, false).expect("three-rs: the helper's slices merge")
}
