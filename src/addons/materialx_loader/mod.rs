//! Port of `three.js/examples/jsm/loaders/MaterialXLoader.js` and the
//! `loaders/materialx/` modules behind it (`MaterialXDocument`,
//! `MaterialXLog`, `MaterialXUtils`, the compile registry, the node library
//! and the surface mappings): a MaterialX document becomes node materials.
//!
//! Ported from three.js r187 (5f610f5), MIT; see `LICENSE-three.js`.
//!
//! ```no_run
//! use three_rs::addons::materialx_loader::{MaterialXLoader, UvSpace};
//! let result = MaterialXLoader::new()
//!     .set_uv_space(UvSpace::TopLeft)
//!     .set_throw_on_errors(false)
//!     .load("examples/materialx/standard_surface_roughness_test.mtlx")
//!     .unwrap();
//! let (_name, _material) = result.materials.last().unwrap();
//! ```
//!
//! # What the port does differently
//!
//! - **Physical inputs without a node slot.** Three writes every surface
//!   input to a node slot of `MeshPhysicalNodeMaterial` (`specularIntensityNode`,
//!   `sheenNode`, `clearcoatNode`, `iridescenceNode`, `transmissionNode`,
//!   `thicknessNode`, …). The port's physical material has node slots for
//!   colour, opacity, roughness, metalness, normal, emissive and position,
//!   and plain numbers for the rest, so an input that reaches one of the
//!   number-only slots is written as its constant value — the same shading,
//!   since three's own default for each of those nodes is the uniform of the
//!   number. An input that reaches a number-only slot through a node graph
//!   is logged as [`LogCode::PortUnwired`] (a warning three does not have)
//!   and left at the material's default.
//! - **Matrix inputs** (`matrix33`, `matrix44`) and the matrix nodes
//!   (`transformmatrix`, `creatematrix`, `invertmatrix`), the hex-tiled
//!   images, the glTF texture nodes, `switch`, `range`, `remap`,
//!   `artistic_ior` and `.mtlx.zip` archives are not ported yet: a document
//!   that uses them logs `unsupported-node`, as three does for a category it
//!   does not know.
//! - **Vector displacement** moves along the normal only. Three moves it in
//!   tangent space when the geometry has a `tangent` attribute; the port has
//!   no MikkTSpace yet, so no glTF mesh it loads carries one, and three takes
//!   the same normal-only branch for such a mesh.
//! - **`interfaceValidator`** (`createStrictInterfaceValidator()`) only adds
//!   log entries in three and is not ported.
//! - **Material names.** `NodeMaterial.name` is a `&'static str` in the port,
//!   so the names three writes there are the keys of
//!   [`MaterialXResult::materials`] instead.
//! - **Textures load synchronously**, so there is no `waitForResources()`.

pub mod xml;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::error::Error;
use crate::loaders::TextureLoader;
use crate::materials::{MeshBasicNodeMaterial, Side};
use crate::math::Color;
use crate::nodes::materialx::{
    mx_fractal_noise_float, mx_fractal_noise_vec3, mx_heighttonormal, mx_hsvtorgb, mx_ifequal,
    mx_ifgreater, mx_ifgreatereq, mx_modulo, mx_place2d, mx_rgbtohsv, mx_rotate2d, mx_rotate3d,
    mx_srgb_texture_to_lin_rec709, mx_timer, mx_transform_uv, Place2dOrder,
};
use crate::nodes::node::Type;
use crate::nodes::tsl::{
    bitangent_local, bitangent_world, ceil, cross, distance, dot, exp, float, floor, fract, int,
    length, log, max, mix, normal_local, normal_world, position_local, position_world, sign, sqrt,
    tangent_local, tangent_world, texture_uv, transform_normal_to_view, uv, uv1, vec2, vec2_join,
    vec3, vec3_join, vec4, vec4_join,
};
use crate::nodes::NodeRef;
use crate::textures::{Texture, Wrapping};

use xml::XmlElement;

/// The UV space of a document's textures — `options.uvSpace`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UvSpace {
    /// `'bottom-left'`, three's default: MaterialX's own convention.
    #[default]
    BottomLeft,
    /// `'top-left'`: texture coordinates are flipped in `v` on the way in and
    /// on the way to the sampler.
    TopLeft,
}

/// How bad a [`LogEntry`] is — `entry.severity`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    /// `'error'`: with `throwOnErrors` on, the load fails.
    Error,
    /// `'warning'`.
    Warning,
}

/// `MaterialXLogCodes`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogCode {
    /// `unsupported-node`.
    UnsupportedNode,
    /// `ignored-surface-input`.
    IgnoredSurfaceInput,
    /// `missing-reference`.
    MissingReference,
    /// `missing-material`.
    MissingMaterial,
    /// `invalid-value`.
    InvalidValue,
    /// `texture-load-failed`.
    TextureLoadFailed,
    /// `unknown-input`.
    UnknownInput,
    /// `invalid-output-connection`.
    InvalidOutputConnection,
    /// `type-mismatch`.
    TypeMismatch,
    /// The port's own warning: a surface input reached a slot the port's
    /// physical material holds as a number, through a node graph. See the
    /// module docs.
    PortUnwired,
}

impl LogCode {
    /// The code's `label`.
    pub fn label(self) -> &'static str {
        match self {
            Self::UnsupportedNode => "unsupported-node",
            Self::IgnoredSurfaceInput => "ignored-surface-input",
            Self::MissingReference => "missing-reference",
            Self::MissingMaterial => "missing-material",
            Self::InvalidValue => "invalid-value",
            Self::TextureLoadFailed => "texture-load-failed",
            Self::UnknownInput => "unknown-input",
            Self::InvalidOutputConnection => "invalid-output-connection",
            Self::TypeMismatch => "type-mismatch",
            Self::PortUnwired => "port-unwired",
        }
    }

    /// The code's `severity`.
    pub fn severity(self) -> Severity {
        match self {
            Self::IgnoredSurfaceInput | Self::TextureLoadFailed | Self::PortUnwired => {
                Severity::Warning
            }
            _ => Severity::Error,
        }
    }
}

/// One entry of `MaterialXLog.entries`.
#[derive(Clone, Debug, PartialEq)]
pub struct LogEntry {
    /// `entry.code`, as a code.
    pub code: LogCode,
    /// `entry.severity`.
    pub severity: Severity,
    /// `entry.message`, three's wording.
    pub message: String,
    /// `entry.nodeName`.
    pub node_name: Option<String>,
}

/// What `parse()` resolves with: `{ materials, log, errors, warnings }`.
pub struct MaterialXResult {
    /// The materials in document order, keyed by the `surfacematerial` (or
    /// `nodegraph`) name three gives `material.name`. Three's object keeps
    /// the last of two materials with one name; so does this list's
    /// [`material`](Self::material).
    pub materials: Vec<(String, MeshBasicNodeMaterial)>,
    /// The translation log.
    pub log: Vec<LogEntry>,
}

impl MaterialXResult {
    /// `result.errors`.
    pub fn errors(&self) -> impl Iterator<Item = &LogEntry> {
        self.log.iter().filter(|e| e.severity == Severity::Error)
    }

    /// `result.warnings`.
    pub fn warnings(&self) -> impl Iterator<Item = &LogEntry> {
        self.log.iter().filter(|e| e.severity == Severity::Warning)
    }

    /// `result.materials[ name ]`.
    pub fn material(&self, name: &str) -> Option<&MeshBasicNodeMaterial> {
        self.materials
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|(_, m)| m)
    }
}

/// `MaterialXLoader`.
#[derive(Clone, Debug)]
pub struct MaterialXLoader {
    path: Option<PathBuf>,
    uv_space: UvSpace,
    material_name: Option<String>,
    throw_on_errors: bool,
}

impl Default for MaterialXLoader {
    fn default() -> Self {
        Self::new()
    }
}

impl MaterialXLoader {
    /// `new MaterialXLoader()`.
    pub fn new() -> Self {
        Self {
            path: None,
            uv_space: UvSpace::BottomLeft,
            material_name: None,
            throw_on_errors: true,
        }
    }

