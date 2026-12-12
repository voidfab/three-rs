//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/src/loaders/ObjectLoader.js` (with the parts of
//! `MaterialLoader.js` it calls): the `Object3D.toJSON()` format, version 4,
//! for the subset `webgpu_materials_lightmap` loads —
//!
//! - `geometries`: `BufferGeometry` (through [`BufferGeometryLoader`]);
//! - `images`: a `url` relative to the JSON file;
//! - `textures`: `UVMapping`, `RGBAFormat` and unsigned bytes, with
//!   `channel`, `repeat`, `offset`, `center`, `rotation`, `wrap`, the filters,
//!   `anisotropy`, `flipY`, `colorSpace` and `generateMipmaps`;
//! - `materials`: `MeshBasicMaterial`, `MeshLambertMaterial`,
//!   `MeshPhongMaterial` and `MeshStandardMaterial`, with the colours, the
//!   scalar terms, the maps the port's flow reads and the depth state;
//! - `object`: `Mesh` (one material or an array), `Group`, `Object3D` and
//!   `Scene`, with `name`, `matrix`, `layers`, `visible`, `castShadow`,
//!   `receiveShadow`, `frustumCulled`, `renderOrder`, `userData` and
//!   `children`.
//!
//! Anything else — another geometry, material or object type, a material or
//! texture key outside that list, a data-URI or array image, shapes,
//! skeletons, animations — is an [`Error::UnsupportedFormat`] naming it, so a
//! file the port cannot draw as three does fails at load instead of drawing
//! wrong.
//!
//! `load()` reads from the filesystem instead of the examples web server, and
//! synchronously, since the harness renders a single frame once loading has
//! settled.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::core::{BufferGeometry, Object3D, ObjectRef};
use crate::error::Error;
use crate::loaders::{BufferGeometryLoader, TextureLoader};
use crate::materials::{DepthFunc, MeshBasicNodeMaterial, Side};
use crate::math::{Color, ColorSpace, Matrix4};
use crate::objects::{Group, Mesh};
use crate::textures::{MinFilter, Texture, TextureFilter, Wrapping};

/// `serde_json::json!` for a bare string, without pulling the macro in.
macro_rules! json {
    ($s:expr) => {
        serde_json::Value::String($s.to_string())
    };
}

/// three.js' `ObjectLoader`.
#[derive(Default)]
pub struct ObjectLoader;

/// `THREE.UVMapping`.
const UV_MAPPING: u64 = 300;
/// `THREE.RGBAFormat`.
const RGBA_FORMAT: u64 = 1023;
/// `THREE.UnsignedByteType`.
const UNSIGNED_BYTE_TYPE: u64 = 1009;

impl ObjectLoader {
    /// A loader with no state — `new ObjectLoader()`.
    pub fn new() -> Self {
        Self
    }

    /// `loader.loadAsync( url )`: the JSON, then its images resolved against
    /// the file's own folder (`LoaderUtils.extractUrlBase( url )`, as
    /// `this.resourcePath || path` is when neither is set).
    pub fn load(&self, path: impl AsRef<Path>) -> Result<ObjectRef, Error> {
        let path = path.as_ref();
        let text = crate::io::read_to_string(path)?;
        let json: serde_json::Value =
            serde_json::from_str(&text).map_err(|source| Error::Json {
                path: Some(path.to_path_buf()),
                source,
            })?;
        let base = path.parent().map(Path::to_path_buf).unwrap_or_default();
        self.parse(&json, &base)
    }

    /// `ObjectLoader.parse( json )`, with `base` the folder image `url`s are
    /// relative to.
    pub fn parse(&self, json: &serde_json::Value, base: &Path) -> Result<ObjectRef, Error> {
        // `load()`: "THREE.ObjectLoader: Can't load … Use THREE.JSONLoader
        // instead." for anything that is not the object format.
        let metadata = &json["metadata"];
        if metadata["type"].as_str().map(str::to_ascii_lowercase) == Some("geometry".into()) {
            return Err(unsupported("metadata.type", &metadata["type"]));
        }

        for key in ["shapes", "skeletons", "animations"] {
            if json[key].as_array().is_some_and(|a| !a.is_empty()) {
                return Err(unsupported("ObjectLoader section", &json!(key)));
            }
        }

        let geometries = parse_geometries(&json["geometries"])?;
        let images = parse_images(&json["images"], base)?;
        let textures = parse_textures(&json["textures"], &images)?;
        let materials = parse_materials(&json["materials"], &textures)?;

        parse_object(&json["object"], &geometries, &materials)
    }
}

fn unsupported(what: &'static str, value: &serde_json::Value) -> Error {
    Error::UnsupportedFormat {
        what,
        value: value.to_string(),
    }
}

fn uuid(json: &serde_json::Value) -> Result<&str, Error> {
    json["uuid"]
        .as_str()
        .ok_or_else(|| unsupported("uuid", json))
}

/// `parseGeometries( json.geometries )`: `BufferGeometryLoader.parse()` for
/// every `BufferGeometry`, keyed by uuid.
fn parse_geometries(
    json: &serde_json::Value,
) -> Result<HashMap<String, Rc<BufferGeometry>>, Error> {
    let mut geometries = HashMap::new();
    let loader = BufferGeometryLoader::new();
    for data in json.as_array().into_iter().flatten() {
        match data["type"].as_str() {
            Some("BufferGeometry") => {
                let geometry = loader.parse(data)?;
                geometries.insert(uuid(data)?.to_string(), Rc::new(geometry));
            }
            _ => return Err(unsupported("geometry type", &data["type"])),
        }
    }
    Ok(geometries)
}

/// `parseImages( json.images )`: each `url` loaded once, relative to the
/// file. A data URI or an array of images (a cube map) is not ported.
fn parse_images(json: &serde_json::Value, base: &Path) -> Result<HashMap<String, Texture>, Error> {
    let mut images = HashMap::new();
    let loader = TextureLoader::new();
    for image in json.as_array().into_iter().flatten() {
        let url = image["url"]
            .as_str()
            .filter(|url| !url.starts_with("data:"))
            .ok_or_else(|| unsupported("image url", &image["url"]))?;
        let path: PathBuf = base.join(url);
        images.insert(uuid(image)?.to_string(), loader.load(path)?);
    }
    Ok(images)
}

/// The texture keys [`parse_textures`] reads.
const TEXTURE_KEYS: &[&str] = &[
    "uuid",
    "name",
    "image",
    "mapping",
    "channel",
    "repeat",
    "offset",
    "center",
    "rotation",
    "wrap",
    "format",
    "internalFormat",
    "type",
    "colorSpace",
    "minFilter",
    "magFilter",
    "anisotropy",
    "flipY",
    "generateMipmaps",
    "premultiplyAlpha",
    "unpackAlignment",
    "userData",
];

fn pair(json: &serde_json::Value, what: &'static str) -> Result<Option<(f64, f64)>, Error> {
    if json.is_null() {
        return Ok(None);
    }
    match json.as_array().map(Vec::as_slice) {
        Some([x, y]) => match (x.as_f64(), y.as_f64()) {
            (Some(x), Some(y)) => Ok(Some((x, y))),
            _ => Err(unsupported(what, json)),
        },
        _ => Err(unsupported(what, json)),
    }
}

/// `parseConstant( value, TEXTURE_WRAPPING )`.
fn wrapping(json: &serde_json::Value) -> Result<Wrapping, Error> {
    match json.as_u64() {
        Some(1000) => Ok(Wrapping::Repeat),
        Some(1001) => Ok(Wrapping::ClampToEdge),
        Some(1002) => Ok(Wrapping::MirroredRepeat),
        _ => Err(unsupported("texture wrap", json)),
    }
}