    /// `loader.setPath( path )` — the folder documents and their textures
    /// are read from.
    pub fn set_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.path = Some(path.into());
        self
    }

    /// `options.uvSpace`.
    pub fn set_uv_space(mut self, uv_space: UvSpace) -> Self {
        self.uv_space = uv_space;
        self
    }

    /// `options.materialName`: translate only this `surfacematerial`.
    pub fn set_material_name(mut self, name: impl Into<String>) -> Self {
        self.material_name = Some(name.into());
        self
    }

    /// `options.throwOnErrors` (default `true`).
    pub fn set_throw_on_errors(mut self, throw: bool) -> Self {
        self.throw_on_errors = throw;
        self
    }

    /// `loader.loadAsync( url, options )`: reads `path + url` and resolves
    /// textures against the loader's path, or the document's folder when no
    /// path is set (`getResourcePath()`).
    pub fn load(&self, url: impl AsRef<Path>) -> Result<MaterialXResult, Error> {
        let url = url.as_ref();
        let file = match &self.path {
            Some(path) => path.join(url),
            None => url.to_path_buf(),
        };
        let text = String::from_utf8_lossy(&crate::io::read(&file)?).into_owned();
        let resources = match &self.path {
            Some(path) => path.clone(),
            None => url.parent().map(Path::to_path_buf).unwrap_or_default(),
        };
        self.parse_with(&text, resources)
    }

    /// `loader.parse( text, options )`, textures resolved against the
    /// loader's path.
    pub fn parse(&self, text: &str) -> Result<MaterialXResult, Error> {
        self.parse_with(text, self.path.clone().unwrap_or_default())
    }

    fn parse_with(&self, text: &str, resources: PathBuf) -> Result<MaterialXResult, Error> {
        let root = xml::parse(text).map_err(|reason| Error::MaterialX { reason })?;
        let mut document = Document::new(&root, resources, self.uv_space);
        let materials = document.compile_materials(self.material_name.as_deref());
        let result = MaterialXResult {
            materials,
            log: document.log,
        };
        let errors: Vec<&LogEntry> = result.errors().collect();
        if self.throw_on_errors && !errors.is_empty() {
            let details: Vec<&str> = errors.iter().map(|e| e.message.as_str()).collect();
            return Err(Error::MaterialX {
                reason: format!(
                    "MaterialX translation failed with {} error(s). {}",
                    errors.len(),
                    details.join(" ")
                ),
            });
        }
        Ok(result)
    }
}

// ---------------------------------------------------------------------------
// values
// ---------------------------------------------------------------------------

/// A translated value: the node, and the constant behind it where three's
/// `getConstNumber()` (a number) or the port's number-only slots (any
/// literal) can read one.
#[derive(Clone)]
struct MxValue {
    node: NodeRef,
    /// `getConstNumber( node )`: set for `float` and `integer` literals only,
    /// as three's walk finds a number only on those.
    number: Option<f64>,
    /// The literal's components, for any literal type.
    literal: Option<Vec<f64>>,
}

impl MxValue {
    fn node(node: NodeRef) -> Self {
        Self {
            node,
            number: None,
            literal: None,
        }
    }

    fn float(v: f64) -> Self {
        Self {
            node: float(v),
            number: Some(v),
            literal: Some(vec![v]),
        }
    }

    fn with_node(&self, node: NodeRef) -> Self {
        Self {
            node,
            number: self.number,
            literal: self.literal.clone(),
        }
    }

    /// `isConstNear( node, target )`.
    fn is_near(&self, target: f64) -> bool {
        self.number.is_some_and(|v| (v - target).abs() <= 1e-6)
    }

    fn color(&self) -> Option<Color> {
        match self.literal.as_deref() {
            Some([r, g, b, ..]) => Some(Color::new(*r, *g, *b)),
            Some([v]) => Some(Color::new(*v, *v, *v)),
            _ => None,
        }
    }

    fn scalar(&self) -> Option<f64> {
        self.literal.as_deref().and_then(|l| l.first().copied())
    }
}

/// `isMeaningfulNode( node, target )` over an optional input.
fn meaningful(v: Option<&MxValue>, target: f64) -> bool {
    v.is_some_and(|v| !v.is_near(target))
}

fn type_of(name: &str) -> Option<Type> {
    Some(match name {
        "integer" => Type::I32,
        "float" => Type::F32,
        "vector2" => Type::Vec2,
        "vector3" | "color3" => Type::Vec3,
        "vector4" | "color4" => Type::Vec4,
        _ => return None,
    })
}

fn output_channel(out: &str) -> Option<usize> {
    Some(match out {
        "outx" | "outr" => 0,
        "outy" | "outg" => 1,
        "outz" | "outb" => 2,
        "outw" | "outa" => 3,
        _ => return None,
    })
}

/// `toBooleanNode( node )`.
fn to_boolean(node: NodeRef) -> NodeRef {
    if node.ty() == Type::Bool {
        node
    } else {
        node.not_equal(float(0.0))
    }
}

fn component_count(ty: &str) -> usize {
    match ty {
        "vector2" => 2,
        "vector3" | "color3" => 3,
        _ => 4,
    }
}

fn join(ty: &str, parts: Vec<NodeRef>) -> NodeRef {
    match ty {
        "vector2" => vec2_join(parts),
        "vector3" | "color3" => vec3_join(parts),
        _ => vec4_join(parts),
    }
}

fn wrapping(mode: &str) -> Wrapping {
    match mode {
        "constant" | "clamp" => Wrapping::ClampToEdge,
        "mirror" => Wrapping::MirroredRepeat,
        _ => Wrapping::Repeat,
    }
}

/// `resolveTextureAddressMode( value )`.
fn resolve_address_mode(value: Option<&str>) -> Option<String> {
    let Some(value) = value.filter(|v| !v.is_empty()) else {
        return Some("periodic".into());
    };
    let mode = value.trim().to_lowercase();
    matches!(mode.as_str(), "constant" | "clamp" | "periodic" | "mirror").then_some(mode)
}

fn parse_numbers(value: &str) -> Vec<f64> {
    value
        .trim()
        .split([',', '|', ' ', '\t', '\n', '\r'])
        .filter(|v| !v.is_empty())
        .map(|v| v.trim().parse::<f64>().unwrap_or(f64::NAN))
        .collect()
}

// ---------------------------------------------------------------------------
// the document
// ---------------------------------------------------------------------------

struct Element {
    tag: String,
    attributes: Vec<(String, String)>,
    parent: Option<usize>,
    children: Vec<usize>,
    path: Option<String>,
    cache: Option<MxValue>,
}

/// `MaterialXDocument`, its `MaterialXNode`s held in one list.
struct Document {
    elements: Vec<Element>,
    by_path: HashMap<String, usize>,
    resources: PathBuf,
    uv_space: UvSpace,
    textures: HashMap<String, Texture>,
    log: Vec<LogEntry>,
}

impl Document {
    fn new(root: &XmlElement, resources: PathBuf, uv_space: UvSpace) -> Self {
        let mut document = Self {
            elements: Vec::new(),
            by_path: HashMap::new(),
            resources,
            uv_space,
            textures: HashMap::new(),
            log: Vec::new(),
        };
        document.add(root, None, None);
        document
    }

    /// `parseMaterialXNodeTree()`.
    fn add(&mut self, xml: &XmlElement, parent: Option<usize>, parent_path: Option<&str>) -> usize {
        let name = xml.attribute("name");
        let path = match (parent_path, name) {
            (Some(p), Some(n)) if !p.is_empty() => Some(format!("{p}/{n}")),
            (_, Some(n)) => Some(n.to_string()),
            _ => None,
        };
        let index = self.elements.len();
        self.elements.push(Element {
            tag: xml.name.clone(),
            attributes: xml.attributes.clone(),
            parent,
            children: Vec::new(),
            path: path.clone(),
            cache: None,
        });
        if let Some(path) = &path {
            self.by_path.insert(path.clone(), index);
        }
        for child in &xml.children {
            let c = self.add(child, Some(index), path.as_deref());
            self.elements[index].children.push(c);
        }
        index
    }

    fn log(&mut self, code: LogCode, message: String, node: Option<&str>) {
        self.log.push(LogEntry {
            code,
            severity: code.severity(),
            message,
            node_name: node.map(str::to_string),
        });
    }

    fn tag(&self, i: usize) -> &str {
        &self.elements[i].tag
    }