/// `parseConstant( value, TEXTURE_FILTER )` for `minFilter`.
fn min_filter(json: &serde_json::Value) -> Result<MinFilter, Error> {
    match json.as_u64() {
        Some(1003) => Ok(MinFilter::Nearest),
        Some(1004) => Ok(MinFilter::NearestMipmapNearest),
        Some(1005) => Ok(MinFilter::NearestMipmapLinear),
        Some(1006) => Ok(MinFilter::Linear),
        Some(1007) => Ok(MinFilter::LinearMipmapNearest),
        Some(1008) => Ok(MinFilter::LinearMipmapLinear),
        _ => Err(unsupported("texture minFilter", json)),
    }
}

/// `parseConstant( value, TEXTURE_FILTER )` for `magFilter`.
fn mag_filter(json: &serde_json::Value) -> Result<TextureFilter, Error> {
    match json.as_u64() {
        Some(1003) => Ok(TextureFilter::Nearest),
        Some(1006) => Ok(TextureFilter::Linear),
        _ => Err(unsupported("texture magFilter", json)),
    }
}

/// `parseTextures( json.textures, images )`: a `Texture` per entry over its
/// image (`new Texture()` with `texture.source = source`), then the
/// entry's fields in `parseTextures()`' order.
fn parse_textures(
    json: &serde_json::Value,
    images: &HashMap<String, Texture>,
) -> Result<HashMap<String, Texture>, Error> {
    let mut textures = HashMap::new();
    for data in json.as_array().into_iter().flatten() {
        let object = data
            .as_object()
            .ok_or_else(|| unsupported("texture", data))?;
        if let Some(key) = object
            .keys()
            .find(|key| !TEXTURE_KEYS.contains(&key.as_str()))
        {
            return Err(unsupported("texture key", &json!(key)));
        }

        let image = data["image"]
            .as_str()
            .and_then(|uuid| images.get(uuid))
            .ok_or_else(|| unsupported("texture image", &data["image"]))?;
        // Three shares the image's `Source` between the textures over it;
        // `clone_texture()` is the port's second texture over one image.
        let texture = image.clone_texture();

        if !data["mapping"].is_null() && data["mapping"].as_u64() != Some(UV_MAPPING) {
            return Err(unsupported("texture mapping", &data["mapping"]));
        }
        if let Some(channel) = data["channel"].as_u64() {
            texture.set_channel(channel as usize);
        }
        if let Some((x, y)) = pair(&data["offset"], "texture offset")? {
            texture.set_offset(x, y);
        }
        if let Some((x, y)) = pair(&data["repeat"], "texture repeat")? {
            texture.set_repeat(x, y);
        }
        if let Some((x, y)) = pair(&data["center"], "texture center")? {
            texture.set_center(x, y);
        }
        if let Some(rotation) = data["rotation"].as_f64() {
            texture.set_rotation(rotation);
        }
        if let Some(wrap) = data["wrap"].as_array() {
            match wrap.as_slice() {
                [s, t] => texture.set_wrapping(wrapping(s)?, wrapping(t)?),
                _ => return Err(unsupported("texture wrap", &data["wrap"])),
            }
        }
        if !data["format"].is_null() && data["format"].as_u64() != Some(RGBA_FORMAT) {
            return Err(unsupported("texture format", &data["format"]));
        }
        if !data["internalFormat"].is_null() {
            return Err(unsupported(
                "texture internalFormat",
                &data["internalFormat"],
            ));
        }
        if !data["type"].is_null() && data["type"].as_u64() != Some(UNSIGNED_BYTE_TYPE) {
            return Err(unsupported("texture type", &data["type"]));
        }
        match data["colorSpace"].as_str() {
            None | Some("") => {}
            Some("srgb") => texture.set_color_space(ColorSpace::Srgb),
            Some("srgb-linear") => texture.set_color_space(ColorSpace::LinearSrgb),
            Some(_) => return Err(unsupported("texture colorSpace", &data["colorSpace"])),
        }
        if !data["minFilter"].is_null() {
            texture.set_min_filter(min_filter(&data["minFilter"])?);
        }
        if !data["magFilter"].is_null() {
            texture.set_mag_filter(mag_filter(&data["magFilter"])?);
        }
        if let Some(anisotropy) = data["anisotropy"].as_u64() {
            texture.set_anisotropy(anisotropy as u16);
        }
        if let Some(flip_y) = data["flipY"].as_bool() {
            texture.set_flip_y(flip_y);
        }
        if let Some(generate_mipmaps) = data["generateMipmaps"].as_bool() {
            texture.set_generate_mipmaps(generate_mipmaps);
        }
        if data["premultiplyAlpha"].as_bool() == Some(true) {
            return Err(unsupported(
                "texture premultiplyAlpha",
                &data["premultiplyAlpha"],
            ));
        }

        textures.insert(uuid(data)?.to_string(), texture);
    }
    Ok(textures)
}

/// The material keys [`parse_material`] reads; any other key is refused.
const MATERIAL_KEYS: &[&str] = &[
    "uuid",
    "type",
    "name",
    "color",
    "emissive",
    "emissiveIntensity",
    "specular",
    "shininess",
    "roughness",
    "metalness",
    "opacity",
    "transparent",
    "side",
    "map",
    "lightMap",
    "lightMapIntensity",
    "aoMap",
    "aoMapIntensity",
    "bumpMap",
    "bumpScale",
    "specularMap",
    "emissiveMap",
    "depthFunc",
    "depthTest",
    "depthWrite",
    "colorWrite",
    "vertexColors",
    "flatShading",
    "fog",
    "toneMapped",
    "reflectivity",
    "refractionRatio",
    "userData",
];

/// `parseMaterials( json.materials, textures )`.
fn parse_materials(
    json: &serde_json::Value,
    textures: &HashMap<String, Texture>,
) -> Result<HashMap<String, MeshBasicNodeMaterial>, Error> {
    let mut materials = HashMap::new();
    for data in json.as_array().into_iter().flatten() {
        let material = parse_material(data, textures)?;
        materials.insert(uuid(data)?.to_string(), material);
    }
    Ok(materials)
}

/// `MaterialLoader.parse( json )` for one material: `createMaterialFromType(
/// json.type )`, then each field present. The colours go through
/// `Color.setHex()`, so they are sRGB hex decoded to the working space, as
/// [`Color::from_hex`] does.
fn parse_material(
    data: &serde_json::Value,
    textures: &HashMap<String, Texture>,
) -> Result<MeshBasicNodeMaterial, Error> {
    let object = data
        .as_object()
        .ok_or_else(|| unsupported("material", data))?;
    if let Some(key) = object
        .keys()
        .find(|key| !MATERIAL_KEYS.contains(&key.as_str()))
    {
        return Err(unsupported("material key", &json!(key)));
    }

    let white = Color::from_hex(0xffffff);
    let mut material = match data["type"].as_str() {
        Some("MeshBasicMaterial") => MeshBasicNodeMaterial::new(),
        Some("MeshLambertMaterial") => MeshBasicNodeMaterial::lambert(white),
        Some("MeshPhongMaterial") => MeshBasicNodeMaterial::phong(white),
        Some("MeshStandardMaterial") => MeshBasicNodeMaterial::standard(white, 1.0, 0.0),
        _ => return Err(unsupported("material type", &data["type"])),
    };

    let hex = |key: &'static str| -> Result<Option<Color>, Error> {
        match &data[key] {
            serde_json::Value::Null => Ok(None),
            value => value
                .as_u64()
                .map(|hex| Some(Color::from_hex(hex as u32)))
                .ok_or_else(|| unsupported(key, value)),
        }
    };
    let number = |key: &'static str| -> Result<Option<f64>, Error> {
        match &data[key] {
            serde_json::Value::Null => Ok(None),
            value => value
                .as_f64()
                .map(Some)
                .ok_or_else(|| unsupported(key, value)),
        }
    };
    let map = |key: &'static str| -> Result<Option<Texture>, Error> {
        match &data[key] {
            serde_json::Value::Null => Ok(None),
            value => value
                .as_str()
                .and_then(|uuid| textures.get(uuid))
                .cloned()
                .map(Some)
                .ok_or_else(|| unsupported(key, value)),
        }
    };
    let flag = |key: &'static str| data[key].as_bool();

    if let Some(color) = hex("color")? {
        material.color = color;
    }
    if let Some(value) = number("roughness")? {
        material.roughness = value;
    }
    if let Some(value) = number("metalness")? {
        material.metalness = value;
    }
    if let Some(color) = hex("emissive")? {
        material.emissive = color;
    }
    if let Some(color) = hex("specular")? {
        material.specular = color;
    }
    if let Some(value) = number("shininess")? {
        material.shininess = value;
    }
    if let Some(value) = number("reflectivity")? {
        material.reflectivity = value;
    }
    if let Some(value) = number("refractionRatio")? {
        material.refraction_ratio = value;
    }
    if let Some(value) = flag("fog") {
        material.fog = value;
    }
    if let Some(value) = flag("flatShading") {
        material.flat_shading = value;
    }
    match data["side"].as_u64() {
        None => {}
        Some(0) => material.side = Side::Front,
        Some(1) => material.side = Side::Back,
        Some(2) => material.side = Side::Double,
        Some(_) => return Err(unsupported("side", &data["side"])),
    }
    if let Some(value) = number("opacity")? {
        material.opacity = value;
    }
    if let Some(value) = flag("transparent") {
        material.transparent = value;
    }
    match data["depthFunc"].as_u64() {
        None => {}
        Some(0) => material.depth_func = DepthFunc::Never,
        Some(1) => material.depth_func = DepthFunc::Always,
        Some(2) => material.depth_func = DepthFunc::Less,
        Some(3) => material.depth_func = DepthFunc::LessEqual,
        Some(4) => material.depth_func = DepthFunc::Equal,
        Some(5) => material.depth_func = DepthFunc::GreaterEqual,
        Some(6) => material.depth_func = DepthFunc::Greater,
        Some(7) => material.depth_func = DepthFunc::NotEqual,
        Some(_) => return Err(unsupported("depthFunc", &data["depthFunc"])),
    }
    if let Some(value) = flag("depthTest") {
        material.depth_test = value;
    }
    if let Some(value) = flag("depthWrite") {
        material.depth_write = value;
    }
    if flag("colorWrite") == Some(false) {
        return Err(unsupported("colorWrite", &data["colorWrite"]));
    }
    if let Some(value) = flag("vertexColors") {
        material.vertex_colors = value;
    }
    if flag("toneMapped") == Some(false) {
        return Err(unsupported("toneMapped", &data["toneMapped"]));
    }

    // Maps, in `MaterialLoader.parse()`' order.
    if let Some(texture) = map("map")? {
        material.map = Some(texture);
    }
    if let Some(texture) = map("bumpMap")? {
        material.bump_map = Some(texture);
    }
    if let Some(value) = number("bumpScale")? {
        material.bump_scale = value;
    }
    if let Some(texture) = map("specularMap")? {
        material.specular_map = Some(texture);
    }
    if let Some(texture) = map("emissiveMap")? {
        material.emissive_map = Some(texture);
    }
    if let Some(value) = number("emissiveIntensity")? {
        material.emissive_intensity = value;
    }
    if let Some(texture) = map("lightMap")? {
        material.light_map = Some(texture);
    }
    if let Some(value) = number("lightMapIntensity")? {
        material.light_map_intensity = value;
    }
    if let Some(texture) = map("aoMap")? {
        material.ao_map = Some(texture);
    }
    if let Some(value) = number("aoMapIntensity")? {
        material.ao_map_intensity = value;
    }

    Ok(material)
}