    /// `getAttribute( name )`, with the root's default `colorspace`.
    fn attr(&self, i: usize, name: &str) -> Option<&str> {
        let e = &self.elements[i];
        let v = e
            .attributes
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str());
        if v.is_none() && e.tag == "materialx" && name == "colorspace" {
            return Some("lin_rec709");
        }
        v
    }

    fn name(&self, i: usize) -> String {
        self.attr(i, "name").unwrap_or_default().to_string()
    }

    fn recursive_attr(&self, i: usize, name: &str) -> Option<&str> {
        let mut cursor = Some(i);
        while let Some(c) = cursor {
            if let Some(v) = self.elements[c]
                .attributes
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.as_str())
            {
                return Some(v);
            }
            cursor = self.elements[c].parent;
        }
        None
    }

    fn root(&self, mut i: usize) -> usize {
        while let Some(p) = self.elements[i].parent {
            i = p;
        }
        i
    }

    /// `get referencePath()`.
    fn reference_path(&self, i: usize) -> Option<String> {
        if let (Some(graph), Some(output)) = (self.attr(i, "nodegraph"), self.attr(i, "output")) {
            return Some(format!("{graph}/{output}"));
        }
        let node_name = self.attr(i, "nodename");
        let scoped = node_name.or(self.attr(i, "interfacename"))?;
        let mut cursor = Some(i);
        while let Some(c) = cursor {
            if self.tag(c) == "nodegraph" {
                let path = self.elements[c].path.as_deref().unwrap_or("null");
                return Some(format!("{path}/{scoped}"));
            }
            cursor = self.elements[c].parent;
        }
        node_name.map(str::to_string)
    }

    fn is_const(&self, i: usize) -> bool {
        self.tag(i) == "input"
            && self.attr(i, "value").is_some()
            && self.attr(i, "type") != Some("filename")
    }

    fn value_string(&self, i: usize) -> String {
        self.attr(i, "value").unwrap_or_default().trim().to_string()
    }

    fn child(&self, i: usize, name: &str) -> Option<usize> {
        self.elements[i]
            .children
            .iter()
            .copied()
            .find(|&c| self.attr(c, "name") == Some(name))
    }

    /// `getNodeByName( name )`.
    fn input(&mut self, i: usize, name: &str) -> Option<MxValue> {
        let c = self.child(i, name)?;
        let out = self.attr(c, "output").map(str::to_string);
        Some(self.get_node(c, out.as_deref()))
    }

    fn input_value(&self, i: usize, name: &str) -> Option<String> {
        self.child(i, name)
            .and_then(|c| self.attr(c, "value"))
            .map(str::to_string)
    }

    /// `compileContext.getTexcoordNode( index )`.
    fn texcoord(&self, index: usize) -> NodeRef {
        let uv = if index == 1 { uv1() } else { uv() };
        self.to_bottom_left(uv)
    }

    /// `mxToBottomLeftUvSpace` / `mxFromBottomLeftUvSpace`.
    fn to_bottom_left(&self, uv: NodeRef) -> NodeRef {
        match self.uv_space {
            UvSpace::BottomLeft => uv,
            UvSpace::TopLeft => vec2_join(vec![uv.element(0), float(1.0).sub(uv.element(1))]),
        }
    }

    /// `MaterialXNode.getNode( out )`.
    fn get_node(&mut self, i: usize, out: Option<&str>) -> MxValue {
        if out.is_none() {
            if let Some(cached) = &self.elements[i].cache {
                return cached.clone();
            }
        }
        let tag = self.tag(i).to_string();
        if matches!(tag.as_str(), "separate2" | "separate3" | "separate4") {
            if let Some(out) = out {
                let input = self.input(i, "in").map_or_else(|| float(0.0), |v| v.node);
                return MxValue::node(input.element(output_channel(out).unwrap_or(0)));
            }
        }
        let ty = self.attr(i, "type").map(str::to_string);
        let channel = (tag != "input" && tag != "gltf_colorimage")
            .then(|| out.and_then(output_channel))
            .flatten();
        let name = self.name(i);

        let mut value = if self.is_const(i) {
            self.literal(i, ty.as_deref().unwrap_or_default())
        } else if let Some(reference) = self.reference_path(i) {
            let mut out = out.map(str::to_string);
            if tag == "output" && out.is_none() {
                out = self.attr(i, "output").map(str::to_string);
            }
            let requested = if tag == "input"
                && self.attr(i, "nodegraph").is_some()
                && self.attr(i, "output").is_some()
            {
                None
            } else {
                out
            };
            match self.by_path.get(&reference).copied() {
                Some(target) => self.get_node(target, requested.as_deref()),
                None => {
                    self.log(
                        LogCode::MissingReference,
                        format!("Missing MaterialX reference \"{reference}\" from \"{name}\"."),
                        Some(&name),
                    );
                    MxValue::float(0.0)
                }
            }
        } else if tag == "input" && name == "texcoord" && ty.as_deref() == Some("vector2") {
            let index = self
                .attr(i, "defaultgeomprop")
                .and_then(|p| p.strip_prefix("UV"))
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
            MxValue::node(self.texcoord(index))
        } else {
            match self.compile(i, out) {
                Some(v) => v,
                None => {
                    self.log(
                        LogCode::UnsupportedNode,
                        format!("Unsupported MaterialX node category \"{tag}\" on \"{name}\"."),
                        Some(&name),
                    );
                    MxValue::float(0.0)
                }
            }
        };

        if let Some(ch) = channel {
            value = value.with_node(value.node.element(ch));
        }
        let resolved = if channel.is_some() {
            Some("float")
        } else {
            ty.as_deref()
        };
        match resolved {
            Some("boolean") => value = MxValue::node(to_boolean(value.node)),
            Some("string") | Some("multioutput") | None => {}
            Some(other) => match type_of(other) {
                Some(t) => value = value.with_node(value.node.to(t)),
                None => {
                    self.log(
                        LogCode::InvalidValue,
                        format!("Unexpected type \"{other}\" on node \"{name}\"."),
                        Some(&name),
                    );
                    value = MxValue::float(0.0);
                }
            },
        }
        self.elements[i].cache = Some(value.clone());
        value
    }

    /// The constant branch of `getNode()`.
    fn literal(&mut self, i: usize, ty: &str) -> MxValue {
        let text = self.value_string(i);
        match ty {
            "boolean" => {
                let v = matches!(text.to_lowercase().as_str(), "true" | "1");
                MxValue::node(NodeRef::from(v))
            }
            "string" => MxValue::node(float(0.0)),
            "matrix33" | "matrix44" => {
                let name = self.name(i);
                self.log(
                    LogCode::UnsupportedNode,
                    format!("Unsupported MaterialX node category \"{ty}\" on \"{name}\"."),
                    Some(&name),
                );
                MxValue::float(0.0)
            }
            _ => {
                let v = parse_numbers(&text);
                let at = |k: usize| -> f64 {
                    match v.len() {
                        0 => 0.0,
                        1 => v[0],
                        _ => v.get(k).copied().unwrap_or(0.0),
                    }
                };
                let node = match ty {
                    "integer" => int(at(0) as i64),
                    "float" => float(at(0)),
                    "vector2" => vec2(at(0), at(1)),
                    "vector3" | "color3" => vec3(at(0), at(1), at(2)),
                    "vector4" | "color4" => vec4(at(0), at(1), at(2), at(3)),
                    _ => return MxValue::float(0.0),
                };
                let number = matches!(ty, "integer" | "float").then(|| at(0));
                MxValue {
                    node,
                    number,
                    literal: Some(v),
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // the compile registry
    // -----------------------------------------------------------------------

    /// `compileNodeFromRegistry( nodeX, out, compileContext )`.
    fn compile(&mut self, i: usize, out: Option<&str>) -> Option<MxValue> {
        let _ = out;
        let tag = self.tag(i).to_string();
        let ty = self.attr(i, "type").unwrap_or_default().to_string();
        let v = match tag.as_str() {
            "convert" => self.compile_convert(i, &ty),
            "constant" => return self.input(i, "value"),
            "clamp" => {
                let x = self.input_or(i, "in", || float(0.0));
                let lo = self.input_or(i, "low", || float(0.0));
                let hi = self.input_or(i, "high", || float(1.0));
                x.max(lo).min(hi)
            }
            "normalize" => {
                let x = self.input_or(i, "in", || float(0.0));
                x.normalize()
            }
            "position" => self.space_input(i, position_local(), position_world()),
            "normal" => self
                .space_input(i, normal_local(), normal_world())
                .normalize(),
            "tangent" => self
                .space_input(i, tangent_local(), tangent_world())
                .normalize(),
            "bitangent" => self
                .space_input(i, bitangent_local(), bitangent_world())
                .normalize(),
            "texcoord" => {
                let index = self
                    .input_value(i, "index")
                    .and_then(|v| v.trim().parse().ok())
                    .unwrap_or(0);
                self.texcoord(index)
            }
            "image" => self.compile_image(i, &ty, false),
            "tiledimage" => self.compile_image(i, &ty, true),
            _ => {
                if ty == "boolean" {
                    let (d1, d2) = (if tag == "ifequal" { 0.0 } else { 1.0 }, 0.0);
                    let v1 = self.input_or(i, "value1", || float(d1));
                    let v2 = self.input_or(i, "value2", || float(d2));
                    match tag.as_str() {
                        "ifgreater" => return Some(MxValue::node(v1.greater_than(v2))),
                        "ifgreatereq" => return Some(MxValue::node(v1.greater_than_equal(v2))),
                        "ifequal" => return Some(MxValue::node(v1.equal(v2))),
                        _ => {}
                    }
                }
                return self.compile_library(i, &tag, &ty).map(MxValue::node);
            }
        };
        Some(MxValue::node(v))
    }

    fn input_or(&mut self, i: usize, name: &str, default: impl FnOnce() -> NodeRef) -> NodeRef {
        self.input(i, name).map_or_else(default, |v| v.node)
    }

    /// `compileSpaceInputNode()`.
    fn space_input(&self, i: usize, object: NodeRef, world: NodeRef) -> NodeRef {
        let raw = self
            .input_value(i, "space")
            .or_else(|| self.attr(i, "space").map(str::to_string));
        let space = raw.map(|s| s.trim().to_lowercase()).unwrap_or_default();
        if space == "world" {
            world
        } else {
            object
        }
    }

    /// `compileConvertNode()`.
    fn compile_convert(&mut self, i: usize, ty: &str) -> NodeRef {
        let input = self.input_or(i, "in", || float(0.0));
        let in_ty = self
            .child(i, "in")
            .and_then(|c| self.attr(c, "type"))
            .unwrap_or_default()
            .to_string();
        let scalar = |t: &str| matches!(t, "boolean" | "integer" | "float");
        let vector = |t: &str| matches!(t, "vector2" | "vector3" | "vector4" | "color3" | "color4");
        let class = |n: NodeRef| match type_of(ty) {
            Some(t) => n.to(t),
            None => n.to(Type::F32),
        };
        if ty == "boolean" {
            return to_boolean(input);
        }
        if in_ty == "boolean" {
            let mask = to_boolean(input).select(float(1.0), float(0.0));
            if vector(ty) {
                return join(ty, vec![mask; component_count(ty)]);
            }
            return class(mask);
        }
        if scalar(&in_ty) && vector(ty) {
            return join(ty, vec![input; component_count(ty)]);
        }
        if vector(&in_ty) && scalar(ty) {
            return class(input.element(0));
        }
        class(input)
    }

    /// `MaterialXNode.getTexture()` for the `file` input `f` of image node `i`.
    fn texture(&mut self, i: usize, f: usize) -> Texture {
        let prefix = self.recursive_attr(f, "fileprefix").unwrap_or_default();
        let uri = format!("{prefix}{}", self.attr(f, "value").unwrap_or_default());
        let mut modes = [String::new(), String::new()];
        for (k, input) in ["uaddressmode", "vaddressmode"].iter().enumerate() {
            let raw = self.input_value(i, input);
            modes[k] = match resolve_address_mode(raw.as_deref()) {
                Some(mode) => mode,
                None => {
                    let name = self.name(i);
                    self.log(
                        LogCode::InvalidValue,
                        format!(
                            "Unsupported texture address mode \"{}\" on input \"{input}\". Expected constant, clamp, periodic, or mirror.",
                            raw.unwrap_or_default()
                        ),
                        Some(&name),
                    );
                    "periodic".into()
                }
            };
        }
        let resolved = self.resources.join(&uri);
        let key = format!("{}|{}|{}", resolved.display(), modes[0], modes[1]);
        if let Some(texture) = self.textures.get(&key) {
            return texture.clone();
        }
        let texture = match TextureLoader::new().load(&resolved) {
            Ok(texture) => texture,
            Err(_) => {
                let name = self.name(f);
                self.log(
                    LogCode::TextureLoadFailed,
                    format!("Failed to load texture \"{uri}\"."),
                    Some(&name),
                );
                Texture::new(1, 1, None)
            }
        };
        texture.set_flip_y(false);
        texture.set_wrapping(wrapping(&modes[0]), wrapping(&modes[1]));
        self.textures.insert(key, texture.clone());
        texture
    }

    /// `compileImageLikeNode()` and `compileTiledImageNode()`.
    fn compile_image(&mut self, i: usize, ty: &str, tiled: bool) -> NodeRef {
        let file = self.child(i, "file");
        let uv = self
            .input(i, "texcoord")
            .map_or_else(|| self.texcoord(0), |v| v.node);
        let zero = match ty {
            "vector2" => vec2(0.0, 0.0),
            "vector3" | "color3" => vec3(0.0, 0.0, 0.0),
            "vector4" | "color4" => vec4(0.0, 0.0, 0.0, 0.0),
            _ => float(0.0),
        };
        let default = self.input(i, "default").map_or(zero, |v| v.node);
        let default = match ty {
            "vector2" => vec4_join(vec![default, float(0.0), float(1.0)]),
            "vector3" | "color3" => vec4_join(vec![default, float(1.0)]),
            "vector4" | "color4" => default.to(Type::Vec4),
            _ => vec4_join(vec![default, float(0.0), float(0.0), float(1.0)]),
        };
        let Some(file) = file else {
            return default;
        };
        let texture = self.texture(i, file);
        let uv = if tiled {
            let tiling = self.input_or(i, "uvtiling", || vec2(1.0, 1.0));
            let offset = self.input_or(i, "uvoffset", || vec2(0.0, 0.0));
            mx_transform_uv(tiling, offset, uv)
        } else {
            uv
        };
        let uv = self.to_bottom_left(uv);
        let mut node = texture_uv(&texture, uv.clone());
        let modes: Vec<Option<String>> = ["uaddressmode", "vaddressmode"]
            .iter()
            .map(|m| resolve_address_mode(self.input_value(i, m).as_deref()))
            .collect();
        let mut outside: Option<NodeRef> = None;
        for (k, mode) in modes.iter().enumerate() {
            if mode.as_deref() == Some("constant") {
                let c = uv.element(k);
                let o = c.less_than(0.0).or(c.greater_than(1.0));
                outside = Some(match outside {
                    Some(prev) => prev.or(o),
                    None => o,
                });
            }
        }
        if let Some(outside) = outside {
            node = outside.select(default, node);
        }
        let source = self.attr(file, "colorspace").map(str::to_string);
        let root = self.root(i);
        let target = self.attr(root, "colorspace").map(str::to_string);
        if let (Some(source), Some(target)) = (source, target) {
            if source == "srgb_texture" && target == "lin_rec709" {
                node = mx_srgb_texture_to_lin_rec709(node);
            }
        }
        node
    }

    /// The node library (`MtlXLibrary`), for the categories the port has.
    fn compile_library(&mut self, i: usize, tag: &str, ty: &str) -> Option<NodeRef> {
        use Def::*;
        let params: &[(&str, Def)] = match tag {
            "add" | "subtract" | "min" | "max" | "dotproduct" | "distance" => {
                &[("in1", F(0.0)), ("in2", F(0.0))]
            }
            "multiply" | "divide" | "modulo" | "power" => &[("in1", F(0.0)), ("in2", F(1.0))],
            "absval" | "sign" | "floor" | "ceil" | "sin" | "cos" | "sqrt" | "exp" | "fract"
            | "magnitude" | "length" => &[("in", F(0.0))],
            "ln" => &[("in", F(1.0))],
            "crossproduct" => &[("in1", V3(0.0, 0.0, 0.0)), ("in2", V3(0.0, 0.0, 0.0))],
            "mix" => &[("bg", F(0.0)), ("fg", F(0.0)), ("mix", F(0.0))],
            "combine2" => &[("in1", F(0.0)), ("in2", F(0.0))],
            "combine3" => &[("in1", F(0.0)), ("in2", F(0.0)), ("in3", F(0.0))],
            "combine4" => &[
                ("in1", F(0.0)),
                ("in2", F(0.0)),
                ("in3", F(0.0)),
                ("in4", F(0.0)),
            ],
            "extract" => &[("in", F(0.0)), ("index", I(0))],
            "separate2" => &[("in", V2(0.0, 0.0))],
            "separate3" => &[("in", V3(0.0, 0.0, 0.0))],
            "separate4" => &[("in", V4(0.0, 0.0, 0.0, 0.0))],
            "time" => &[],
            "ifgreater" | "ifgreatereq" => &[
                ("value1", F(1.0)),
                ("value2", F(0.0)),
                ("in1", F(0.0)),
                ("in2", F(0.0)),
            ],
            "ifequal" => &[
                ("value1", F(0.0)),
                ("value2", F(0.0)),
                ("in1", F(0.0)),
                ("in2", F(0.0)),
            ],
            "rotate2d" => &[("in", V2(0.0, 0.0)), ("amount", F(0.0))],
            "rotate3d" => &[
                ("in", V3(0.0, 0.0, 0.0)),
                ("amount", F(0.0)),
                ("axis", V3(0.0, 1.0, 0.0)),
            ],
            "heighttonormal" => &[("in", F(0.0)), ("scale", F(1.0)), ("texcoord", Uv)],
            "place2d" => &[
                ("texcoord", V2(0.0, 0.0)),
                ("pivot", V2(0.0, 0.0)),
                ("scale", V2(1.0, 1.0)),
                ("rotate", F(0.0)),
                ("offset", V2(0.0, 0.0)),
                ("operationorder", I(0)),
            ],
            "normalmap" => &[
                ("in", V3(0.5, 0.5, 1.0)),
                ("scale", F(1.0)),
                ("normal", NormalWorld),
                ("tangent", TangentWorld),
                ("bitangent", BitangentWorld),
            ],
            "fractal3d" => &[
                ("position", PositionLocal),
                ("octaves", I(3)),
                ("lacunarity", F(2.0)),
                ("diminish", F(0.5)),
                ("amplitude", F(1.0)),
            ],
            "rgbtohsv" | "hsvtorgb" => &[("in", V3(0.0, 0.0, 0.0))],
            _ => return None,
        };
        let mut a: Vec<NodeRef> = Vec::with_capacity(params.len());
        let mut extract_index = 0usize;
        for (name, def) in params {
            if let Some(v) = self.input(i, name) {
                if tag == "extract" && *name == "index" {
                    extract_index = v.scalar().unwrap_or(0.0).max(0.0) as usize;
                }
                a.push(v.node);
                continue;
            }
            a.push(match def {
                F(v) => float(*v),
                I(v) => int(*v),
                V2(x, y) => vec2(*x, *y),
                V3(x, y, z) => vec3(*x, *y, *z),
                V4(x, y, z, w) => vec4(*x, *y, *z, *w),
                PositionLocal => position_local(),
                NormalWorld => normal_world(),
                TangentWorld => tangent_world(),
                BitangentWorld => bitangent_world(),
                Uv => self.texcoord(0),
            });
        }
        let a0 = || a[0].clone();
        Some(match tag {
            "add" => a[0].add(&a[1]),
            "subtract" => a[0].sub(&a[1]),
            "multiply" => a[0].mul(&a[1]),
            "divide" => a[0].div(&a[1]),
            "modulo" => mx_modulo(a0(), a[1].clone()),
            "power" => a[0].pow(&a[1]),
            "min" => a[0].min(&a[1]),
            "max" => max(a0(), a[1].clone()),
            "dotproduct" => dot(a0(), a[1].clone()),
            "distance" => distance(a0(), a[1].clone()),
            "crossproduct" => cross(a0(), a[1].clone()),
            "absval" => a[0].abs(),
            "sign" => sign(a0()),
            "floor" => floor(a0()),
            "ceil" => ceil(a0()),
            "sin" => a[0].sin(),
            "cos" => a[0].cos(),
            "sqrt" => sqrt(a0()),
            "exp" => exp(a0()),
            "ln" => log(a0()),
            "fract" => fract(a0()),
            "magnitude" | "length" => length(a0()),
            "mix" => mix(a0(), a[1].clone(), a[2].clone()),
            "combine2" => vec2_join(a.clone()),
            "combine3" => vec3_join(a.clone()),
            "combine4" => vec4_join(a.clone()),
            "extract" => a[0].element(extract_index),
            "separate2" | "separate3" | "separate4" => a[0].element(0),
            "time" => mx_timer(),
            "ifgreater" => mx_ifgreater(a0(), a[1].clone(), a[2].clone(), a[3].clone()),
            "ifgreatereq" => mx_ifgreatereq(a0(), a[1].clone(), a[2].clone(), a[3].clone()),
            "ifequal" => mx_ifequal(a0(), a[1].clone(), a[2].clone(), a[3].clone()),
            "rotate2d" => mx_rotate2d(a0(), a[1].clone()),
            "rotate3d" => mx_rotate3d(a0(), a[1].clone(), a[2].clone()),
            "heighttonormal" => mx_heighttonormal(a0(), a[1].clone(), a[2].clone()),
            "place2d" => mx_place2d(
                a0(),
                a[1].clone(),
                a[2].clone(),
                a[3].clone(),
                a[4].clone(),
                Place2dOrder::Node(a[5].clone()),
            ),
            "normalmap" => mx_normalmap(&a[0], &a[1], &a[2], &a[3], &a[4]),
            "fractal3d" => {
                if matches!(ty, "vector3" | "color3") {
                    mx_fractal_noise_vec3(
                        a0(),
                        a[1].clone(),
                        a[2].clone(),
                        a[3].clone(),
                        a[4].to(Type::Vec3),
                    )
                } else {
                    mx_fractal_noise_float(
                        a0(),
                        a[1].clone(),
                        a[2].clone(),
                        a[3].clone(),
                        a[4].clone(),
                    )
                }
            }
            "rgbtohsv" => mx_rgbtohsv(a0()),
            "hsvtorgb" => mx_hsvtorgb(a0()),
            _ => unreachable!("every library category above is built"),
        })
    }

    // -----------------------------------------------------------------------
    // materials
    // -----------------------------------------------------------------------

    /// `toMaterials( materialName )`.
    fn compile_materials(
        &mut self,
        material_name: Option<&str>,
    ) -> Vec<(String, MeshBasicNodeMaterial)> {
        let root = 0;
        let children = self.elements[root].children.clone();
        let surfaces: Vec<usize> = children
            .iter()
            .copied()
            .filter(|&c| self.tag(c) == "surfacematerial")
            .collect();
        let selected: Vec<usize> = match material_name {
            Some(wanted) => {
                let s: Vec<usize> = surfaces
                    .iter()
                    .copied()
                    .filter(|&c| self.attr(c, "name") == Some(wanted))
                    .collect();
                if s.is_empty() {
                    self.log(
                        LogCode::MissingMaterial,
                        format!("Could not find surfacematerial named \"{wanted}\"."),
                        None,
                    );
                }
                s
            }
            None => surfaces,
        };
        let mut materials = Vec::new();
        for s in selected {
            let material = self.compile_physical_material(s);
            materials.push((self.name(s), material));
        }
        if materials.is_empty() {
            for c in children {
                if self.tag(c) == "nodegraph" {
                    let mut material = MeshBasicNodeMaterial::new();
                    let out = self.elements[c]
                        .children
                        .iter()
                        .rev()
                        .copied()
                        .find(|&o| self.attr(o, "name") == Some("out"));
                    if let Some(out) = out {
                        material.color_node = Some(self.get_node(out, None).node);
                    }
                    materials.push((self.name(c), material));
                }
            }
        }
        materials
    }

    /// `toPhysicalMaterial()`.
    fn compile_physical_material(&mut self, s: usize) -> MeshBasicNodeMaterial {
        let mut material = MeshBasicNodeMaterial::physical(Color::new(1.0, 1.0, 1.0), 1.0, 0.0);
        for input in self.elements[s].children.clone() {
            let shader = match self.reference_path(input) {
                Some(path) => self.by_path.get(&path).copied(),
                None => None,
            };
            let Some(shader) = shader else {
                let name = self.name(input);
                let reference = self
                    .reference_path(input)
                    .or_else(|| self.attr(input, "nodename").map(str::to_string))
                    .unwrap_or_else(|| "(unknown)".into());
                self.log(
                    LogCode::MissingReference,
                    format!("Missing MaterialX reference \"{reference}\" from \"{name}\"."),
                    Some(&name),
                );
                continue;
            };
            self.set_material(shader, &mut material);
        }
        material
    }

    /// `setMaterial( material )`.
    fn set_material(&mut self, shader: usize, material: &mut MeshBasicNodeMaterial) {
        let tag = self.tag(shader).to_string();
        let name = self.name(shader);
        if !matches!(
            tag.as_str(),
            "standard_surface" | "gltf_pbr" | "open_pbr_surface" | "displacement"
        ) {
            self.log(
                LogCode::UnsupportedNode,
                format!("Unsupported MaterialX node category \"{tag}\" on \"{name}\"."),
                Some(&name),
            );
            return;
        }
        let mut inputs = Inputs::default();
        for c in self.elements[shader].children.clone() {
            let input_name = self.name(c);
            let out = self.attr(c, "output").map(str::to_string);
            let value = self.get_node(c, out.as_deref());
            let ty = self.attr(c, "type").unwrap_or_default().to_string();
            inputs.set(input_name, value, ty);
        }
        let mut target = Target {
            m: material,
            log: &mut self.log,
            node: &name,
        };
        match tag.as_str() {
            "standard_surface" => apply_standard_surface(&mut target, &inputs),
            "gltf_pbr" => apply_gltf_pbr(&mut target, &inputs),
            "open_pbr_surface" => apply_open_pbr(&mut target, &inputs),
            _ => apply_displacement(&mut target, &inputs),
        }
    }
}

/// A node-library parameter's default.
enum Def {
    F(f64),
    I(i64),
    V2(f64, f64),
    V3(f64, f64, f64),
    V4(f64, f64, f64, f64),
    PositionLocal,
    NormalWorld,
    TangentWorld,
    BitangentWorld,
    /// `UV_FALLBACK_CATEGORIES`: the document's default texture coordinate.
    Uv,
}

/// The node library's `mx_normalmap`.
fn mx_normalmap(
    value: &NodeRef,
    scale: &NodeRef,
    normal: &NodeRef,
    tangent: &NodeRef,
    bitangent: &NodeRef,
) -> NodeRef {
    let map = vec3_join(vec![value.element(0), value.element(1), value.element(2)]);
    let decoded = map.mul(2.0).sub(vec3(1.0, 1.0, 1.0));
    let safe = dot(map.clone(), map)
        .equal(0.0)
        .select(vec3(0.0, 0.0, 1.0), decoded);
    let scale = scale.to(Type::Vec2);
    tangent
        .mul(safe.element(0).mul(scale.element(0)))
        .add(bitangent.mul(safe.element(1).mul(scale.element(1))))
        .add(normal.mul(safe.element(2)))
        .normalize()
}

// ---------------------------------------------------------------------------
// surface mappings
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Inputs {
    values: Vec<(String, MxValue, String)>,
}

impl Inputs {
    fn set(&mut self, name: String, value: MxValue, ty: String) {
        if let Some(slot) = self.values.iter_mut().find(|(n, _, _)| *n == name) {
            *slot = (name, value, ty);
        } else {
            self.values.push((name, value, ty));
        }
    }

    fn get(&self, name: &str) -> Option<&MxValue> {
        self.values
            .iter()
            .find(|(n, _, _)| n == name)
            .map(|(_, v, _)| v)
    }

    fn ty(&self, name: &str) -> Option<&str> {
        self.values
            .iter()
            .find(|(n, _, _)| n == name)
            .map(|(_, _, t)| t.as_str())
    }

    fn node(&self, name: &str) -> Option<NodeRef> {
        self.get(name).map(|v| v.node.clone())
    }
}

/// The material a mapping writes, and the log it reports to.
struct Target<'a> {
    m: &'a mut MeshBasicNodeMaterial,
    log: &'a mut Vec<LogEntry>,
    node: &'a str,
}

impl Target<'_> {
    fn warn(&mut self, code: LogCode, message: String) {
        self.log.push(LogEntry {
            code,
            severity: code.severity(),
            message,
            node_name: Some(self.node.to_string()),
        });
    }

    /// A three node slot the port holds as a number.
    fn number(
        &mut self,
        slot: &str,
        v: &MxValue,
        set: impl FnOnce(&mut MeshBasicNodeMaterial, f64),
    ) {
        match v.scalar() {
            Some(x) if v.literal.as_ref().is_some_and(|l| l.len() == 1) => set(&mut *self.m, x),
            _ => self.unwired(slot),
        }
    }

    /// A three colour node slot the port holds as a `Color`.
    fn color(
        &mut self,
        slot: &str,
        v: &MxValue,
        set: impl FnOnce(&mut MeshBasicNodeMaterial, Color),
    ) {
        match v.color() {
            Some(c) => set(&mut *self.m, c),
            None => self.unwired(slot),
        }
    }

    fn unwired(&mut self, slot: &str) {
        self.warn(
            LogCode::PortUnwired,
            format!(
                "{slot} is driven by a node graph, but the port's physical material holds it as a number; left at its default."
            ),
        );
    }

    fn ignore_unmapped(&mut self, inputs: &Inputs, mapped: &[&str], category: &str) {
        for (name, _, _) in &inputs.values {
            if !mapped.contains(&name.as_str()) {
                let message = format!(
                    "{category} input \"{name}\" is currently ignored in MaterialX translation."
                );
                self.warn(LogCode::IgnoredSurfaceInput, message);
            }
        }
    }

    /// `setAnisotropy( material, strength, rotation )`.
    fn anisotropy(&mut self, strength: Option<&MxValue>, rotation: Option<&MxValue>) {
        if strength.is_none() && rotation.is_none() {
            return;
        }
        let zero = |v: Option<&MxValue>| v.is_some_and(|v| v.is_near(0.0));
        if zero(strength) && zero(rotation) {
            return;
        }
        let strength = strength.cloned().unwrap_or_else(|| MxValue::float(0.0));
        let rotation = rotation.cloned().unwrap_or_else(|| MxValue::float(0.0));
        self.number("anisotropyNode", &strength, |m, x| m.anisotropy = x);
        self.number("anisotropyRotationNode", &rotation, |m, x| {
            m.anisotropy_rotation = x
        });
    }

    /// `setTransmissionFlags()`.
    fn transmission_flags(
        &mut self,
        transmission: Option<&MxValue>,
        opacity: Option<&MxValue>,
        allow_opacity: bool,
    ) {
        if allow_opacity && meaningful(opacity, 1.0) {
            self.m.transparent = true;
        }
        if meaningful(transmission, 0.0) {
            self.m.side = Side::Double;
            self.m.transparent = true;
        }
    }
}

const STANDARD_SURFACE_INPUTS: &[&str] = &[
    "base",
    "base_color",
    "specular_roughness",
    "metalness",
    "specular",
    "specular_color",
    "specular_anisotropy",
    "specular_rotation",
    "transmission",
    "transmission_color",
    "transmission_depth",
    "thin_film_thickness",
    "thin_film_IOR",
    "sheen",
    "sheen_color",
    "sheen_roughness",
    "coat",
    "coat_color",
    "coat_roughness",
    "coat_normal",
    "normal",
    "opacity",
    "specular_IOR",
    "emission",
    "emission_color",
];

const GLTF_PBR_INPUTS: &[&str] = &[
    "base_color",
    "occlusion",
    "roughness",
    "metallic",
    "normal",
    "transmission",
    "specular",
    "specular_color",
    "ior",
    "alpha",
    "alpha_mode",
    "alpha_cutoff",
    "iridescence",
    "iridescence_ior",
    "iridescence_thickness",
    "sheen_color",
    "sheen_roughness",
    "clearcoat",
    "clearcoat_roughness",
    "clearcoat_normal",
    "emissive",
    "emissive_strength",
    "attenuation_distance",
    "attenuation_color",
    "thickness",
    "dispersion",
    "anisotropy_strength",
    "anisotropy_rotation",
];

const OPEN_PBR_INPUTS: &[&str] = &[
    "base_weight",
    "base_color",
    "specular_weight",
    "specular_color",
    "specular_roughness",
    "base_metalness",
    "specular_roughness_anisotropy",
    "specular_ior",
    "coat_weight",
    "coat_ior",
    "coat_color",
    "coat_roughness",
    "geometry_coat_normal",
    "fuzz_weight",
    "fuzz_color",
    "fuzz_roughness",
    "transmission_weight",
    "transmission_color",
    "transmission_depth",
    "transmission_dispersion_scale",
    "transmission_dispersion_abbe_number",
    "geometry_normal",
    "geometry_opacity",
    "geometry_thin_walled",
    "thin_film_weight",
    "thin_film_thickness",
    "thin_film_ior",
    "emission_color",
    "emission_luminance",
];

fn grey(v: f64) -> NodeRef {
    vec3(v, v, v)
}

/// `applyStandardSurface()`.
fn apply_standard_surface(t: &mut Target<'_>, inputs: &Inputs) {
    let mut color = match (inputs.node("base"), inputs.node("base_color")) {
        (Some(b), Some(c)) => Some(b.mul(c)),
        (Some(b), None) => Some(b),
        (None, Some(c)) => Some(c),
        (None, None) => None,
    };
    if let Some(coat_color) = inputs.node("coat_color") {
        color = color.map(|c| c.mul(coat_color));
    }
    let opacity = inputs
        .get("opacity")
        .map(|o| o.with_node(o.node.element(0)));
    let transmission = inputs.get("transmission");
    let transmission_on = meaningful(transmission, 0.0);
    let sheen_on = meaningful(inputs.get("sheen"), 0.0);
    let coat_on = meaningful(inputs.get("coat"), 0.0);

    let mut emissive = inputs.node("emission");
    if let Some(emission_color) = inputs.node("emission_color") {
        emissive = Some(match emissive {
            Some(e) => e.mul(emission_color),
            None => emission_color,
        });
    }
    let thin_film_on = meaningful(inputs.get("thin_film_thickness"), 0.0);

    if transmission_on {
        let base = color.unwrap_or_else(|| grey(0.8));
        let tint = inputs
            .node("transmission_color")
            .unwrap_or_else(|| grey(1.0));
        color = Some(mix(base, tint, transmission.unwrap().node.clone()));
    }
    t.m.color_node = Some(color.unwrap_or_else(|| grey(0.8)));
    if meaningful(opacity.as_ref(), 1.0) {
        t.m.opacity_node = opacity.as_ref().map(|o| o.node.clone());
    }
    t.m.roughness_node = Some(
        inputs
            .node("specular_roughness")
            .unwrap_or_else(|| float(0.2)),
    );
    if meaningful(inputs.get("metalness"), 0.0) {
        t.m.metalness_node = inputs.node("metalness");
    }
    if let Some(specular) = inputs.get("specular").filter(|s| !s.is_near(1.0)) {
        t.number("specularIntensityNode", specular, |m, x| {
            m.specular_intensity = x
        });
    }
    if let Some(specular_color) = inputs.get("specular_color") {
        t.color("specularColorNode", specular_color, |m, c| {
            m.specular_color = c
        });
    }
    if let Some(ior) = inputs.get("specular_IOR").filter(|v| !v.is_near(1.5)) {
        t.number("iorNode", ior, |m, x| m.ior = x);
    }
    t.anisotropy(
        inputs.get("specular_anisotropy"),
        inputs.get("specular_rotation"),
    );

    if transmission_on {
        t.number("transmissionNode", transmission.unwrap(), |m, x| {
            m.transmission = x
        });
        match inputs.get("transmission_depth").filter(|d| !d.is_near(0.0)) {
            Some(depth) => t.number("thicknessNode", depth, |m, x| m.thickness = x),
            None => t.m.thickness = 1.0,
        }
    }
    if thin_film_on {
        let thickness = inputs.get("thin_film_thickness").unwrap();
        t.number("iridescenceThicknessNode", thickness, |m, x| {
            m.iridescence_thickness_range[1] = x;
        });
        match inputs.get("thin_film_IOR") {
            Some(ior) => t.number("iridescenceIORNode", ior, |m, x| {
                m.iridescence_ior = x.clamp(1.0, 2.333);
            }),
            None => t.m.iridescence_ior = 1.5,
        }
        t.m.iridescence = 1.0;
    }
    if sheen_on {
        let sheen = inputs.get("sheen").unwrap();
        t.number("sheenNode", sheen, |m, x| m.sheen = x);
        match inputs.get("sheen_color") {
            Some(c) => t.color("sheenNode", c, |m, c| m.sheen_color = c),
            None => t.m.sheen_color = Color::new(1.0, 1.0, 1.0),
        }
        match inputs.get("sheen_roughness") {
            Some(r) => t.number("sheenRoughnessNode", r, |m, x| m.sheen_roughness = x),
            None => t.m.sheen_roughness = 0.3,
        }
    }
    if coat_on {
        t.number("clearcoatNode", inputs.get("coat").unwrap(), |m, x| {
            m.clearcoat = x
        });
        if let Some(r) = inputs.get("coat_roughness") {
            t.number("clearcoatRoughnessNode", r, |m, x| {
                m.clearcoat_roughness = x
            });
        }
        if inputs.get("coat_normal").is_some() {
            t.unwired("clearcoatNormalNode");
        }
    }
    if let Some(normal) = inputs.node("normal") {
        t.m.normal_node = Some(transform_normal_to_view(normal));
    }
    if let Some(emissive) = emissive {
        t.m.emissive_node = Some(emissive);
    }
    t.transmission_flags(transmission, opacity.as_ref(), true);
    t.ignore_unmapped(inputs, STANDARD_SURFACE_INPUTS, "standard_surface");
}

/// `applyGltfPbrSurface()`.
fn apply_gltf_pbr(t: &mut Target<'_>, inputs: &Inputs) {
    let alpha_mode = inputs
        .get("alpha_mode")
        .and_then(|v| v.number)
        .map_or(2, |v| v.round() as i64);
    let opacity = match alpha_mode {
        0 => MxValue::float(1.0),
        _ => inputs
            .get("alpha")
            .cloned()
            .unwrap_or_else(|| MxValue::float(1.0)),
    };
    let transmission = inputs.get("transmission");
    let transmission_on = meaningful(transmission, 0.0);
    let clearcoat_on = meaningful(inputs.get("clearcoat"), 0.0);
    let sheen_on =
        inputs.get("sheen_color").is_some() || meaningful(inputs.get("sheen_roughness"), 0.0);
    let iridescence_on = meaningful(inputs.get("iridescence"), 0.0);

    t.m.color_node = Some(inputs.node("base_color").unwrap_or_else(|| grey(1.0)));
    if inputs.get("occlusion").is_some() {
        t.unwired("aoNode");
    }
    t.m.roughness_node = Some(inputs.node("roughness").unwrap_or_else(|| float(1.0)));
    t.m.metalness_node = Some(inputs.node("metallic").unwrap_or_else(|| float(1.0)));
    if let Some(specular) = inputs.get("specular").filter(|s| !s.is_near(1.0)) {
        t.number("specularIntensityNode", specular, |m, x| {
            m.specular_intensity = x
        });
    }
    if let Some(c) = inputs.get("specular_color") {
        t.color("specularColorNode", c, |m, c| m.specular_color = c);
    }
    if let Some(ior) = inputs.get("ior").filter(|v| !v.is_near(1.5)) {
        t.number("iorNode", ior, |m, x| m.ior = x);
    }
    if !opacity.is_near(1.0) {
        t.m.opacity_node = Some(opacity.node.clone());
    }
    if alpha_mode == 1 {
        let cutoff = inputs
            .get("alpha_cutoff")
            .cloned()
            .unwrap_or_else(|| MxValue::float(0.5));
        t.m.alpha_test_node = Some(cutoff.node.clone());
        if let Some(c) = cutoff.number {
            t.m.alpha_test = c;
        }
    }
    if transmission_on {
        t.number("transmissionNode", transmission.unwrap(), |m, x| {
            m.transmission = x
        });
    }
    if clearcoat_on {
        t.number("clearcoatNode", inputs.get("clearcoat").unwrap(), |m, x| {
            m.clearcoat = x
        });
        if let Some(r) = inputs
            .get("clearcoat_roughness")
            .filter(|r| !r.is_near(0.0))
        {
            t.number("clearcoatRoughnessNode", r, |m, x| {
                m.clearcoat_roughness = x
            });
        }
    }
    if sheen_on {
        t.m.sheen = 1.0;
        match inputs.get("sheen_color") {
            Some(c) => t.color("sheenNode", c, |m, c| m.sheen_color = c),
            None => t.m.sheen_color = Color::new(0.0, 0.0, 0.0),
        }
        match inputs.get("sheen_roughness") {
            Some(r) => t.number("sheenRoughnessNode", r, |m, x| m.sheen_roughness = x),
            None => t.m.sheen_roughness = 0.0,
        }
    }
    if iridescence_on {
        t.number(
            "iridescenceNode",
            inputs.get("iridescence").unwrap(),
            |m, x| m.iridescence = x,
        );
        if let Some(ior) = inputs.get("iridescence_ior").filter(|v| !v.is_near(1.3)) {
            t.number("iridescenceIORNode", ior, |m, x| m.iridescence_ior = x);
        }
        if let Some(th) = inputs
            .get("iridescence_thickness")
            .filter(|v| !v.is_near(100.0))
        {
            t.number("iridescenceThicknessNode", th, |m, x| {
                m.iridescence_thickness_range[1] = x;
            });
        }
    }
    match inputs.get("attenuation_distance") {
        Some(d) => t.number("attenuationDistanceNode", d, |m, x| {
            m.attenuation_distance = x
        }),
        None if inputs.get("attenuation_color").is_some() => t.m.attenuation_distance = 1.0,
        None => {}
    }
    match inputs.get("attenuation_color") {
        Some(c) => t.color("attenuationColorNode", c, |m, c| m.attenuation_color = c),
        None => t.m.attenuation_color = Color::new(1.0, 1.0, 1.0),
    }
    match inputs.get("thickness") {
        Some(th) if !th.is_near(0.0) => t.number("thicknessNode", th, |m, x| m.thickness = x),
        Some(_) => {}
        None if transmission_on => t.m.thickness = 1.0,
        None => {}
    }
    if let Some(d) = inputs.get("dispersion").filter(|d| !d.is_near(0.0)) {
        t.number("dispersionNode", d, |m, x| m.dispersion = x);
    }
    t.anisotropy(
        inputs.get("anisotropy_strength"),
        inputs.get("anisotropy_rotation"),
    );
    if let Some(normal) = inputs.node("normal") {
        t.m.normal_node = Some(transform_normal_to_view(normal));
    }
    if inputs.get("clearcoat_normal").is_some() {
        t.unwired("clearcoatNormalNode");
    }
    match (inputs.node("emissive"), inputs.node("emissive_strength")) {
        (Some(e), Some(s)) => t.m.emissive_node = Some(e.mul(s)),
        (Some(e), None) => t.m.emissive_node = Some(e),
        _ => {}
    }
    t.transmission_flags(transmission, Some(&opacity), alpha_mode == 2);
    t.ignore_unmapped(inputs, GLTF_PBR_INPUTS, "gltf_pbr");
}

/// `applyOpenPbrSurface()`.
fn apply_open_pbr(t: &mut Target<'_>, inputs: &Inputs) {
    let base_weight = inputs.node("base_weight").unwrap_or_else(|| float(1.0));
    let base_color = inputs.node("base_color").unwrap_or_else(|| grey(0.8));
    let coat_on = meaningful(inputs.get("coat_weight"), 0.0);
    let fuzz_on = meaningful(inputs.get("fuzz_weight"), 0.0);
    let transmission = inputs.get("transmission_weight");
    let transmission_on = meaningful(transmission, 0.0);
    let thin_film_on = meaningful(inputs.get("thin_film_weight"), 0.0);
    t.m.color_node = Some(base_weight.mul(base_color));
    if meaningful(inputs.get("base_metalness"), 0.0) {
        t.m.metalness_node = inputs.node("base_metalness");
    }
    t.m.roughness_node = Some(
        inputs
            .node("specular_roughness")
            .unwrap_or_else(|| float(0.3)),
    );
    if let Some(w) = inputs.get("specular_weight").filter(|v| !v.is_near(1.0)) {
        t.number("specularIntensityNode", w, |m, x| m.specular_intensity = x);
    }
    if let Some(c) = inputs.get("specular_color") {
        t.color("specularColorNode", c, |m, c| m.specular_color = c);
    }
    if let Some(ior) = inputs.get("specular_ior").filter(|v| !v.is_near(1.5)) {
        t.number("iorNode", ior, |m, x| m.ior = x);
    }
    t.anisotropy(
        inputs.get("specular_roughness_anisotropy"),
        Some(&MxValue::float(0.0)),
    );
    if coat_on {
        let weight = inputs.get("coat_weight").unwrap().clone();
        match inputs.get("coat_ior") {
            Some(ior) => match (weight.scalar(), ior.scalar()) {
                (Some(w), Some(n)) if weight.literal.is_some() && ior.literal.is_some() => {
                    let f0 = (n - 1.0) / (n + 1.0);
                    t.m.clearcoat = (w * (f0 * f0 / 0.04)).clamp(0.0, 1.0);
                }
                _ => t.unwired("clearcoatNode"),
            },
            None => t.number("clearcoatNode", &weight, |m, x| m.clearcoat = x),
        }
        if let Some(r) = inputs.get("coat_roughness").filter(|r| !r.is_near(0.0)) {
            t.number("clearcoatRoughnessNode", r, |m, x| {
                m.clearcoat_roughness = x
            });
        }
        if inputs.get("geometry_coat_normal").is_some() {
            t.unwired("clearcoatNormalNode");
        }
    }
    if fuzz_on {
        t.number("sheenNode", inputs.get("fuzz_weight").unwrap(), |m, x| {
            m.sheen = x
        });
        match inputs.get("fuzz_color") {
            Some(c) => t.color("sheenNode", c, |m, c| m.sheen_color = c),
            None => t.m.sheen_color = Color::new(1.0, 1.0, 1.0),
        }
        if let Some(r) = inputs.get("fuzz_roughness") {
            t.number("sheenRoughnessNode", r, |m, x| {
                m.sheen_roughness = x.powf(1.5)
            });
        }
    }
    if transmission_on {
        t.number("transmissionNode", transmission.unwrap(), |m, x| {
            m.transmission = x
        });
        if let Some(c) = inputs.get("transmission_color") {
            t.color("attenuationColorNode", c, |m, c| m.attenuation_color = c);
        }
    }
    let depth = inputs.get("transmission_depth");
    if transmission_on && meaningful(depth, 0.0) {
        let depth = depth.unwrap();
        match inputs.get("geometry_thin_walled") {
            Some(thin) => match thin.scalar() {
                Some(v) if v != 0.0 => t.m.thickness = 0.0,
                Some(_) => t.number("thicknessNode", depth, |m, x| m.thickness = x),
                None => t.unwired("thicknessNode"),
            },
            None => t.number("thicknessNode", depth, |m, x| m.thickness = x),
        }
        t.number("attenuationDistanceNode", depth, |m, x| {
            m.attenuation_distance = x
        });
    } else if transmission_on {
        t.m.thickness = 1.0;
    }
    if transmission_on && meaningful(inputs.get("transmission_dispersion_scale"), 0.0) {
        let scale = inputs.get("transmission_dispersion_scale").unwrap().clone();
        let abbe = inputs
            .get("transmission_dispersion_abbe_number")
            .cloned()
            .unwrap_or_else(|| MxValue::float(20.0));
        match (scale.scalar(), abbe.scalar()) {
            (Some(s), Some(a)) => t.m.dispersion = s * 20.0 / a,
            _ => t.unwired("dispersionNode"),
        }
    }
    if meaningful(inputs.get("geometry_opacity"), 1.0) {
        t.m.opacity_node = inputs.node("geometry_opacity");
    }
    if let Some(normal) = inputs.node("geometry_normal") {
        t.m.normal_node = Some(transform_normal_to_view(normal));
    }
    if thin_film_on {
        t.number(
            "iridescenceNode",
            inputs.get("thin_film_weight").unwrap(),
            |m, x| {
                m.iridescence = x;
            },
        );
        if let Some(th) = inputs
            .get("thin_film_thickness")
            .filter(|v| !v.is_near(0.5))
        {
            t.number("iridescenceThicknessNode", th, |m, x| {
                m.iridescence_thickness_range[1] = x * 1000.0;
            });
        }
        if let Some(ior) = inputs.get("thin_film_ior").filter(|v| !v.is_near(1.4)) {
            t.number("iridescenceIORNode", ior, |m, x| m.iridescence_ior = x);
        }
    }
    let luminance = inputs
        .get("emission_luminance")
        .cloned()
        .unwrap_or_else(|| MxValue::float(0.0));
    if !luminance.is_near(0.0) {
        let color = inputs.node("emission_color").unwrap_or_else(|| grey(1.0));
        t.m.emissive_node = Some(color.mul(luminance.node));
    }
    if meaningful(inputs.get("geometry_opacity"), 1.0) || transmission_on {
        t.m.transparent = true;
    }
    t.transmission_flags(transmission, inputs.get("geometry_opacity"), true);
    t.ignore_unmapped(inputs, OPEN_PBR_INPUTS, "open_pbr_surface");
}

/// `applyDisplacement()`.
fn apply_displacement(t: &mut Target<'_>, inputs: &Inputs) {
    let Some(displacement) = inputs.get("displacement") else {
        return;
    };
    if displacement.is_near(0.0) {
        return;
    }
    let scale = inputs.node("scale").unwrap_or_else(|| float(1.0));
    let offset = if inputs.ty("displacement") == Some("vector3") {
        let vector = displacement.node.to(Type::Vec3).mul(scale);
        normal_local().normalize().mul(vector.element(2))
    } else {
        normal_local()
            .normalize()
            .mul(displacement.node.to(Type::F32).mul(scale))
    };
    t.m.position_node = Some(position_local().add(offset));
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = r#"<?xml version="1.0"?>
<materialx version="1.39">
  <nodegraph name="NG">
    <image name="img" type="color3">
      <input name="file" type="filename" value="missing.png" colorspace="srgb_texture" />
    </image>
    <output name="base_color_output" type="color3" nodename="img" />
  </nodegraph>
  <standard_surface name="SR" type="surfaceshader">
    <input name="base_color" type="color3" nodegraph="NG" output="base_color_output" />
    <input name="specular_roughness" type="float" value="0.4" />
    <input name="metalness" type="float" value="1" />
    <input name="coat" type="float" value="0.5" />
    <input name="subsurface" type="float" value="0.1" />
  </standard_surface>
  <surfacematerial name="Mat" type="material">
    <input name="surfaceshader" type="surfaceshader" nodename="SR" />
  </surfacematerial>
</materialx>"#;

    #[test]
    fn a_standard_surface_becomes_a_physical_material_and_logs_what_three_logs() {
        let result = MaterialXLoader::new()
            .set_throw_on_errors(false)
            .parse(DOC)
            .unwrap();
        let material = result.material("Mat").expect("Mat is translated");
        assert!(material.color_node.is_some());
        assert!(material.roughness_node.is_some());
        assert!(material.metalness_node.is_some());
        assert_eq!(material.clearcoat, 0.5);
        let codes: Vec<(&str, Option<&str>)> = result
            .log
            .iter()
            .map(|e| (e.code.label(), e.node_name.as_deref()))
            .collect();
        assert_eq!(
            codes,
            vec![
                ("texture-load-failed", Some("file")),
                ("ignored-surface-input", Some("SR")),
            ]
        );
    }

    #[test]
    fn throw_on_errors_turns_an_error_entry_into_the_loaders_error() {
        let doc = DOC.replace("nodename=\"SR\"", "nodename=\"Nope\"");
        let err = MaterialXLoader::new().parse(&doc).err().expect("an error");
        assert!(err
            .to_string()
            .starts_with("THREE.MaterialXLoader: MaterialX translation failed with 1 error(s)."));
    }
}