/// The object keys [`parse_object`] reads; any other key is refused.
const OBJECT_KEYS: &[&str] = &[
    "uuid",
    "type",
    "name",
    "matrix",
    "up",
    "matrixAutoUpdate",
    "layers",
    "visible",
    "castShadow",
    "receiveShadow",
    "frustumCulled",
    "renderOrder",
    "userData",
    "geometry",
    "material",
    "children",
];

/// `parseObject( data, geometries, materials )`: the object by `data.type`,
/// then its common fields, then `children` recursively.
fn parse_object(
    data: &serde_json::Value,
    geometries: &HashMap<String, Rc<BufferGeometry>>,
    materials: &HashMap<String, MeshBasicNodeMaterial>,
) -> Result<ObjectRef, Error> {
    let fields = data
        .as_object()
        .ok_or_else(|| unsupported("object", data))?;
    if let Some(key) = fields
        .keys()
        .find(|key| !OBJECT_KEYS.contains(&key.as_str()))
    {
        return Err(unsupported("object key", &json!(key)));
    }

    let material = |uuid: &serde_json::Value| -> Result<MeshBasicNodeMaterial, Error> {
        uuid.as_str()
            .and_then(|uuid| materials.get(uuid))
            .cloned()
            .ok_or_else(|| unsupported("object material", uuid))
    };

    let object = match data["type"].as_str() {
        Some("Mesh") => {
            let geometry = data["geometry"]
                .as_str()
                .and_then(|uuid| geometries.get(uuid))
                .cloned()
                .ok_or_else(|| unsupported("object geometry", &data["geometry"]))?;
            // `getMaterial( data.material )`: an array of uuids is an array
            // of materials, one per `geometry.groups` index.
            match &data["material"] {
                serde_json::Value::Array(uuids) => Mesh::with_materials(
                    geometry,
                    uuids.iter().map(material).collect::<Result<_, _>>()?,
                ),
                uuid => Mesh::new(geometry, material(uuid)?),
            }
        }
        Some("Group") => Group::new(),
        Some("Object3D") => Object3D::default().into_node(),
        Some("Scene") => crate::Scene::new().node,
        _ => return Err(unsupported("object type", &data["type"])),
    };

    {
        let mut node = object.borrow_mut();
        if let Some(name) = data["name"].as_str() {
            node.name = name.to_string();
        }
        if let Some(matrix) = data["matrix"].as_array() {
            let elements: Vec<f64> = matrix.iter().filter_map(|v| v.as_f64()).collect();
            if elements.len() != 16 {
                return Err(unsupported("object matrix", &data["matrix"]));
            }
            let mut m = Matrix4::default();
            m.from_array(&elements, 0);
            node.matrix = m;
            if let Some(auto) = data["matrixAutoUpdate"].as_bool() {
                node.matrix_auto_update = auto;
            }
            // `if ( object.matrixAutoUpdate ) object.matrix.decompose(
            // object.position, object.quaternion, object.scale )`.
            if node.matrix_auto_update {
                let (mut position, mut quaternion, mut scale) =
                    (node.position, node.quaternion, node.scale);
                m.decompose(&mut position, &mut quaternion, &mut scale);
                node.position = position;
                node.scale = scale;
                node.set_rotation_from_quaternion(&quaternion);
            }
        } else if !data["matrixAutoUpdate"].is_null() {
            return Err(unsupported(
                "object matrixAutoUpdate",
                &data["matrixAutoUpdate"],
            ));
        }
        if !data["up"].is_null() {
            return Err(unsupported("object up", &data["up"]));
        }
        if let Some(cast) = data["castShadow"].as_bool() {
            node.cast_shadow = cast;
        }
        if let Some(receive) = data["receiveShadow"].as_bool() {
            node.receive_shadow = receive;
        }
        if let Some(visible) = data["visible"].as_bool() {
            node.visible = visible;
        }
        if let Some(culled) = data["frustumCulled"].as_bool() {
            node.frustum_culled = culled;
        }
        if let Some(order) = data["renderOrder"].as_f64() {
            node.render_order = order;
        }
        if let Some(user_data) = data["userData"].as_object() {
            node.user_data = user_data.clone();
        }
        if let Some(mask) = data["layers"].as_u64() {
            node.layers.mask = mask as u32;
        }
    }

    for child in data["children"].as_array().into_iter().flatten() {
        let child = parse_object(child, geometries, materials)?;
        object.add(&child);
    }

    Ok(object)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::objects::Payload;

    fn lightmap_json() -> (serde_json::Value, PathBuf) {
        let dir = crate::testing::three_js_dir().join("examples/models/json/lightmap");
        let text = std::fs::read_to_string(dir.join("lightmap.json")).expect("lightmap.json");
        (serde_json::from_str(&text).unwrap(), dir)
    }

    #[test]
    fn the_lightmap_scene_is_one_mesh_with_three_phong_materials() {
        let (json, dir) = lightmap_json();
        let object = ObjectLoader::new().parse(&json, &dir).unwrap();
        let node = object.borrow();
        assert_eq!(node.object_type, "Mesh");
        assert_eq!(node.scale.x, 100.0);
        assert_eq!(node.scale.y, 100.0);
        assert_eq!(node.scale.z, 100.0);
        let Payload::Mesh(mesh) = &node.payload else {
            panic!("a mesh")
        };
        assert!(mesh.material.is_none());
        assert_eq!(mesh.materials.len(), 3);
        assert_eq!(mesh.geometry.groups.len(), 3);
        for material in &mesh.materials {
            assert_eq!(material.kind, crate::materials::MaterialKind::Phong);
            assert_eq!(material.shininess, 100.0);
            assert_eq!(material.light_map_intensity, 2.5);
            assert_eq!(material.bump_scale, 2.0);
            assert_eq!(material.depth_func, DepthFunc::LessEqual);
            assert_eq!(material.light_map.as_ref().unwrap().channel(), 1);
        }
        // `setHex( 13723725 )` — sRGB hex to linear.
        assert_eq!(mesh.materials[0].color, Color::from_hex(13723725));
    }

    #[test]
    fn textures_over_one_image_keep_their_own_repeat() {
        let (json, dir) = lightmap_json();
        let object = ObjectLoader::new().parse(&json, &dir).unwrap();
        let node = object.borrow();
        let Payload::Mesh(mesh) = &node.payload else {
            panic!("a mesh")
        };
        // `redstone` and `floor` both sample `stone.jpg`, at 2 and 16 repeats.
        let redstone = mesh.materials[0].bump_map.as_ref().unwrap();
        let floor = mesh.materials[1].bump_map.as_ref().unwrap();
        assert_ne!(redstone.id(), floor.id());
        assert_eq!(redstone.borrow().repeat.x, 2.0);
        assert_eq!(floor.borrow().repeat.x, 16.0);
        assert_eq!(redstone.wrapping(), (Wrapping::Repeat, Wrapping::Repeat));
        let light_map = mesh.materials[0].light_map.as_ref().unwrap();
        assert_eq!(
            light_map.wrapping(),
            (Wrapping::ClampToEdge, Wrapping::ClampToEdge)
        );
        // The two bump maps that share a uuid are one texture.
        assert_eq!(
            mesh.materials[0].specular_map.as_ref().unwrap().id(),
            redstone.id()
        );
    }

    #[test]
    fn an_unported_key_is_refused_not_ignored() {
        let (mut json, dir) = lightmap_json();
        json["materials"][0]["normalMap"] = json!("x");
        let error = ObjectLoader::new().parse(&json, &dir).unwrap_err();
        assert!(error.to_string().contains("normalMap"), "{error}");

        let (mut json, dir) = lightmap_json();
        json["object"]["type"] = json!("SkinnedMesh");
        let error = ObjectLoader::new().parse(&json, &dir).unwrap_err();
        assert!(error.to_string().contains("SkinnedMesh"), "{error}");
    }
}
