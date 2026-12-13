//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/jsm/loaders/FBXLoader.js`: an FBX file, binary
//! (FileVersion 6400 and up) or ASCII (7000 and up), as the `Group` three's
//! loader hands back, with its meshes, skinned meshes and bones, lights,
//! cameras, materials and animation clips.
//!
//! The parse follows upstream function by function:
//!
//! * `BinaryParser` / `TextParser` build the same FBX tree three builds, a tree
//!   of JS-like objects ([`FbxValue`]): a node's single-property children
//!   become plain values, `Properties70` entries become `{ type, type2, flag,
//!   value }` objects on the node, nodes with a numeric id go into a dictionary
//!   keyed by that id, and the dictionaries are walked in JS property order
//!   (integer keys below 2^32 - 1 ascending, then the others as inserted),
//!   which decides the order of the scene graph's children. The ASCII
//!   parser's quirks are kept: a `Properties70` value of a type it does not
//!   cast (`KTime`, `Vector`, `KString`, ...) stays a string, and the first
//!   whitespace character of each part is replaced by `_`.
//! * `FBXTreeParser` turns the tree into objects: connections, images,
//!   textures, materials (`MeshPhongMaterial` / `MeshLambertMaterial` with
//!   `setValues()`' rule that a key the material does not have is skipped),
//!   deformers (skins and blend shapes), geometries (`GeometryParser`: the
//!   polygon list triangulated with `ShapeUtils.triangulateShape`, layer
//!   elements by their mapping and reference types, skin weights kept to the
//!   four largest, the geometric transform baked in, blend shapes as relative
//!   morph positions), models, the FBX transform stack (`generateTransform`:
//!   pre/post rotation, pivots, offsets and the three inherit types), the bind
//!   pose for bones outside every cluster, skeletons bound with each cluster's
//!   `TransformLink`, global settings, and the Z-up rotation.
//! * `AnimationParser` turns each `AnimationStack` into an `AnimationClip`:
//!   position and scale curves merged on their union of key times, rotation
//!   curves synchronized, large Euler steps cut into slerped sub-steps, then
//!   converted to quaternions with the pre- and post-rotation and unrolled;
//!   `DeformPercent` curves become morph influence tracks. Track times and
//!   values are `Float32Array`s in three, so they are rounded to `f32` here.
//!
//! Not ported, refused by name: NURBS curves (`NURBSCurve` is not in the port).
//! Textures are read from files beside the FBX or from the file's embedded
//! `Content` through [`TextureLoader`]; one that cannot be read becomes a 1 x 1
//! white placeholder where three would leave its image unloaded. A camera's
//! aspect, where the file gives none, is 1 (three takes the browser window's).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::animation::property_binding::sanitize_node_name;
use crate::animation::{AnimationClip, KeyframeTrack, SceneResolver};
use crate::cameras::PerspectiveCamera;
use crate::core::{BufferAttribute, BufferGeometry, Object3D, ObjectRef, TypedArray};
use crate::error::Error;
use crate::extras::shape_utils::triangulate_shape;
use crate::lights::{AmbientLight, DirectionalLight, PointLight, SpotLight};
use crate::loaders::TextureLoader;
use crate::materials::MeshBasicNodeMaterial;
use crate::math::{
    Color, ColorSpace, Euler, EulerOrder, Matrix3, Matrix4, Quaternion, Vector2, Vector3,
};
use crate::objects::{Bone, Group, Mesh, Payload, Skeleton, SkinnedMesh};
use crate::textures::{Texture, Wrapping};

// ---------------------------------------------------------------------------
// The FBX tree: JS-like values

/// One value of the FBX tree, as the JS loader holds it.
#[derive(Clone, Debug, PartialEq)]
pub enum FbxValue {
    /// A JS `undefined` stored as an own property.
    Undefined,
    /// A boolean (binary `C`).
    Bool(bool),
    /// A number (binary `Y`, `I`, `L`, `F`, `D`; ASCII `parseInt` /
    /// `parseFloat`).
    Number(f64),
    /// A string.
    String(String),
    /// A binary `R` property: an `ArrayBuffer`.
    Bytes(Vec<u8>),
    /// A numeric array (binary `d`, `f`, `i`, `l`; ASCII `parseNumberArray`).
    Numbers(Vec<f64>),
    /// A boolean array (binary `b`, `c`).
    Bools(Vec<bool>),
    /// A JS array of mixed values (a binary property list, a connection).
    List(Vec<FbxValue>),
    /// A JS object.
    Object(FbxObject),
}

/// A JS object: its own properties, iterated in JS property order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FbxObject {
    entries: Vec<(String, FbxValue)>,
}

/// Whether `key` is a JS array index (a canonical integer below 2^32 - 1),
/// which JS iterates before every other key, ascending.
fn array_index(key: &str) -> Option<u32> {
    if key.is_empty() || (key.len() > 1 && key.starts_with('0')) {
        return None;
    }
    if !key.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    key.parse::<u64>()
        .ok()
        .filter(|&n| n < u32::MAX as u64)
        .map(|n| n as u32)
}

impl FbxObject {
    /// `object[ key ]`.
    pub fn get(&self, key: &str) -> Option<&FbxValue> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    fn get_mut(&mut self, key: &str) -> Option<&mut FbxValue> {
        self.entries
            .iter_mut()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
    }

    /// `key in object`.
    pub fn has(&self, key: &str) -> bool {
        self.entries.iter().any(|(k, _)| k == key)
    }

    /// `object[ key ] = value`: in place when the key exists, else appended.
    pub fn set(&mut self, key: impl Into<String>, value: FbxValue) {
        let key = key.into();
        match self.get_mut(&key) {
            Some(slot) => *slot = value,
            None => self.entries.push((key, value)),
        }
    }

    /// `Object.keys( object )`, in JS order.
    pub fn keys(&self) -> Vec<&str> {
        let mut indices: Vec<(u32, &str)> = self
            .entries
            .iter()
            .filter_map(|(k, _)| array_index(k).map(|i| (i, k.as_str())))
            .collect();
        indices.sort_by_key(|(i, _)| *i);
        let mut keys: Vec<&str> = indices.into_iter().map(|(_, k)| k).collect();
        keys.extend(
            self.entries
                .iter()
                .filter(|(k, _)| array_index(k).is_none())
                .map(|(k, _)| k.as_str()),
        );
        keys
    }

    /// `( key, value )` pairs in JS order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &FbxValue)> {
        self.keys()
            .into_iter()
            .map(move |k| (k, self.get(k).unwrap()))
    }

    /// `object[ key ]` as an object.
    pub fn object(&self, key: &str) -> Option<&FbxObject> {
        self.get(key).and_then(FbxValue::as_object)
    }

    /// `object[ key ].a`, the numeric array of an array node.
    pub fn array(&self, key: &str) -> Option<&[f64]> {
        self.object(key)
            .and_then(|node| node.get("a"))
            .and_then(FbxValue::as_numbers)
    }

    /// `object[ key ].value`, a `Properties70` entry's value.
    pub fn prop(&self, key: &str) -> Option<&FbxValue> {
        self.object(key).and_then(|p| p.get("value"))
    }

    /// `object.attrName` (absent is `undefined`).
    pub fn attr_name(&self) -> Option<&str> {
        self.get("attrName").and_then(FbxValue::as_str)
    }

    /// `object.attrType`.
    pub fn attr_type(&self) -> Option<&str> {
        self.get("attrType").and_then(FbxValue::as_str)
    }

    /// `object.id`, when it is a number.
    pub fn id(&self) -> Option<f64> {
        self.get("id").and_then(FbxValue::as_number)
    }
}

impl FbxValue {
    /// The object, when this is one.
    pub fn as_object(&self) -> Option<&FbxObject> {
        match self {
            FbxValue::Object(o) => Some(o),
            _ => None,
        }
    }

    /// The number, when this is one.
    pub fn as_number(&self) -> Option<f64> {
        match self {
            FbxValue::Number(n) => Some(*n),
            _ => None,
        }
    }

    /// The string, when this is one.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            FbxValue::String(s) => Some(s),
            _ => None,
        }
    }

    /// The numeric array, when this is one.
    pub fn as_numbers(&self) -> Option<&[f64]> {
        match self {
            FbxValue::Numbers(a) => Some(a),
            _ => None,
        }
    }

    /// JS `Number( value )`.
    fn to_number(&self) -> f64 {
        match self {
            FbxValue::Number(n) => *n,
            FbxValue::Bool(b) => f64::from(u8::from(*b)),
            FbxValue::String(s) => js_number(s),
            FbxValue::Undefined => f64::NAN,
            FbxValue::Numbers(a) if a.is_empty() => 0.0,
            FbxValue::Numbers(a) if a.len() == 1 => a[0],
            _ => f64::NAN,
        }
    }

    /// `value[ i ]` as a number: an array's element, or for a string the
    /// `i`-th character through `Number()` (an ASCII `Vector` property the
    /// text parser left as a string, which three indexes all the same).
    fn index_number(&self, i: usize) -> f64 {
        match self {
            FbxValue::Numbers(a) => a.get(i).copied().unwrap_or(f64::NAN),
            FbxValue::List(a) => a.get(i).map(FbxValue::to_number).unwrap_or(f64::NAN),
            FbxValue::String(s) => s
                .encode_utf16()
                .nth(i)
                .map(|u| js_number(&String::from_utf16_lossy(&[u])))
                .unwrap_or(f64::NAN),
            _ => f64::NAN,
        }
    }

    /// The value as a JS array of numbers (`.map( MathUtils.degToRad )`, a
    /// transform's `fromArray`): an array's elements, a string's characters.
    fn numbers3(&self) -> [f64; 3] {
        [
            self.index_number(0),
            self.index_number(1),
            self.index_number(2),
        ]
    }
}

/// The JS `\s` class (and what `String.prototype.trim()` strips).
fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\u{0009}'
            | '\u{000A}'
            | '\u{000B}'
            | '\u{000C}'
            | '\u{000D}'
            | '\u{0020}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// The length of the longest prefix of `s` that is a JS `StrDecimalLiteral`
/// without its sign (`Infinity`, digits with an optional fraction and
/// exponent), or 0.
fn decimal_prefix(s: &str) -> usize {
    if s.starts_with("Infinity") {
        return 8;
    }
    let b = s.as_bytes();
    let mut i = 0;
    let digits = |i: &mut usize| {
        let start = *i;
        while *i < b.len() && b[*i].is_ascii_digit() {
            *i += 1;
        }
        *i - start
    };
    let int = digits(&mut i);
    let mut frac = 0;
    if i < b.len() && b[i] == b'.' {
        let mut j = i + 1;
        frac = digits(&mut j);
        if int > 0 || frac > 0 {
            i = j;
        }
    }
    if int == 0 && frac == 0 {
        return 0;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
            j += 1;
        }
        if digits(&mut j) > 0 {
            i = j;
        }
    }
    i
}

fn decimal_value(sign: f64, literal: &str) -> f64 {
    if literal == "Infinity" {
        return sign * f64::INFINITY;
    }
    let text = if literal.starts_with('.') {
        format!("0{literal}")
    } else if literal.ends_with('.') {
        format!("{literal}0")
    } else {
        literal.to_string()
    };
    let text = text.replace(".e", ".0e").replace(".E", ".0E");
    sign * text.parse::<f64>().unwrap_or(f64::NAN)
}

/// JS `parseFloat( s )`.
pub(crate) fn js_parse_float(s: &str) -> f64 {
    let s = s.trim_start_matches(is_js_space);
    let (sign, rest) = match s.as_bytes().first() {
        Some(b'-') => (-1.0, &s[1..]),
        Some(b'+') => (1.0, &s[1..]),
        _ => (1.0, s),
    };
    let n = decimal_prefix(rest);
    if n == 0 {
        return f64::NAN;
    }
    decimal_value(sign, &rest[..n])
}

/// JS `parseInt( s )` (no radix: decimal, or hex after `0x`).
fn js_parse_int(s: &str) -> f64 {
    let s = s.trim_start_matches(is_js_space);
    let (sign, rest) = match s.as_bytes().first() {
        Some(b'-') => (-1.0, &s[1..]),
        Some(b'+') => (1.0, &s[1..]),
        _ => (1.0, s),
    };
    if rest.len() >= 2 && (rest.starts_with("0x") || rest.starts_with("0X")) {
        let hex: String = rest[2..]
            .chars()
            .take_while(|c| c.is_ascii_hexdigit())
            .collect();
        if hex.is_empty() {
            return f64::NAN;
        }
        let mut value = 0.0f64;
        for c in hex.chars() {
            value = value * 16.0 + f64::from(c.to_digit(16).unwrap());
        }
        return sign * value;
    }
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return f64::NAN;
    }
    sign * digits.parse::<f64>().unwrap_or(f64::NAN)
}

/// JS `Number( s )` for a string.
fn js_number(s: &str) -> f64 {
    let t = js_trim(s);
    if t.is_empty() {
        return 0.0;
    }
    if t.len() > 2 && (t.starts_with("0x") || t.starts_with("0X")) {
        return u64::from_str_radix(&t[2..], 16)
            .map(|v| v as f64)
            .unwrap_or(f64::NAN);
    }
    let (sign, rest) = match t.as_bytes()[0] {
        b'-' => (-1.0, &t[1..]),
        b'+' => (1.0, &t[1..]),
        _ => (1.0, t),
    };
    let n = decimal_prefix(rest);
    if n == 0 || n != rest.len() {
        return f64::NAN;
    }
    decimal_value(sign, rest)
}

/// A JS number as a property key (`String( n )` for the integers FBX ids
/// are).
fn js_key(n: f64) -> String {
    if n.is_nan() {
        "NaN".to_string()
    } else if n == n.trunc() && n.abs() < 1e21 {
        format!("{}", n as i128)
    } else {
        format!("{n}")
    }
}

/// A number as a map key (three's `Map`s are keyed by number).
fn id_key(n: f64) -> u64 {
    if n == 0.0 {
        0
    } else {
        n.to_bits()
    }
}

/// `parseNumberArray( value )`: `value.split( ',' ).map( parseFloat )`.
fn parse_number_array(value: &str) -> Vec<f64> {
    value.split(',').map(js_parse_float).collect()
}

fn strip_quotes(s: &str) -> &str {
    let s = s.strip_prefix('"').unwrap_or(s);
    s.strip_suffix('"').unwrap_or(s)
}

// ---------------------------------------------------------------------------
// TextParser

/// Where a node that began goes once it ends: `parseNodeBegin`'s placement,
/// decided at its begin and applied at its end (nothing between can change
/// it: its own lines write to it, and `Properties70` is never placed).
enum Placement {
    Top(String),
    PushPoseNode,
    ReplaceThenKeyed(String, Option<String>),
    Keyed(String, Option<String>),
    NewDictionary(String, String),
    PoseNodeList,
    Direct(String),
    Nowhere,
}

struct TextParser {
    all_nodes: FbxObject,
    /// `nodeStack`, each with where it goes.
    stack: Vec<(FbxObject, Placement)>,
}

fn word_prefix(s: &str) -> usize {
    s.bytes()
        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
        .count()
}

/// `line.match( '^\\t{n}(\\w+):(.*){' )`: the name and what lies between the
/// colon and the last `{`.
fn match_beginning(line: &str, n: usize) -> Option<(&str, &str)> {
    let rest = tabs_then(line, n)?;
    let w = word_prefix(rest);
    if w == 0 || rest.as_bytes().get(w) != Some(&b':') {
        return None;
    }
    let after = &rest[w + 1..];
    let brace = after.rfind('{')?;
    Some((&rest[..w], &after[..brace]))
}

/// `line.match( '^\\t{n}(\\w+):[\\s\\t\\r\\n](.*)' )`.
fn match_property(line: &str, n: usize) -> Option<(&str, &str)> {
    let rest = tabs_then(line, n)?;
    let w = word_prefix(rest);
    if w == 0 || rest.as_bytes().get(w) != Some(&b':') {
        return None;
    }
    let after = &rest[w + 1..];
    let mut chars = after.chars();
    let c = chars.next()?;
    if !is_js_space(c) {
        return None;
    }
    Some((&rest[..w], chars.as_str()))
}

/// The rest of `line` after exactly `n` leading tabs (the `\t{n}` of the
/// patterns: what follows must not be a further tab for `\w` or `}`, which a
/// tab never is).
fn tabs_then(line: &str, n: usize) -> Option<&str> {
    let b = line.as_bytes();
    if b.len() < n || !b[..n].iter().all(|&c| c == b'\t') {
        return None;
    }
    Some(&line[n..])
}

impl TextParser {
    fn parse(text: &str) -> Result<FbxObject, Error> {
        let mut parser = TextParser {
            all_nodes: FbxObject::default(),
            stack: Vec::new(),
        };

        // `text.split( /[\r\n]+/ )`
        let split: Vec<&str> = {
            let mut parts = Vec::new();
            let mut start = 0;
            let bytes = text.as_bytes();
            let mut i = 0;
            while i < bytes.len() {
                if bytes[i] == b'\r' || bytes[i] == b'\n' {
                    parts.push(&text[start..i]);
                    while i < bytes.len() && (bytes[i] == b'\r' || bytes[i] == b'\n') {
                        i += 1;
                    }
                    start = i;
                } else {
                    i += 1;
                }
            }
            parts.push(&text[start..]);
            parts
        };

        for (i, line) in split.iter().enumerate() {
            let trimmed = line.trim_start_matches(is_js_space);
            if trimmed.starts_with(';') || trimmed.is_empty() {
                continue;
            }
            let indent = parser.stack.len();
            if let Some((name, attrs)) = match_beginning(line, indent) {
                parser.parse_node_begin(name, attrs);
            } else if let Some((name, value)) = match_property(line, indent) {
                parser.parse_node_property(name, value, split.get(i + 1).copied())?;
            } else if indent >= 1 && tabs_then(line, indent - 1).is_some_and(|r| r.starts_with('}'))
            {
                parser.pop_stack();
            } else if line
                .chars()
                .next()
                .is_some_and(|c| !is_js_space(c) && c != '}')
            {
                parser.parse_node_property_continued(line);
            }
        }

        // An unclosed node is dropped, as JS leaves it unattached only where
        // it was never placed; place what is open, innermost first.
        while !parser.stack.is_empty() {
            parser.pop_stack();
        }

        Ok(parser.all_nodes)
    }

    fn current(&mut self) -> Option<&mut FbxObject> {
        self.stack.last_mut().map(|(node, _)| node)
    }

    fn pop_stack(&mut self) {
        let Some((node, placement)) = self.stack.pop() else {
            return;
        };
        let value = FbxValue::Object(node);
        if let Placement::Top(name) = &placement {
            self.all_nodes.set(name.clone(), value);
            return;
        }
        let Some(parent) = self.current() else {
            return;
        };
        match placement {
            Placement::Top(_) | Placement::Nowhere => {}
            Placement::PushPoseNode => {
                if let Some(FbxValue::List(list)) = parent.get_mut("PoseNode") {
                    list.push(value);
                }
            }
            Placement::ReplaceThenKeyed(name, id) => {
                // `currentNode[ nodeName ] = {}; currentNode[ nodeName ][
                // currentNode[ nodeName ].id ] = currentNode[ nodeName ]`: the
                // fresh object's own `undefined` key (a self reference in JS).
                let mut fresh = FbxObject::default();
                fresh.set("undefined", FbxValue::Object(FbxObject::default()));
                if let Some(id) = id {
                    fresh.set(id, value);
                }
                parent.set(name, FbxValue::Object(fresh));
            }
            Placement::Keyed(name, id) => {
                if let (Some(id), Some(FbxValue::Object(existing))) = (id, parent.get_mut(&name)) {
                    existing.set(id, value);
                }
            }
            Placement::NewDictionary(name, id) => {
                let mut dictionary = FbxObject::default();
                dictionary.set(id, value);
                parent.set(name, FbxValue::Object(dictionary));
            }
            Placement::PoseNodeList => parent.set("PoseNode", FbxValue::List(vec![value])),
            Placement::Direct(name) => parent.set(name, value),
        }
    }

    fn parse_node_begin(&mut self, name: &str, attrs: &str) {
        let node_name = strip_quotes(js_trim(name)).to_string();
        let node_attrs: Vec<String> = attrs
            .split(',')
            .map(|attr| strip_quotes(js_trim(attr)).to_string())
            .collect();

        // `parseNodeAttr( attrs )`
        let id: FbxValue = if node_attrs[0].is_empty() {
            FbxValue::String(String::new())
        } else {
            let n = js_parse_int(&node_attrs[0]);
            if n.is_nan() {
                FbxValue::String(node_attrs[0].clone())
            } else {
                FbxValue::Number(n)
            }
        };
        let (attr_name, attr_type) = if node_attrs.len() > 1 {
            let raw = &node_attrs[1];
            let w = word_prefix(raw);
            let stripped = if w > 0 && raw[w..].starts_with("::") {
                &raw[w + 2..]
            } else {
                raw.as_str()
            };
            (Some(stripped.to_string()), node_attrs.get(2).cloned())
        } else {
            (Some(String::new()), Some(String::new()))
        };
        let id_key_string = match &id {
            FbxValue::Number(n) => Some(js_key(*n)),
            FbxValue::String(s) if !s.is_empty() => Some(s.clone()),
            _ => None,
        };

        let mut node = FbxObject::default();
        node.set("name", FbxValue::String(node_name.clone()));

        let placement = if self.stack.is_empty() {
            Placement::Top(node_name.clone())
        } else {
            let current = &self.stack.last().unwrap().0;
            if current.has(&node_name) {
                if node_name == "PoseNode" {
                    Placement::PushPoseNode
                } else if current.object(&node_name).is_some_and(|existing| {
                    existing.has("id") && existing.get("id") != Some(&FbxValue::Undefined)
                }) {
                    Placement::ReplaceThenKeyed(node_name.clone(), id_key_string.clone())
                } else {
                    Placement::Keyed(node_name.clone(), id_key_string.clone())
                }
            } else if let FbxValue::Number(n) = id {
                Placement::NewDictionary(node_name.clone(), js_key(n))
            } else if node_name != "Properties70" {
                if node_name == "PoseNode" {
                    Placement::PoseNodeList
                } else {
                    Placement::Direct(node_name.clone())
                }
            } else {
                Placement::Nowhere
            }
        };

        if let FbxValue::Number(n) = id {
            node.set("id", FbxValue::Number(n));
        }
        match attr_name {
            Some(n) if !n.is_empty() => node.set("attrName", FbxValue::String(n)),
            _ => {}
        }
        match attr_type {
            Some(t) if t.is_empty() => {}
            Some(t) => node.set("attrType", FbxValue::String(t)),
            None => node.set("attrType", FbxValue::Undefined),
        }

        self.stack.push((node, placement));
    }

    fn parse_node_property(
        &mut self,
        name: &str,
        value: &str,
        content_line: Option<&str>,
    ) -> Result<(), Error> {
        let mut prop_name = js_trim(strip_quotes(name)).to_string();
        let mut prop_value_text = js_trim(strip_quotes(value)).to_string();

        // `Content: ,` with the base64 on the next line.
        if prop_name == "Content" && prop_value_text == "," {
            let line = content_line.unwrap_or("").replace('"', "");
            let line = line.strip_suffix(',').unwrap_or(&line);
            prop_value_text = js_trim(line).to_string();
        }

        let depth = self.stack.len();
        if depth == 0 {
            return Ok(());
        }
        let parent_name = self.stack[depth - 1]
            .0
            .get("name")
            .and_then(FbxValue::as_str)
            .unwrap_or("")
            .to_string();

        if parent_name == "Properties70" {
            self.parse_node_special_property(&prop_value_text);
            return Ok(());
        }

        let mut prop_value = FbxValue::String(prop_value_text.clone());

        // Connections
        if prop_name == "C" {
            let parts: Vec<&str> = prop_value_text.split(',').collect();
            let from = js_parse_int(parts.get(1).copied().unwrap_or(""));
            let to = js_parse_int(parts.get(2).copied().unwrap_or(""));
            let mut list = vec![FbxValue::Number(from), FbxValue::Number(to)];
            for elem in parts.iter().skip(3) {
                let elem = js_trim(elem);
                list.push(FbxValue::String(
                    elem.strip_prefix('"').unwrap_or(elem).to_string(),
                ));
            }
            prop_name = "connections".to_string();
            prop_value = FbxValue::List(list);
            let current = self.current().unwrap();
            if current.get("connections").is_none() {
                current.set("connections", FbxValue::List(Vec::new()));
            }
        }

        let current = self.current().unwrap();
        if prop_name == "Node" {
            current.set("id", prop_value.clone());
        }

        match current.get_mut(&prop_name) {
            Some(FbxValue::List(list)) => list.push(prop_value),
            _ => current.set(prop_name.clone(), prop_value),
        }

        if prop_name == "a" && !prop_value_text.ends_with(',') {
            current.set("a", FbxValue::Numbers(parse_number_array(&prop_value_text)));
        }
        Ok(())
    }

    fn parse_node_property_continued(&mut self, line: &str) {
        let Some(current) = self.current() else {
            return;
        };
        let joined = match current.get("a") {
            Some(FbxValue::String(s)) => format!("{s}{line}"),
            // `undefined + line` and an array joined to a string are not
            // values the loader can read; three's would not parse either.
            _ => return,
        };
        if line.ends_with(',') {
            current.set("a", FbxValue::String(joined));
        } else {
            current.set("a", FbxValue::Numbers(parse_number_array(&joined)));
        }
    }

    fn parse_node_special_property(&mut self, prop_value: &str) {
        let props: Vec<String> = prop_value
            .split("\",")
            .map(|prop| {
                let p = js_trim(prop);
                let p = p.strip_prefix('"').unwrap_or(p);
                // `.replace( /\s/, '_' )`: the first whitespace character only
                match p.char_indices().find(|(_, c)| is_js_space(*c)) {
                    Some((i, c)) => format!("{}_{}", &p[..i], &p[i + c.len_utf8()..]),
                    None => p.to_string(),
                }
            })
            .collect();

        let inner_name = props.first().cloned().unwrap_or_default();
        let type1 = props.get(1).cloned();
        let type2 = props.get(2).cloned();
        let flag = props.get(3).cloned();
        let raw_value = props.get(4).cloned();

        let value = match (type1.as_deref(), &raw_value) {
            (
                Some("int" | "enum" | "bool" | "ULongLong" | "double" | "Number" | "FieldOfView"),
                Some(v),
            ) => FbxValue::Number(js_parse_float(v)),
            (
                Some("int" | "enum" | "bool" | "ULongLong" | "double" | "Number" | "FieldOfView"),
                None,
            ) => FbxValue::Number(f64::NAN),
            (
                Some(
                    "Color" | "ColorRGB" | "Vector3D" | "Lcl_Translation" | "Lcl_Rotation"
                    | "Lcl_Scaling",
                ),
                Some(v),
            ) => FbxValue::Numbers(parse_number_array(v)),
            (_, Some(v)) => FbxValue::String(v.clone()),
            (_, None) => FbxValue::Undefined,
        };

        let text = |s: Option<String>| s.map(FbxValue::String).unwrap_or(FbxValue::Undefined);
        let mut entry = FbxObject::default();
        entry.set("type", text(type1));
        entry.set("type2", text(type2));
        entry.set("flag", text(flag));
        entry.set("value", value);

        // These props go on the parent's parent (the node holding
        // `Properties70`).
        let depth = self.stack.len();
        if depth >= 2 {
            self.stack[depth - 2]
                .0
                .set(inner_name, FbxValue::Object(entry));
        }
    }
}

// ---------------------------------------------------------------------------
// BinaryParser

struct BinaryReader<'a> {
    data: &'a [u8],
    offset: usize,
}

impl<'a> BinaryReader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let end = self.offset.checked_add(n).filter(|&e| e <= self.data.len());
        let Some(end) = end else {
            return Err(fbx_error(
                "binary",
                format!("read of {n} bytes past the end at {}", self.offset),
            ));
        };
        let bytes = &self.data[self.offset..end];
        self.offset = end;
        Ok(bytes)
    }

    fn u8(&mut self) -> Result<u8, Error> {
        Ok(self.take(1)?[0])
    }

    fn u32(&mut self) -> Result<u32, Error> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn u64(&mut self) -> Result<f64, Error> {
        let low = self.u32()? as f64;
        let high = self.u32()? as f64;
        Ok(high * 4294967296.0 + low)
    }

    fn i64(&mut self) -> Result<f64, Error> {
        Ok(i64::from_le_bytes(self.take(8)?.try_into().unwrap()) as f64)
    }

    /// `getString( size )`: cut at the first NUL, decoded as UTF-8.
    fn string(&mut self, size: usize) -> Result<String, Error> {
        let bytes = self.take(size)?;
        let bytes = match bytes.iter().position(|&b| b == 0) {
            Some(nul) => &bytes[..nul],
            None => bytes,
        };
        Ok(decode_utf8(bytes))
    }

    fn array(&mut self, kind: u8, length: usize) -> Result<FbxValue, Error> {
        Ok(match kind {
            b'b' | b'c' => FbxValue::Bools(self.take(length)?.iter().map(|b| b & 1 == 1).collect()),
            b'd' => FbxValue::Numbers(
                self.take(length * 8)?
                    .chunks_exact(8)
                    .map(|c| f64::from_le_bytes(c.try_into().unwrap()))
                    .collect(),
            ),
            b'f' => FbxValue::Numbers(
                self.take(length * 4)?
                    .chunks_exact(4)
                    .map(|c| f64::from(f32::from_le_bytes(c.try_into().unwrap())))
                    .collect(),
            ),
            b'i' => FbxValue::Numbers(
                self.take(length * 4)?
                    .chunks_exact(4)
                    .map(|c| f64::from(i32::from_le_bytes(c.try_into().unwrap())))
                    .collect(),
            ),
            _ => FbxValue::Numbers(
                self.take(length * 8)?
                    .chunks_exact(8)
                    .map(|c| i64::from_le_bytes(c.try_into().unwrap()) as f64)
                    .collect(),
            ),
        })
    }
}

/// `new TextDecoder().decode( bytes )`: UTF-8, a leading BOM dropped.
fn decode_utf8(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    String::from_utf8_lossy(bytes).into_owned()
}

fn fbx_error(what: &'static str, value: String) -> Error {
    Error::UnsupportedFormat { what, value }
}

struct BinaryNode {
    name: String,
    object: FbxObject,
    single_property: bool,
    property_list: Vec<FbxValue>,
}

struct BinaryParser;

impl BinaryParser {
    fn parse(buffer: &[u8]) -> Result<FbxObject, Error> {
        let mut reader = BinaryReader {
            data: buffer,
            offset: 0,
        };
        reader.take(23)?; // the magic
        let version = reader.u32()?;
        if version < 6400 {
            return Err(fbx_error("FBX FileVersion", version.to_string()));
        }
        let mut all_nodes = FbxObject::default();
        while !Self::end_of_content(&reader) {
            if let Some(node) = Self::parse_node(&mut reader, version)? {
                all_nodes.set(node.name.clone(), FbxValue::Object(node.object));
            }
        }
        Ok(all_nodes)
    }

    fn end_of_content(reader: &BinaryReader) -> bool {
        let size = reader.data.len();
        if size.is_multiple_of(16) {
            ((reader.offset + 160 + 16) & !0xf) >= size
        } else {
            reader.offset + 160 + 16 >= size
        }
    }

    fn parse_node(reader: &mut BinaryReader, version: u32) -> Result<Option<BinaryNode>, Error> {
        let wide = version >= 7500;
        let end_offset = if wide {
            reader.u64()?
        } else {
            f64::from(reader.u32()?)
        };
        let num_properties = if wide {
            reader.u64()?
        } else {
            f64::from(reader.u32()?)
        };
        if wide {
            reader.u64()?;
        } else {
            reader.u32()?;
        }
        let name_len = reader.u8()? as usize;
        let name = reader.string(name_len)?;

        if end_offset == 0.0 {
            return Ok(None);
        }

        let mut property_list = Vec::new();
        for _ in 0..num_properties as usize {
            property_list.push(Self::parse_property(reader)?);
        }

        let mut node = BinaryNode {
            name: String::new(),
            object: FbxObject::default(),
            single_property: num_properties == 1.0 && reader.offset as f64 == end_offset,
            property_list: Vec::new(),
        };
        node.object
            .set("singleProperty", FbxValue::Bool(node.single_property));

        while end_offset > reader.offset as f64 {
            if let Some(sub) = Self::parse_node(reader, version)? {
                Self::parse_sub_node(&name, &mut node, sub);
            }
        }

        let id = property_list.first().cloned();
        let attr_name = property_list.get(1).cloned();
        let attr_type = property_list.get(2).cloned();

        node.object
            .set("propertyList", FbxValue::List(property_list.clone()));
        if let Some(FbxValue::Number(id)) = id {
            node.object.set("id", FbxValue::Number(id));
        }
        match attr_name {
            Some(FbxValue::String(s)) if s.is_empty() => {}
            None => {}
            Some(v) => node.object.set("attrName", v),
        }
        match attr_type {
            Some(FbxValue::String(s)) if s.is_empty() => {}
            None => {}
            Some(v) => node.object.set("attrType", v),
        }
        if !name.is_empty() {
            node.object.set("name", FbxValue::String(name.clone()));
        }
        node.name = name;
        node.property_list = property_list;
        Ok(Some(node))
    }

    fn parse_sub_node(name: &str, node: &mut BinaryNode, sub: BinaryNode) {
        let object = &mut node.object;
        if sub.single_property {
            let value = sub.property_list[0].clone();
            if matches!(
                value,
                FbxValue::Numbers(_) | FbxValue::Bools(_) | FbxValue::List(_)
            ) {
                let mut sub_object = sub.object;
                sub_object.set("a", value);
                object.set(sub.name, FbxValue::Object(sub_object));
            } else {
                object.set(sub.name, value);
            }
        } else if name == "Connections" && sub.name == "C" {
            let array: Vec<FbxValue> = sub.property_list.into_iter().skip(1).collect();
            match object.get_mut("connections") {
                Some(FbxValue::List(list)) => list.push(FbxValue::List(array)),
                _ => object.set("connections", FbxValue::List(vec![FbxValue::List(array)])),
            }
        } else if sub.name == "Properties70" {
            for (key, value) in sub.object.entries {
                object.set(key, value);
            }
        } else if name == "Properties70" && sub.name == "P" {
            let list = &sub.property_list;
            let text = |i: usize| list.get(i).cloned().unwrap_or(FbxValue::Undefined);
            let mut inner_name = list
                .first()
                .and_then(FbxValue::as_str)
                .unwrap_or("")
                .to_string();
            let mut type1 = list
                .get(1)
                .and_then(FbxValue::as_str)
                .unwrap_or("")
                .to_string();
            if inner_name.starts_with("Lcl ") {
                inner_name = inner_name.replacen("Lcl ", "Lcl_", 1);
            }
            if type1.starts_with("Lcl ") {
                type1 = type1.replacen("Lcl ", "Lcl_", 1);
            }
            let value = if matches!(type1.as_str(), "Color" | "ColorRGB" | "Vector" | "Vector3D")
                || type1.starts_with("Lcl_")
            {
                FbxValue::List(vec![text(4), text(5), text(6)])
            } else {
                text(4)
            };
            let mut entry = FbxObject::default();
            entry.set("type", FbxValue::String(type1));
            entry.set("type2", text(2));
            entry.set("flag", text(3));
            entry.set("value", normalize_list(value));
            object.set(inner_name, FbxValue::Object(entry));
        } else if !object.has(&sub.name) {
            if let Some(id) = sub.object.id() {
                let mut dictionary = FbxObject::default();
                dictionary.set(js_key(id), FbxValue::Object(sub.object));
                object.set(sub.name, FbxValue::Object(dictionary));
            } else {
                object.set(sub.name, FbxValue::Object(sub.object));
            }
        } else if sub.name == "PoseNode" {
            let existing = object.get_mut("PoseNode").unwrap();
            if !matches!(existing, FbxValue::List(_)) {
                let first = std::mem::replace(existing, FbxValue::Undefined);
                *existing = FbxValue::List(vec![first]);
            }
            if let FbxValue::List(list) = existing {
                list.push(FbxValue::Object(sub.object));
            }
        } else {
            let key = match sub.object.id() {
                Some(id) => js_key(id),
                None => "undefined".to_string(),
            };
            if let Some(FbxValue::Object(existing)) = object.get_mut(&sub.name) {
                if !existing.has(&key) {
                    existing.set(key, FbxValue::Object(sub.object));
                }
            }
        }
    }

    fn parse_property(reader: &mut BinaryReader) -> Result<FbxValue, Error> {
        let kind = reader.u8()?;
        Ok(match kind {
            b'C' => FbxValue::Bool(reader.u8()? & 1 == 1),
            b'D' => FbxValue::Number(f64::from_le_bytes(reader.take(8)?.try_into().unwrap())),
            b'F' => FbxValue::Number(f64::from(f32::from_le_bytes(
                reader.take(4)?.try_into().unwrap(),
            ))),
            b'I' => FbxValue::Number(f64::from(i32::from_le_bytes(
                reader.take(4)?.try_into().unwrap(),
            ))),
            b'L' => FbxValue::Number(reader.i64()?),
            b'R' => {
                let length = reader.u32()? as usize;
                FbxValue::Bytes(reader.take(length)?.to_vec())
            }
            b'S' => {
                let length = reader.u32()? as usize;
                FbxValue::String(reader.string(length)?)
            }
            b'Y' => FbxValue::Number(f64::from(i16::from_le_bytes(
                reader.take(2)?.try_into().unwrap(),
            ))),
            b'b' | b'c' | b'd' | b'f' | b'i' | b'l' => {
                let array_length = reader.u32()? as usize;
                let encoding = reader.u32()?;
                let compressed_length = reader.u32()? as usize;
                if encoding == 0 {
                    reader.array(kind, array_length)?
                } else {
                    let compressed = reader.take(compressed_length)?;
                    let data = miniz_oxide::inflate::decompress_to_vec_zlib(compressed)
                        .map_err(|e| fbx_error("FBX zlib array", format!("{e:?}")))?;
                    let mut inner = BinaryReader {
                        data: &data,
                        offset: 0,
                    };
                    inner.array(kind, array_length)?
                }
            }
            other => return Err(fbx_error("FBX property type", (other as char).to_string())),
        })
    }
}

/// A `[ a, b, c ]` of numbers as a numeric array, the same JS value.
fn normalize_list(value: FbxValue) -> FbxValue {
    match value {
        FbxValue::List(items) if items.iter().all(|v| matches!(v, FbxValue::Number(_))) => {
            FbxValue::Numbers(items.iter().map(|v| v.as_number().unwrap()).collect())
        }
        other => other,
    }
}

// ---------------------------------------------------------------------------
// Format detection

const BINARY_MAGIC: &[u8] = b"Kaydara FBX Binary  \0";

/// `isFbxFormatBinary( buffer )`.
pub fn is_fbx_format_binary(buffer: &[u8]) -> bool {
    buffer.len() >= BINARY_MAGIC.len() && &buffer[..BINARY_MAGIC.len()] == BINARY_MAGIC
}

/// `isFbxFormatASCII( text )`, its sampling of characters 0, 1, 3, 6, 10, ...
/// kept as it is.
fn is_fbx_format_ascii(text: &str) -> bool {
    const CORRECT: [char; 20] = [
        'K', 'a', 'y', 'd', 'a', 'r', 'a', '\\', 'F', 'B', 'X', '\\', 'B', 'i', 'n', 'a', 'r', 'y',
        '\\', '\\',
    ];
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut start = 0usize;
    let mut cursor = 0usize;
    for expected in CORRECT {
        let result = units.get(start).copied();
        start = start.saturating_add(cursor + 1).min(units.len());
        cursor += 1;
        if result == Some(expected as u16) {
            return false;
        }
    }
    true
}

/// `getFbxVersion( text )`.
fn get_fbx_version(text: &str) -> Result<f64, Error> {
    let marker = "FBXVersion: ";
    let mut from = 0;
    while let Some(i) = text[from..].find(marker) {
        let start = from + i + marker.len();
        let digits: String = text[start..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if !digits.is_empty() {
            return Ok(js_parse_int(&digits));
        }
        from = start;
    }
    Err(fbx_error("FBX version", "no FBXVersion".to_string()))
}

/// The FBX tree of a file, binary or ASCII: `BinaryParser().parse()` or
/// `TextParser().parse()` as `FBXLoader.parse()` picks them.
pub fn parse_fbx_tree(buffer: &[u8]) -> Result<FbxObject, Error> {
    if is_fbx_format_binary(buffer) {
        return BinaryParser::parse(buffer);
    }
    let text = decode_utf8(buffer);
    if !is_fbx_format_ascii(&text) {
        return Err(fbx_error("FBX format", "unknown".to_string()));
    }
    let version = get_fbx_version(&text)?;
    if version < 7000.0 {
        return Err(fbx_error("FBX FileVersion", js_key(version)));
    }
    TextParser::parse(&text)
}

// ---------------------------------------------------------------------------
// FBXTreeParser

#[derive(Clone, Debug)]
struct Connection {
    id: f64,
    relationship: Option<String>,
}

#[derive(Clone, Debug, Default)]
struct Relationships {
    parents: Vec<Connection>,
    children: Vec<Connection>,
}

/// One cluster: a bone's vertex indices, weights and bind transform.
#[derive(Clone, Debug)]
struct RawBone {
    id: f64,
    indices: Vec<f64>,
    weights: Vec<f64>,
    transform_link: Matrix4,
}

#[derive(Clone, Debug)]
struct SkeletonDef {
    id: String,
    raw_bones: Vec<RawBone>,
    bones: Vec<Option<ObjectRef>>,
}

#[derive(Clone, Debug)]
struct RawMorphTarget {
    name: Option<String>,
    geo_id: f64,
}

#[derive(Clone, Debug)]
struct MorphTargetDef {
    raw_targets: Vec<RawMorphTarget>,
}

/// An `AnimationCurve`: key times in seconds and values.
#[derive(Clone, Debug)]
struct Curve {
    times: Vec<f64>,
    values: Vec<f64>,
}

#[derive(Clone, Debug, Default)]
struct Curves {
    x: Option<Curve>,
    y: Option<Curve>,
    z: Option<Curve>,
    morph: Option<Curve>,
}

impl Curves {
    fn any(&self) -> bool {
        self.x.is_some() || self.y.is_some() || self.z.is_some() || self.morph.is_some()
    }
}

#[derive(Clone, Debug)]
struct CurveNode {
    attr: String,
    curves: Curves,
}

/// `getTransformData()`'s `transformData`.
#[derive(Clone, Debug, Default)]
struct TransformData {
    inherit_type: Option<f64>,
    euler_order: Option<Option<EulerOrder>>,
    translation: Option<[f64; 3]>,
    pre_rotation: Option<[f64; 3]>,
    rotation: Option<[f64; 3]>,
    post_rotation: Option<[f64; 3]>,
    scale: Option<[f64; 3]>,
    scaling_offset: Option<[f64; 3]>,
    scaling_pivot: Option<[f64; 3]>,
    rotation_offset: Option<[f64; 3]>,
    rotation_pivot: Option<[f64; 3]>,
    parent_matrix: Option<Matrix4>,
    parent_matrix_world: Option<Matrix4>,
}

/// One image: a file name, or the file's embedded bytes.
#[derive(Clone, Debug)]
enum FbxImage {
    File(String),
    Embedded {
        bytes: Vec<u8>,
        mime: &'static str,
    },
    /// An embedded image of a type three's loader does not decode: three
    /// falls back to its file name, so does this.
    Unsupported(String),
}

/// What the loader read about each texture, beside the [`Texture`] itself.
#[derive(Clone, Debug)]
pub struct FbxTexture {
    /// `texture.ID`.
    pub id: f64,
    /// `texture.name`.
    pub name: String,
    /// The image's file name (`images[ id ]`), `None` for an embedded one.
    pub file: Option<String>,
    /// The texture.
    pub texture: Texture,
    /// `texture.wrapS` / `wrapT` are `RepeatWrapping` (else clamp).
    pub repeat_wrap: [bool; 2],
    /// `texture.repeat`.
    pub repeat: [f64; 2],
    /// `texture.offset`.
    pub offset: [f64; 2],
}

/// The result of a load: `FBXLoader.parse()`' group and its `animations`,
/// plus the side tables the port keeps because an `Object3D` carries no camera
/// projection.
pub struct Fbx {
    /// The group three returns: its own `Group`, or the file's single top-level
    /// group when there is exactly one.
    pub group: ObjectRef,
    /// `group.animations`.
    pub animations: Vec<AnimationClip>,
    /// The cameras the file holds, each with its node in the tree.
    pub cameras: Vec<PerspectiveCamera>,
    /// The textures, by their FBX id, in parse order.
    pub textures: Vec<FbxTexture>,
    /// `group.userData.unitScaleFactor`.
    pub unit_scale_factor: Option<f64>,
    /// The parsed FBX tree, for anything not ported.
    pub tree: FbxObject,
}

impl Fbx {
    /// The [`SceneResolver`] for the group, with every skinned mesh's
    /// `morphTargetInfluences` registered, so a mixer on the group writes
    /// into the tree.
    pub fn scene_resolver(&self) -> SceneResolver {
        let mut resolver = SceneResolver::new(self.group.clone());
        self.group.traverse(&mut |node| {
            let influences = match &node.borrow().payload {
                Payload::SkinnedMesh(skin) => Some(skin.morph_target_influences.clone()),
                _ => None,
            };
            if let Some(influences) = influences {
                resolver.add_morph_target_influences(node, influences);
            }
        });
        resolver
    }
}

/// Port of `FBXLoader`.
#[derive(Clone, Debug, Default)]
pub struct FbxLoader {
    /// `loader.trimAnimationClips`: cut each clip to its stack's local
    /// start and stop.
    pub trim_animation_clips: bool,
}

impl FbxLoader {
    /// `new FBXLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.load( url )`, synchronously: read the file and parse it, its
    /// textures resolved beside it.
    pub fn load(&self, path: impl AsRef<Path>) -> Result<Fbx, Error> {
        let path = path.as_ref();
        let bytes = crate::io::read(path)?;
        let base = path.parent().map(Path::to_path_buf).unwrap_or_default();
        self.parse(&bytes, base)
    }

    /// `loader.parse( buffer, path )`.
    pub fn parse(&self, buffer: &[u8], base: PathBuf) -> Result<Fbx, Error> {
        let tree = parse_fbx_tree(buffer)?;
        TreeParser::new(&tree, base, self.trim_animation_clips)?.parse()
    }
}

struct TreeParser<'a> {
    tree: &'a FbxObject,
    objects: &'a FbxObject,
    base: PathBuf,
    trim: bool,
    connections: HashMap<u64, Relationships>,
    /// `model.ID`, by the port object's id.
    model_ids: HashMap<u32, f64>,
    /// `model.userData.transformData`, by the port object's id.
    transform_data: HashMap<u32, TransformData>,
    cameras: Vec<PerspectiveCamera>,
    textures: Vec<FbxTexture>,
    negative_material_indices: bool,
}

/// Geometry per FBX id, with what `createMesh` reads off it.
struct ParsedGeometry {
    geometry: BufferGeometry,
    /// `geometry.FBX_Deformer`: the skeleton's deformer id.
    deformer: Option<String>,
}

fn empty_object() -> &'static FbxObject {
    static EMPTY: std::sync::OnceLock<FbxObject> = std::sync::OnceLock::new();
    EMPTY.get_or_init(FbxObject::default)
}

/// `getEulerOrder( order )`: the intrinsic order three uses for the FBX
/// extrinsic one; `None` is three's `undefined` (an order past the table).
fn get_euler_order(order: f64) -> Option<EulerOrder> {
    let order = if order.is_nan() || order == 0.0 {
        0.0
    } else {
        order
    };
    if order == 6.0 {
        return Some(EulerOrder::ZYX);
    }
    match order {
        o if o == 0.0 => Some(EulerOrder::ZYX),
        o if o == 1.0 => Some(EulerOrder::YZX),
        o if o == 2.0 => Some(EulerOrder::XZY),
        o if o == 3.0 => Some(EulerOrder::ZXY),
        o if o == 4.0 => Some(EulerOrder::YXZ),
        o if o == 5.0 => Some(EulerOrder::XYZ),
        _ => None,
    }
}

fn deg_to_rad(d: f64) -> f64 {
    d * (PI / 180.0)
}

/// `convertFBXTimeToSeconds( time )`.
fn fbx_time_to_seconds(time: f64) -> f64 {
    time / 46186158000.0
}

/// A `Matrix4` from 16 numbers (`fromArray`).
fn matrix_from(values: &[f64]) -> Matrix4 {
    let mut m = Matrix4::identity();
    let mut padded = [f64::NAN; 16];
    for (i, v) in values.iter().take(16).enumerate() {
        padded[i] = *v;
    }
    m.from_array(&padded, 0);
    m
}

/// `new Color().fromArray( value )` decoded from sRGB to the working space.
fn srgb_color(value: &FbxValue) -> Color {
    let [r, g, b] = value.numbers3();
    let mut color = Color::default();
    color.set_rgb(r, g, b, ColorSpace::Srgb);
    color
}

/// `generateTransform( transformData )`.
fn generate_transform(data: &TransformData) -> Matrix4 {
    let mut translation_m = Matrix4::identity();
    let mut pre_rotation_m = Matrix4::identity();
    let mut rotation_m = Matrix4::identity();
    let mut post_rotation_m = Matrix4::identity();
    let mut scaling_m = Matrix4::identity();
    let mut scaling_pivot_m = Matrix4::identity();
    let mut scaling_offset_m = Matrix4::identity();
    let mut rotation_offset_m = Matrix4::identity();
    let mut rotation_pivot_m = Matrix4::identity();
    let mut parent_gx = Matrix4::identity();
    let mut parent_lx = Matrix4::identity();
    let mut global_t = Matrix4::identity();

    let inherit_type = match data.inherit_type {
        Some(t) if t != 0.0 && !t.is_nan() => t,
        _ => 0.0,
    };

    if let Some([x, y, z]) = data.translation {
        translation_m.set_position(x, y, z);
    }

    let default_order = EulerOrder::ZYX;
    let euler = |v: [f64; 3], order: EulerOrder| {
        Euler::new_with_order(deg_to_rad(v[0]), deg_to_rad(v[1]), deg_to_rad(v[2]), order)
    };

    if let Some(v) = data.pre_rotation {
        pre_rotation_m.make_rotation_from_euler(&euler(v, default_order));
    }
    if let Some(v) = data.rotation {
        let order = data.euler_order.flatten().unwrap_or(default_order);
        rotation_m.make_rotation_from_euler(&euler(v, order));
    }
    if let Some(v) = data.post_rotation {
        post_rotation_m.make_rotation_from_euler(&euler(v, default_order));
        post_rotation_m.invert();
    }
    if let Some([x, y, z]) = data.scale {
        scaling_m.scale(&Vector3::new(x, y, z));
    }
    if let Some([x, y, z]) = data.scaling_offset {
        scaling_offset_m.set_position(x, y, z);
    }
    if let Some([x, y, z]) = data.scaling_pivot {
        scaling_pivot_m.set_position(x, y, z);
    }
    if let Some([x, y, z]) = data.rotation_offset {
        rotation_offset_m.set_position(x, y, z);
    }
    if let Some([x, y, z]) = data.rotation_pivot {
        rotation_pivot_m.set_position(x, y, z);
    }

    if let Some(world) = data.parent_matrix_world {
        parent_lx.copy(&data.parent_matrix.unwrap_or_else(Matrix4::identity));
        parent_gx.copy(&world);
    }

    let mut lrm = pre_rotation_m;
    lrm.multiply(&rotation_m).multiply(&post_rotation_m);

    let mut parent_grm = Matrix4::identity();
    parent_grm.extract_rotation(&parent_gx);

    let mut parent_tm = Matrix4::identity();
    parent_tm.copy_position(&parent_gx);

    let mut parent_grsm = parent_tm;
    parent_grsm.invert().multiply(&parent_gx);
    let mut parent_gsm = parent_grm;
    parent_gsm.invert().multiply(&parent_grsm);
    let lsm = scaling_m;

    let mut global_rs = Matrix4::identity();
    if inherit_type == 0.0 {
        global_rs
            .copy(&parent_grm)
            .multiply(&lrm)
            .multiply(&parent_gsm)
            .multiply(&lsm);
    } else if inherit_type == 1.0 {
        global_rs
            .copy(&parent_grm)
            .multiply(&parent_gsm)
            .multiply(&lrm)
            .multiply(&lsm);
    } else {
        let mut scale = Vector3::ZERO;
        scale.set_from_matrix_scale(&parent_lx);
        let mut parent_lsm = Matrix4::identity();
        parent_lsm.scale(&scale);
        let mut parent_lsm_inv = parent_lsm;
        parent_lsm_inv.invert();
        let mut parent_gsm_no_local = parent_gsm;
        parent_gsm_no_local.multiply(&parent_lsm_inv);
        global_rs
            .copy(&parent_grm)
            .multiply(&lrm)
            .multiply(&parent_gsm_no_local)
            .multiply(&lsm);
    }

    let mut rotation_pivot_inv = rotation_pivot_m;
    rotation_pivot_inv.invert();
    let mut scaling_pivot_inv = scaling_pivot_m;
    scaling_pivot_inv.invert();

    let mut transform = translation_m;
    transform
        .multiply(&rotation_offset_m)
        .multiply(&rotation_pivot_m)
        .multiply(&pre_rotation_m)
        .multiply(&rotation_m)
        .multiply(&post_rotation_m)
        .multiply(&rotation_pivot_inv)
        .multiply(&scaling_offset_m)
        .multiply(&scaling_pivot_m)
        .multiply(&scaling_m)
        .multiply(&scaling_pivot_inv);

    let mut local_t = Matrix4::identity();
    local_t.copy_position(&transform);

    let mut global_translation = parent_gx;
    global_translation.multiply(&local_t);
    global_t.copy_position(&global_translation);

    let mut transform = global_t;
    transform.multiply(&global_rs);

    parent_gx.invert();
    transform.premultiply(&parent_gx);
    transform
}

fn vec3(value: Option<&FbxValue>) -> Option<[f64; 3]> {
    value.map(FbxValue::numbers3)
}

impl<'a> TreeParser<'a> {
    fn new(tree: &'a FbxObject, base: PathBuf, trim: bool) -> Result<Self, Error> {
        let objects = tree
            .object("Objects")
            .ok_or_else(|| fbx_error("FBX tree", "no Objects".to_string()))?;
        Ok(Self {
            tree,
            objects,
            base,
            trim,
            connections: HashMap::new(),
            model_ids: HashMap::new(),
            transform_data: HashMap::new(),
            cameras: Vec::new(),
            textures: Vec::new(),
            negative_material_indices: false,
        })
    }

    fn rel(&self, id: f64) -> Option<&Relationships> {
        self.connections.get(&id_key(id))
    }

    fn rel_or_empty(&self, id: f64) -> Relationships {
        self.rel(id).cloned().unwrap_or_default()
    }

    /// `fbxTree.Objects[ kind ]`.
    fn kind(&self, kind: &str) -> &'a FbxObject {
        self.objects.object(kind).unwrap_or(empty_object())
    }

    /// `fbxTree.Objects[ kind ][ id ]`.
    fn node(&self, kind: &str, id: f64) -> Option<&'a FbxObject> {
        self.kind(kind).object(&js_key(id))
    }

    fn parse(mut self) -> Result<Fbx, Error> {
        self.parse_connections();
        let images = self.parse_images();
        let textures = self.parse_textures(&images);
        let materials = self.parse_materials(&textures);
        let (mut skeletons, morph_targets) = self.parse_deformers();
        let geometry_map = self.parse_geometries(&skeletons, &morph_targets)?;
        self.parse_scene(&mut skeletons, geometry_map, &materials)
    }

    fn parse_connections(&mut self) {
        let Some(FbxValue::List(raw)) = self
            .tree
            .object("Connections")
            .and_then(|c| c.get("connections"))
        else {
            return;
        };
        for raw_connection in raw {
            let FbxValue::List(items) = raw_connection else {
                continue;
            };
            let from = items.first().map(FbxValue::to_number).unwrap_or(f64::NAN);
            let to = items.get(1).map(FbxValue::to_number).unwrap_or(f64::NAN);
            let relationship = items.get(2).and_then(FbxValue::as_str).map(str::to_string);
            self.connections
                .entry(id_key(from))
                .or_default()
                .parents
                .push(Connection {
                    id: to,
                    relationship: relationship.clone(),
                });
            self.connections
                .entry(id_key(to))
                .or_default()
                .children
                .push(Connection {
                    id: from,
                    relationship,
                });
        }
    }

    fn parse_images(&self) -> Vec<(String, FbxImage)> {
        let mut images: Vec<(String, FbxImage)> = Vec::new();
        let mut blobs: HashMap<String, FbxImage> = HashMap::new();
        let videos = self.kind("Video");
        for (node_id, video) in videos.iter() {
            let Some(video) = video.as_object() else {
                continue;
            };
            let filename = match video.get("RelativeFilename").and_then(FbxValue::as_str) {
                Some(f) if !f.is_empty() => f.to_string(),
                _ => video
                    .get("Filename")
                    .and_then(FbxValue::as_str)
                    .unwrap_or("")
                    .to_string(),
            };
            images.push((
                js_key(js_parse_int(node_id)),
                FbxImage::File(filename.clone()),
            ));
            let content = match video.get("Content") {
                Some(FbxValue::Bytes(b)) if !b.is_empty() => Some(b.clone()),
                Some(FbxValue::String(s)) if !s.is_empty() => Some(decode_base64(s)),
                _ => None,
            };
            if let Some(bytes) = content {
                let extension = filename.rsplit('.').next().unwrap_or("").to_lowercase();
                let mime = match extension.as_str() {
                    "bmp" => Some("image/bmp"),
                    "jpg" | "jpeg" => Some("image/jpeg"),
                    "png" => Some("image/png"),
                    "tif" => Some("image/tiff"),
                    "tga" => Some("image/tga"),
                    "webp" => Some("image/webp"),
                    _ => None,
                };
                match mime {
                    Some(mime) => {
                        blobs.insert(filename.clone(), FbxImage::Embedded { bytes, mime });
                    }
                    None => {
                        blobs.insert(filename.clone(), FbxImage::Unsupported(filename.clone()));
                    }
                }
            }
        }
        for (_, image) in images.iter_mut() {
            let FbxImage::File(filename) = image else {
                continue;
            };
            match blobs.get(filename.as_str()) {
                Some(FbxImage::Unsupported(_)) | None => {
                    let last = filename.rsplit('\\').next().unwrap_or("").to_string();
                    *image = FbxImage::File(last);
                }
                Some(blob) => *image = blob.clone(),
            }
        }
        images
    }

    fn parse_textures(&mut self, images: &[(String, FbxImage)]) -> HashMap<u64, usize> {
        let mut map = HashMap::new();
        let nodes = self.kind("Texture");
        for (node_id, node) in nodes.iter() {
            let Some(node) = node.as_object() else {
                continue;
            };
            let id = js_parse_int(node_id);
            let texture = self.parse_texture(node, images);
            map.insert(id_key(id), self.textures.len());
            self.textures.push(texture);
        }
        map
    }

    fn parse_texture(&self, node: &FbxObject, images: &[(String, FbxImage)]) -> FbxTexture {
        let id = node.id().unwrap_or(f64::NAN);
        let children = self.rel(id).map(|r| r.children.clone()).unwrap_or_default();
        let image = children.first().and_then(|child| {
            let key = js_key(child.id);
            images
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, image)| image.clone())
        });
        let (texture, file) = match &image {
            Some(FbxImage::File(name)) => {
                let texture = TextureLoader::new()
                    .load(self.base.join(name))
                    .unwrap_or_else(|_| placeholder_texture());
                (texture, Some(name.clone()))
            }
            Some(FbxImage::Embedded { bytes, mime }) => (
                TextureLoader::new()
                    .from_bytes(bytes, Some(mime))
                    .unwrap_or_else(|_| placeholder_texture()),
                None,
            ),
            Some(FbxImage::Unsupported(name)) => (placeholder_texture(), Some(name.clone())),
            None => (placeholder_texture(), None),
        };

        let wrap = |key: &str| node.prop(key).map(FbxValue::to_number).unwrap_or(0.0);
        let repeat_wrap = [wrap("WrapModeU") == 0.0, wrap("WrapModeV") == 0.0];
        texture.set_wrapping(
            if repeat_wrap[0] {
                Wrapping::Repeat
            } else {
                Wrapping::ClampToEdge
            },
            if repeat_wrap[1] {
                Wrapping::Repeat
            } else {
                Wrapping::ClampToEdge
            },
        );
        let mut repeat = [1.0, 1.0];
        if let Some(values) = node.prop("Scaling") {
            repeat = [values.index_number(0), values.index_number(1)];
            texture.set_repeat(repeat[0], repeat[1]);
        }
        let mut offset = [0.0, 0.0];
        if let Some(values) = node.prop("Translation") {
            offset = [values.index_number(0), values.index_number(1)];
            texture.set_offset(offset[0], offset[1]);
        }
        FbxTexture {
            id,
            name: node.attr_name().unwrap_or("").to_string(),
            file,
            texture,
            repeat_wrap,
            repeat,
            offset,
        }
    }

    fn get_texture(&self, textures: &HashMap<u64, usize>, id: f64) -> Option<Texture> {
        let mut id = id;
        if self.kind("LayeredTexture").has(&js_key(id)) {
            if let Some(first) = self.rel(id).and_then(|r| r.children.first()) {
                id = first.id;
            }
        }
        textures
            .get(&id_key(id))
            .map(|&i| self.textures[i].texture.clone())
    }

    fn parse_materials(
        &self,
        textures: &HashMap<u64, usize>,
    ) -> HashMap<u64, MeshBasicNodeMaterial> {
        let mut map = HashMap::new();
        for (node_id, node) in self.kind("Material").iter() {
            let Some(node) = node.as_object() else {
                continue;
            };
            if let Some(material) = self.parse_material(node, textures) {
                map.insert(id_key(js_parse_int(node_id)), material);
            }
        }
        map
    }

    fn parse_material(
        &self,
        node: &FbxObject,
        textures: &HashMap<u64, usize>,
    ) -> Option<MeshBasicNodeMaterial> {
        let id = node.id().unwrap_or(f64::NAN);
        let shading = match node.get("ShadingModel") {
            Some(FbxValue::Object(o)) => o
                .get("value")
                .and_then(FbxValue::as_str)
                .map(str::to_string),
            Some(FbxValue::String(s)) => Some(s.clone()),
            _ => None,
        };
        // Unused materials, with no connection, are ignored.
        self.rel(id)?;

        let white = Color::from_hex(0xffffff);
        let lambert = shading.as_deref().map(str::to_lowercase).as_deref() == Some("lambert");
        let mut material = if lambert {
            MeshBasicNodeMaterial::lambert(white)
        } else {
            MeshBasicNodeMaterial::phong(white)
        };

        // `parseParameters()` then `setValues()`; Lambert has no `shininess`
        // or `specular`, which `setValues()` skips.
        let number = |key: &str| node.prop(key).map(FbxValue::to_number);
        // `parseFloat( value )`: of a string, its leading number; of an
        // array, its first element (`String( [ a, b ] )` is `'a,b'`).
        let float = |key: &str| {
            node.prop(key).map(|v| match v {
                FbxValue::String(s) => js_parse_float(s),
                FbxValue::Numbers(a) => a.first().copied().unwrap_or(f64::NAN),
                other => other.to_number(),
            })
        };
        let color_type = |key: &str| {
            node.object(key)
                .and_then(|p| p.get("type"))
                .and_then(FbxValue::as_str)
                .map(str::to_string)
        };

        if let Some(v) = number("BumpFactor") {
            material.bump_scale = v;
        }
        if let Some(v) = node.prop("Diffuse") {
            material.color = srgb_color(v);
        } else if matches!(
            color_type("DiffuseColor").as_deref(),
            Some("Color" | "ColorRGB")
        ) {
            material.color = srgb_color(node.prop("DiffuseColor").unwrap_or(&FbxValue::Undefined));
        }
        if let Some(v) = number("DisplacementFactor") {
            material.displacement_scale = v;
        }
        if let Some(v) = node.prop("Emissive") {
            material.emissive = srgb_color(v);
        } else if matches!(
            color_type("EmissiveColor").as_deref(),
            Some("Color" | "ColorRGB")
        ) {
            material.emissive =
                srgb_color(node.prop("EmissiveColor").unwrap_or(&FbxValue::Undefined));
        }
        if let Some(v) = float("EmissiveFactor") {
            material.emissive_intensity = v;
        }
        let mut opacity = 1.0 - float("TransparencyFactor").unwrap_or(0.0);
        if opacity == 1.0 || opacity == 0.0 {
            opacity = float("Opacity").unwrap_or(1.0);
        }
        material.opacity = opacity;
        let mut transparent = opacity < 1.0;
        if let Some(v) = number("ReflectionFactor") {
            material.reflectivity = v;
        }
        if !lambert {
            if let Some(v) = number("Shininess") {
                material.shininess = v;
            }
            if let Some(v) = node.prop("Specular") {
                material.specular = srgb_color(v);
            } else if color_type("SpecularColor").as_deref() == Some("Color") {
                material.specular =
                    srgb_color(node.prop("SpecularColor").unwrap_or(&FbxValue::Undefined));
            }
        }

        let children = self.rel(id).map(|r| r.children.clone()).unwrap_or_default();
        for child in children {
            let texture = || self.get_texture(textures, child.id);
            match child.relationship.as_deref() {
                Some("Bump") => material.bump_map = texture(),
                Some("Maya|TEX_ao_map") => material.ao_map = texture(),
                Some("DiffuseColor" | "Maya|TEX_color_map") => {
                    material.map = texture();
                    if let Some(map) = &material.map {
                        map.set_color_space(ColorSpace::Srgb);
                    }
                }
                Some("DisplacementColor") => material.displacement_map = texture(),
                Some("EmissiveColor") => {
                    material.emissive_map = texture();
                    if let Some(map) = &material.emissive_map {
                        map.set_color_space(ColorSpace::Srgb);
                    }
                }
                Some("NormalMap" | "Maya|TEX_normal_map") => material.normal_map = texture(),
                // `envMap` takes an equirectangular texture in three; the
                // port's `env_map` is a cube texture, so the reflection map
                // is not carried.
                Some("ReflectionColor") => {}
                Some("SpecularColor") => {
                    material.specular_map = texture();
                    if let Some(map) = &material.specular_map {
                        map.set_color_space(ColorSpace::Srgb);
                    }
                }
                Some("TransparentColor" | "TransparencyFactor") => {
                    material.alpha_map = texture();
                    transparent = true;
                }
                _ => {}
            }
        }
        material.transparent = transparent;
        Some(material)
    }

    fn parse_deformers(&self) -> (Vec<SkeletonDef>, Vec<(String, MorphTargetDef)>) {
        let mut skeletons = Vec::new();
        let mut morph_targets = Vec::new();
        let deformers = self.kind("Deformer");
        for (node_id, node) in deformers.iter() {
            let Some(node) = node.as_object() else {
                continue;
            };
            let relationships = self.rel_or_empty(js_parse_int(node_id));
            match node.attr_type() {
                Some("Skin") => {
                    let mut raw_bones = Vec::new();
                    for child in &relationships.children {
                        let Some(bone_node) = deformers.object(&js_key(child.id)) else {
                            continue;
                        };
                        if bone_node.attr_type() != Some("Cluster") {
                            continue;
                        }
                        let transform_link =
                            matrix_from(bone_node.array("TransformLink").unwrap_or(&[]));
                        let (indices, weights) = if bone_node.has("Indexes") {
                            (
                                bone_node.array("Indexes").unwrap_or(&[]).to_vec(),
                                bone_node.array("Weights").unwrap_or(&[]).to_vec(),
                            )
                        } else {
                            (Vec::new(), Vec::new())
                        };
                        raw_bones.push(RawBone {
                            id: child.id,
                            indices,
                            weights,
                            transform_link,
                        });
                    }
                    let n = raw_bones.len();
                    skeletons.push(SkeletonDef {
                        id: node_id.to_string(),
                        raw_bones,
                        bones: vec![None; n],
                    });
                }
                Some("BlendShape") => {
                    let mut raw_targets = Vec::new();
                    for child in &relationships.children {
                        let Some(target) = deformers.object(&js_key(child.id)) else {
                            break;
                        };
                        // `if ( morphTargetNode.attrType !== 'BlendShapeChannel' ) return;`
                        if target.attr_type() != Some("BlendShapeChannel") {
                            return_early(&mut raw_targets);
                            break;
                        }
                        let geo_id = self
                            .rel(child.id)
                            .and_then(|r| r.children.iter().find(|c| c.relationship.is_none()))
                            .map(|c| c.id)
                            .unwrap_or(f64::NAN);
                        raw_targets.push(RawMorphTarget {
                            name: target.attr_name().map(str::to_string),
                            geo_id,
                        });
                    }
                    morph_targets.push((node_id.to_string(), MorphTargetDef { raw_targets }));
                }
                _ => {}
            }
        }
        (skeletons, morph_targets)
    }

    fn parse_geometries(
        &mut self,
        skeletons: &[SkeletonDef],
        morph_targets: &[(String, MorphTargetDef)],
    ) -> Result<Vec<(f64, ParsedGeometry)>, Error> {
        let mut map = Vec::new();
        let nodes = self.kind("Geometry");
        for (node_id, node) in nodes.iter() {
            let Some(node) = node.as_object() else {
                continue;
            };
            let id = js_parse_int(node_id);
            let relationships = self.rel_or_empty(id);
            match node.attr_type() {
                Some("Mesh") => {
                    if let Some(geometry) =
                        self.parse_mesh_geometry(&relationships, node, skeletons, morph_targets)
                    {
                        map.push((id, geometry));
                    }
                }
                Some("NurbsCurve") => {
                    return Err(fbx_error(
                        "FBX geometry",
                        "NurbsCurve (NURBSCurve is not ported)".to_string(),
                    ));
                }
                _ => {}
            }
        }
        Ok(map)
    }

    fn parse_mesh_geometry(
        &mut self,
        relationships: &Relationships,
        geo_node: &FbxObject,
        skeletons: &[SkeletonDef],
        morph_targets: &[(String, MorphTargetDef)],
    ) -> Option<ParsedGeometry> {
        let model_nodes: Vec<Option<&FbxObject>> = relationships
            .parents
            .iter()
            .map(|p| self.node("Model", p.id))
            .collect();
        if model_nodes.is_empty() {
            return None;
        }
        let mut skeleton = None;
        for child in &relationships.children {
            let key = js_key(child.id);
            if let Some(s) = skeletons.iter().find(|s| s.id == key) {
                skeleton = Some(s);
            }
        }
        let mut targets = Vec::new();
        for child in &relationships.children {
            let key = js_key(child.id);
            if let Some((_, m)) = morph_targets.iter().find(|(id, _)| *id == key) {
                targets.push(m);
            }
        }
        let model_node = model_nodes[0].unwrap_or(empty_object());
        let mut data = TransformData::default();
        if model_node.has("RotationOrder") {
            data.euler_order = Some(get_euler_order(
                model_node
                    .prop("RotationOrder")
                    .map(FbxValue::to_number)
                    .unwrap_or(f64::NAN),
            ));
        }
        if model_node.has("InheritType") {
            data.inherit_type = Some(inherit_type(model_node));
        }
        data.translation = vec3(model_node.prop("GeometricTranslation"));
        data.rotation = vec3(model_node.prop("GeometricRotation"));
        data.scale = vec3(model_node.prop("GeometricScaling"));
        let transform = generate_transform(&data);
        Some(self.gen_geometry(geo_node, skeleton, &targets, &transform))
    }

    fn gen_geometry(
        &mut self,
        geo_node: &FbxObject,
        skeleton: Option<&SkeletonDef>,
        morph_targets: &[&MorphTargetDef],
        pre_transform: &Matrix4,
    ) -> ParsedGeometry {
        // `geo.name = geoNode.attrName`: the port's geometry has no name.
        let mut geo = BufferGeometry::new();
        let geo_info = self.parse_geo_node(geo_node, skeleton);
        let buffers = self.gen_buffers(&geo_info);

        let mut position = BufferAttribute::new(f32s(&buffers.vertex), 3);
        position.apply_matrix4(pre_transform);
        geo.set_attribute("position", position);

        if !buffers.colors.is_empty() {
            geo.set_attribute("color", BufferAttribute::new(f32s(&buffers.colors), 3));
        }

        if skeleton.is_some() {
            let indices: Vec<u16> = buffers
                .weights_indices
                .iter()
                .map(|&v| js_to_uint16(v))
                .collect();
            geo.set_attribute(
                "skinIndex",
                BufferAttribute::from_typed(TypedArray::U16(indices), 4, false),
            );
            geo.set_attribute(
                "skinWeight",
                BufferAttribute::new(f32s(&buffers.vertex_weights), 4),
            );
        }

        if !buffers.normal.is_empty() {
            let mut normal_matrix = Matrix3::default();
            normal_matrix.get_normal_matrix(pre_transform);
            let mut normal = BufferAttribute::new(f32s(&buffers.normal), 3);
            normal.apply_normal_matrix(&normal_matrix);
            geo.set_attribute("normal", normal);
        }

        for (i, uv) in buffers.uvs.iter().enumerate() {
            let name = if i == 0 {
                "uv".to_string()
            } else {
                format!("uv{i}")
            };
            geo.set_attribute(&name, BufferAttribute::new(f32s(uv), 2));
        }

        if let Some(material) = &geo_info.material {
            if material.mapping_type != "AllSame" && !buffers.material_index.is_empty() {
                let indices = &buffers.material_index;
                let group_index = |v: f64| {
                    if v.is_finite() && v >= 0.0 {
                        v as usize
                    } else {
                        usize::MAX
                    }
                };
                let mut previous = indices[0];
                let mut start = 0usize;
                for (i, &current) in indices.iter().enumerate() {
                    if current != previous {
                        geo.add_group(start, i - start, group_index(previous));
                        previous = current;
                        start = i;
                    }
                }
                if let Some(last) = geo.groups.last() {
                    let last_index = last.start + last.count;
                    if last_index != indices.len() {
                        geo.add_group(
                            last_index,
                            indices.len() - last_index,
                            group_index(previous),
                        );
                    }
                }
                if geo.groups.is_empty() {
                    geo.add_group(0, indices.len(), group_index(indices[0]));
                }
            }
        }

        self.add_morph_targets(&mut geo, geo_node, morph_targets, pre_transform);

        ParsedGeometry {
            geometry: geo,
            deformer: skeleton.map(|s| s.id.clone()),
        }
    }

    fn parse_geo_node(&self, geo_node: &FbxObject, skeleton: Option<&SkeletonDef>) -> GeoInfo {
        let layer =
            |key: &str, i: usize| geo_node.object(key).and_then(|l| l.object(&i.to_string()));
        let mut info = GeoInfo {
            vertex_positions: geo_node.array("Vertices").unwrap_or(&[]).to_vec(),
            vertex_indices: geo_node.array("PolygonVertexIndex").unwrap_or(&[]).to_vec(),
            base_vertex_positions: None,
            color: None,
            material: None,
            normal: None,
            uv: None,
            weight_table: HashMap::new(),
            skeleton: skeleton.is_some(),
        };
        if let Some(color) = layer("LayerElementColor", 0).filter(|c| c.has("Colors")) {
            info.color = Some(parse_vertex_colors(color));
        }
        if let Some(material) = layer("LayerElementMaterial", 0) {
            info.material = Some(parse_material_indices(material));
        }
        if let Some(normal) = layer("LayerElementNormal", 0) {
            info.normal = Some(parse_normals(normal));
        }
        if geo_node.has("LayerElementUV") {
            let mut uvs = Vec::new();
            let mut i = 0;
            while let Some(uv) = layer("LayerElementUV", i) {
                if uv.has("UV") {
                    uvs.push(parse_uvs(uv));
                }
                i += 1;
            }
            info.uv = Some(uvs);
        }
        if let Some(skeleton) = skeleton {
            for (i, raw_bone) in skeleton.raw_bones.iter().enumerate() {
                for (j, &index) in raw_bone.indices.iter().enumerate() {
                    info.weight_table
                        .entry(id_key(index))
                        .or_insert_with(Vec::new)
                        .push((
                            i as f64,
                            raw_bone.weights.get(j).copied().unwrap_or(f64::NAN),
                        ));
                }
            }
        }
        info
    }

    fn gen_buffers(&mut self, info: &GeoInfo) -> Buffers {
        let mut buffers = Buffers::default();
        let mut polygon_index = 0usize;
        let mut face_length = 0usize;
        let mut face = Face::default();

        for (polygon_vertex_index, &raw_index) in info.vertex_indices.iter().enumerate() {
            let mut vertex_index = raw_index;
            let mut end_of_face = false;
            if vertex_index < 0.0 {
                vertex_index = f64::from(js_to_int32(vertex_index) ^ -1);
                end_of_face = true;
            }
            let mut weight_indices: Vec<f64> = Vec::new();
            let mut weights: Vec<f64> = Vec::new();

            face.position_indexes.extend([
                vertex_index * 3.0,
                vertex_index * 3.0 + 1.0,
                vertex_index * 3.0 + 2.0,
            ]);

            if let Some(color) = &info.color {
                let data = get_data(polygon_vertex_index, polygon_index, vertex_index, color);
                face.colors.extend([data[0], data[1], data[2]]);
            }

            if info.skeleton {
                if let Some(table) = info.weight_table.get(&id_key(vertex_index)) {
                    for &(id, weight) in table {
                        weights.push(weight);
                        weight_indices.push(id);
                    }
                }
                if weights.len() > 4 {
                    let mut w_index = [0.0f64; 4];
                    let mut weight4 = [0.0f64; 4];
                    for (wi, &weight) in weights.iter().enumerate() {
                        let mut current_weight = weight;
                        let mut current_index = weight_indices[wi];
                        for k in 0..4 {
                            if current_weight > weight4[k] {
                                let compared = weight4[k];
                                weight4[k] = current_weight;
                                current_weight = compared;
                                std::mem::swap(&mut w_index[k], &mut current_index);
                            }
                        }
                    }
                    weight_indices = w_index.to_vec();
                    weights = weight4.to_vec();
                }
                while weights.len() < 4 {
                    weights.push(0.0);
                    weight_indices.push(0.0);
                }
                for i in 0..4 {
                    face.weights.push(weights[i]);
                    face.weight_indices.push(weight_indices[i]);
                }
            }

            if let Some(normal) = &info.normal {
                let data = get_data(polygon_vertex_index, polygon_index, vertex_index, normal);
                face.normals.extend([data[0], data[1], data[2]]);
            }

            let mut material_index = f64::NAN;
            if let Some(material) = &info.material {
                if material.mapping_type != "AllSame" {
                    material_index =
                        get_data(polygon_vertex_index, polygon_index, vertex_index, material)[0];
                    if material_index < 0.0 {
                        self.negative_material_indices = true;
                        material_index = 0.0;
                    }
                }
            }

            if let Some(uvs) = &info.uv {
                for (i, uv) in uvs.iter().enumerate() {
                    let data = get_data(polygon_vertex_index, polygon_index, vertex_index, uv);
                    if face.uvs.len() <= i {
                        face.uvs.resize(i + 1, Vec::new());
                    }
                    face.uvs[i].push(data[0]);
                    face.uvs[i].push(data[1]);
                }
            }

            face_length += 1;
            face.material_index = material_index;

            if end_of_face {
                gen_face(&mut buffers, info, &face, face_length);
                polygon_index += 1;
                face_length = 0;
                face = Face::default();
            }
        }
        buffers
    }

    fn add_morph_targets(
        &mut self,
        parent_geo: &mut BufferGeometry,
        parent_geo_node: &FbxObject,
        morph_targets: &[&MorphTargetDef],
        pre_transform: &Matrix4,
    ) {
        if morph_targets.is_empty() {
            return;
        }
        parent_geo.morph_targets_relative = true;
        let mut morph_pre_transform = *pre_transform;
        morph_pre_transform.set_position(0.0, 0.0, 0.0);
        let mut attributes = Vec::new();
        for morph_target in morph_targets {
            for raw_target in &morph_target.raw_targets {
                if let Some(morph_geo_node) = self.node("Geometry", raw_target.geo_id) {
                    attributes.push(self.gen_morph_geometry(
                        parent_geo,
                        parent_geo_node,
                        morph_geo_node,
                        &morph_pre_transform,
                        raw_target.name.as_deref(),
                    ));
                }
            }
        }
        parent_geo.set_morph_attribute("position", attributes);
    }

    fn gen_morph_geometry(
        &mut self,
        parent_geo: &BufferGeometry,
        parent_geo_node: &FbxObject,
        morph_geo_node: &FbxObject,
        pre_transform: &Matrix4,
        name: Option<&str>,
    ) -> BufferAttribute {
        let base_positions = parent_geo_node.array("Vertices").unwrap_or(&[]).to_vec();
        let base_indices = parent_geo_node
            .array("PolygonVertexIndex")
            .unwrap_or(&[])
            .to_vec();
        let sparse = morph_geo_node.array("Vertices").unwrap_or(&[]);
        let morph_indices = morph_geo_node.array("Indexes").unwrap_or(&[]);
        let length = parent_geo
            .get_attribute("position")
            .map(|a| a.count() * 3)
            .unwrap_or(0);
        let mut morph_positions = vec![0.0f64; length];
        for (i, &index) in morph_indices.iter().enumerate() {
            let at = index * 3.0;
            if !(at >= 0.0) {
                continue;
            }
            let at = at as usize;
            for k in 0..3 {
                if at + k < length {
                    morph_positions[at + k] =
                        f64::from(sparse.get(i * 3 + k).copied().unwrap_or(f64::NAN) as f32);
                }
            }
        }
        let info = GeoInfo {
            vertex_positions: morph_positions,
            vertex_indices: base_indices,
            base_vertex_positions: Some(base_positions),
            color: None,
            material: None,
            normal: None,
            uv: None,
            weight_table: HashMap::new(),
            skeleton: false,
        };
        let buffers = self.gen_buffers(&info);
        let mut attribute = BufferAttribute::new(f32s(&buffers.vertex), 3);
        attribute.name = match name {
            Some(n) if !n.is_empty() => n.to_string(),
            _ => morph_geo_node.attr_name().unwrap_or("").to_string(),
        };
        attribute.apply_matrix4(pre_transform);
        attribute
    }

    fn parse_scene(
        mut self,
        skeletons: &mut [SkeletonDef],
        geometry_map: Vec<(f64, ParsedGeometry)>,
        materials: &HashMap<u64, MeshBasicNodeMaterial>,
    ) -> Result<Fbx, Error> {
        let mut scene_graph = Group::new();
        let model_map = self.parse_models(skeletons, &geometry_map, materials);

        for (id, model) in &model_map {
            let model_node = self.node("Model", *id).unwrap_or(empty_object());
            self.set_look_at_properties(model, *id, model_node, &scene_graph);
            let parents = self.rel_or_empty(*id).parents;
            for connection in &parents {
                if let Some((_, parent)) = model_map
                    .iter()
                    .find(|(pid, _)| id_key(*pid) == id_key(connection.id))
                {
                    parent.add(model);
                }
            }
            if model.parent().is_none() {
                scene_graph.add(model);
            }
        }

        let unit_scale_factor = self.add_global_scene_settings(&scene_graph);

        // The transforms, parents first.
        let mut order = Vec::new();
        scene_graph.traverse(&mut |node| order.push(node.clone()));
        for node in &order {
            let object_id = node.borrow().id;
            let Some(mut data) = self.transform_data.get(&object_id).cloned() else {
                continue;
            };
            if let Some(parent) = node.parent() {
                let p = parent.borrow();
                data.parent_matrix = Some(p.matrix);
                data.parent_matrix_world = Some(p.matrix_world);
            }
            let transform = generate_transform(&data);
            node.apply_matrix4(&transform);
            node.update_world_matrix(false, false);
        }

        // The bind pose for bones outside every cluster.
        let bind_pose = self.parse_pose_nodes();
        let mut cluster_bone_ids = HashSet::new();
        for skeleton in skeletons.iter() {
            for (i, _) in skeleton.raw_bones.iter().enumerate() {
                if let Some(Some(bone)) = skeleton.bones.get(i) {
                    if let Some(id) = self.model_ids.get(&bone.borrow().id) {
                        cluster_bone_ids.insert(id_key(*id));
                    }
                }
            }
        }
        let mut order = Vec::new();
        scene_graph.traverse(&mut |node| order.push(node.clone()));
        for node in &order {
            let (is_bone, object_id) = {
                let n = node.borrow();
                (n.object_type == "Bone", n.id)
            };
            let Some(&fbx_id) = self.model_ids.get(&object_id) else {
                continue;
            };
            if !is_bone || cluster_bone_ids.contains(&id_key(fbx_id)) {
                continue;
            }
            let Some(pose) = bind_pose.get(&js_key(fbx_id)) else {
                continue;
            };
            let mut temp = match node.parent() {
                Some(parent) => {
                    let mut m = parent.borrow().matrix_world;
                    m.invert();
                    m.multiply(pose);
                    m
                }
                None => *pose,
            };
            let mut n = node.borrow_mut();
            let (mut position, mut quaternion, mut scale) = (n.position, n.quaternion, n.scale);
            temp.decompose(&mut position, &mut quaternion, &mut scale);
            n.position = position;
            n.scale = scale;
            n.set_rotation_from_quaternion(&quaternion);
            n.update_matrix();
            n.matrix_world.copy(pose);
            let _ = &mut temp;
        }

        self.bind_skeleton(skeletons, &geometry_map, &model_map);

        let animations = AnimationParser {
            tree: &self,
            trim: self.trim,
        }
        .parse(&scene_graph)?;

        // A file whose models are already in one group: that group.
        let children = scene_graph.children();
        if children.len() == 1 && children[0].borrow().is_group {
            scene_graph = children[0].clone();
        }

        if let Some(up) = self
            .tree
            .object("GlobalSettings")
            .and_then(|g| g.prop("UpAxis"))
        {
            if up.to_number() == 2.0 {
                scene_graph.borrow_mut().set_rotation(-PI / 2.0, 0.0, 0.0);
            }
        }
        if let Some(factor) = unit_scale_factor {
            scene_graph
                .borrow_mut()
                .user_data
                .insert("unitScaleFactor".to_string(), serde_json::json!(factor));
        }

        if self.negative_material_indices {
            // `console.warn( 'THREE.FBXLoader: The FBX file contains invalid
            // (negative) material indices. ...' )`
        }

        Ok(Fbx {
            group: scene_graph,
            animations,
            cameras: std::mem::take(&mut self.cameras),
            textures: std::mem::take(&mut self.textures),
            unit_scale_factor,
            tree: self.tree.clone(),
        })
    }

    fn parse_models(
        &mut self,
        skeletons: &mut [SkeletonDef],
        geometry_map: &[(f64, ParsedGeometry)],
        materials: &HashMap<u64, MeshBasicNodeMaterial>,
    ) -> Vec<(f64, ObjectRef)> {
        let mut model_map: Vec<(f64, ObjectRef)> = Vec::new();
        let model_nodes = self.kind("Model");
        for (node_id, node) in model_nodes.iter() {
            let Some(node) = node.as_object() else {
                continue;
            };
            let id = js_parse_int(node_id);
            let relationships = self.rel_or_empty(id);
            let model = match self.build_skeleton(&relationships, skeletons, id, node.attr_name()) {
                Some(bone) => bone,
                None => {
                    let model = match node.attr_type() {
                        Some("Camera") => self.create_camera(&relationships),
                        Some("Light") => self.create_light(&relationships),
                        Some("Mesh") => self.create_mesh(&relationships, geometry_map, materials),
                        Some("LimbNode" | "Root") => Bone::new(),
                        _ => Group::new(),
                    };
                    {
                        let mut m = model.borrow_mut();
                        m.name = match node.attr_name() {
                            Some(n) if !n.is_empty() => sanitize_node_name(n),
                            _ => String::new(),
                        };
                        if let Some(n) = node.attr_name() {
                            m.user_data
                                .insert("originalName".to_string(), serde_json::json!(n));
                        }
                    }
                    self.model_ids.insert(model.borrow().id, id);
                    model
                }
            };
            self.get_transform_data(&model, node);
            match model_map.iter_mut().find(|(k, _)| id_key(*k) == id_key(id)) {
                Some(slot) => slot.1 = model,
                None => model_map.push((id, model)),
            }
        }
        model_map
    }

    fn build_skeleton(
        &mut self,
        relationships: &Relationships,
        skeletons: &mut [SkeletonDef],
        id: f64,
        name: Option<&str>,
    ) -> Option<ObjectRef> {
        let mut bone: Option<ObjectRef> = None;
        for parent in &relationships.parents {
            for skeleton in skeletons.iter_mut() {
                for i in 0..skeleton.raw_bones.len() {
                    if id_key(skeleton.raw_bones[i].id) != id_key(parent.id) {
                        continue;
                    }
                    let sub_bone = bone.take();
                    let new_bone = Bone::new();
                    {
                        let mut b = new_bone.borrow_mut();
                        b.matrix_world.copy(&skeleton.raw_bones[i].transform_link);
                        b.name = match name {
                            Some(n) if !n.is_empty() => sanitize_node_name(n),
                            _ => String::new(),
                        };
                        if let Some(n) = name {
                            b.user_data
                                .insert("originalName".to_string(), serde_json::json!(n));
                        }
                    }
                    self.model_ids.insert(new_bone.borrow().id, id);
                    skeleton.bones[i] = Some(new_bone.clone());
                    if let Some(sub) = sub_bone {
                        new_bone.add(&sub);
                    }
                    bone = Some(new_bone);
                }
            }
        }
        bone
    }

    fn node_attribute_of(&self, relationships: &Relationships) -> Option<&'a FbxObject> {
        let mut attribute = None;
        for child in &relationships.children {
            if let Some(attr) = self.node("NodeAttribute", child.id) {
                attribute = Some(attr);
            }
        }
        attribute
    }

    fn create_camera(&mut self, relationships: &Relationships) -> ObjectRef {
        let Some(attr) = self.node_attribute_of(relationships) else {
            return Object3D::new_node();
        };
        let number = |key: &str| attr.prop(key).map(FbxValue::to_number);
        let projection = if number("CameraProjectionType") == Some(1.0) {
            1
        } else {
            0
        };
        let near = number("NearPlane").map(|v| v / 1000.0).unwrap_or(1.0);
        let far = number("FarPlane").map(|v| v / 1000.0).unwrap_or(1000.0);
        let (mut width, mut height) = (1.0, 1.0);
        if let (Some(w), Some(h)) = (number("AspectWidth"), number("AspectHeight")) {
            width = w;
            height = h;
        }
        let aspect = width / height;
        let fov = number("FieldOfView").unwrap_or(45.0);
        let focal_length = if attr.has("FocalLength") {
            number("FocalLength")
        } else {
            None
        };
        if projection == 1 {
            // `console.warn( 'THREE.FBXLoader: Orthographic cameras not supported yet.' )`
            return Object3D::new_node();
        }
        let mut camera = PerspectiveCamera::new(fov, aspect, near, far);
        if let Some(f) = focal_length {
            camera.set_focal_length(f);
        }
        let node = camera.node.clone();
        self.cameras.push(camera);
        node
    }

    fn create_light(&self, relationships: &Relationships) -> ObjectRef {
        let Some(attr) = self.node_attribute_of(relationships) else {
            return Object3D::new_node();
        };
        let number = |key: &str| attr.prop(key).map(FbxValue::to_number);
        let light_type = number("LightType").unwrap_or(0.0);
        let color = match attr.prop("Color") {
            Some(v) => srgb_color(v),
            None => Color::from_hex(0xffffff),
        };
        let mut intensity = number("Intensity").map(|v| v / 100.0).unwrap_or(1.0);
        if number("CastLightOnObject") == Some(0.0) {
            intensity = 0.0;
        }
        let mut distance = 0.0;
        if let Some(end) = number("FarAttenuationEnd") {
            distance = if number("EnableFarAttenuation") == Some(0.0) {
                0.0
            } else {
                end
            };
        }
        let decay = 1.0;
        let model = match light_type {
            t if t == 0.0 => {
                let light = PointLight::new(color, intensity, distance);
                if let Some(l) = light.borrow_mut().payload.light_mut() {
                    l.decay = decay;
                }
                light
            }
            t if t == 1.0 => DirectionalLight::new(color, intensity),
            t if t == 2.0 => {
                let mut angle = PI / 3.0;
                let mut penumbra = 0.0;
                if let Some(outer) = number("OuterAngle") {
                    angle = deg_to_rad(outer);
                    if let Some(inner) = number("InnerAngle") {
                        penumbra = (1.0 - inner / outer).max(0.0);
                    }
                } else if let Some(inner) = number("InnerAngle") {
                    angle = deg_to_rad(inner);
                }
                let light = SpotLight::new(color, intensity);
                if let Some(l) = light.borrow_mut().payload.light_mut() {
                    l.distance = distance;
                    l.angle = angle;
                    l.penumbra = penumbra;
                    l.decay = decay;
                }
                light
            }
            // `console.warn( 'THREE.FBXLoader: Unknown light type ...' )`:
            // a PointLight with its defaults.
            _ => PointLight::new(color, intensity, 0.0),
        };
        if number("CastShadows") == Some(1.0) {
            let mut m = model.borrow_mut();
            m.cast_shadow = true;
            if let Some(l) = m.payload.light_mut() {
                l.cast_shadow = true;
            }
        }
        model
    }

    fn create_mesh(
        &self,
        relationships: &Relationships,
        geometry_map: &[(f64, ParsedGeometry)],
        materials_map: &HashMap<u64, MeshBasicNodeMaterial>,
    ) -> ObjectRef {
        let mut geometry: Option<&ParsedGeometry> = None;
        let mut materials: Vec<MeshBasicNodeMaterial> = Vec::new();
        for child in &relationships.children {
            if let Some((_, g)) = geometry_map
                .iter()
                .find(|(id, _)| id_key(*id) == id_key(child.id))
            {
                geometry = Some(g);
            }
            if let Some(m) = materials_map.get(&id_key(child.id)) {
                materials.push(m.clone());
            }
        }
        let array = materials.len() > 1;
        if materials.is_empty() {
            materials.push(MeshBasicNodeMaterial::phong(Color::from_hex(0xcccccc)));
        }
        let Some(parsed) = geometry else {
            // `geometry.attributes` of `null` throws in three.
            return Mesh::new(Rc::new(BufferGeometry::new()), materials.remove(0));
        };
        let mut geo = parsed.geometry.clone();
        if geo.get_attribute("color").is_some() {
            for m in &mut materials {
                m.vertex_colors = true;
            }
        }
        if !geo.groups.is_empty() {
            let mut needs_default = false;
            let n = materials.len();
            for group in &mut geo.groups {
                if group.material_index >= n {
                    group.material_index = n;
                    needs_default = true;
                }
            }
            if needs_default {
                materials.push(MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff)));
            }
        }
        let geometry = Rc::new(geo);
        if parsed.deformer.is_some() {
            let mut skin = if array {
                let mut s = SkinnedMesh::of(geometry, None);
                s.mesh.materials = materials;
                s
            } else {
                SkinnedMesh::of(geometry, Some(materials.swap_remove(0)))
            };
            // `updateMorphTargets()`, which `Mesh`'s constructor runs.
            if let Some((_, attributes)) = skin.mesh.geometry.morph_attributes().next() {
                let n = attributes.len();
                let mut dictionary: Vec<(String, usize)> = Vec::new();
                for (m, attribute) in attributes.iter().enumerate() {
                    let key = if attribute.name.is_empty() {
                        m.to_string()
                    } else {
                        attribute.name.clone()
                    };
                    match dictionary.iter_mut().find(|(k, _)| *k == key) {
                        Some(slot) => slot.1 = m,
                        None => dictionary.push((key, m)),
                    }
                }
                *skin.morph_target_influences.borrow_mut() = vec![0.0; n];
                skin.mesh.morph_target_influences = vec![0.0; n];
                skin.morph_target_dictionary = dictionary;
            }
            skin.normalize_skin_weights();
            let object = Object3D {
                object_type: "SkinnedMesh",
                payload: Payload::SkinnedMesh(Box::new(skin)),
                ..Default::default()
            };
            object.into_node()
        } else if array {
            Mesh::with_materials(geometry, materials)
        } else {
            Mesh::new(geometry, materials.swap_remove(0))
        }
    }

    fn get_transform_data(&mut self, model: &ObjectRef, node: &FbxObject) {
        let mut data = TransformData::default();
        if node.has("InheritType") {
            data.inherit_type = Some(inherit_type(node));
        }
        data.euler_order = Some(if node.has("RotationOrder") {
            get_euler_order(
                node.prop("RotationOrder")
                    .map(FbxValue::to_number)
                    .unwrap_or(f64::NAN),
            )
        } else {
            get_euler_order(0.0)
        });
        data.translation = vec3(node.prop("Lcl_Translation"));
        data.pre_rotation = vec3(node.prop("PreRotation"));
        data.rotation = vec3(node.prop("Lcl_Rotation"));
        data.post_rotation = vec3(node.prop("PostRotation"));
        data.scale = vec3(node.prop("Lcl_Scaling"));
        data.scaling_offset = vec3(node.prop("ScalingOffset"));
        data.scaling_pivot = vec3(node.prop("ScalingPivot"));
        data.rotation_offset = vec3(node.prop("RotationOffset"));
        data.rotation_pivot = vec3(node.prop("RotationPivot"));
        self.transform_data.insert(model.borrow().id, data);
    }

    fn set_look_at_properties(
        &self,
        model: &ObjectRef,
        id: f64,
        model_node: &FbxObject,
        scene_graph: &ObjectRef,
    ) {
        if !model_node.has("LookAtProperty") {
            return;
        }
        for child in self.rel_or_empty(id).children {
            if child.relationship.as_deref() != Some("LookAtProperty") {
                continue;
            }
            let Some(target) = self.node("Model", child.id) else {
                continue;
            };
            let Some(position) = target.prop("Lcl_Translation") else {
                continue;
            };
            let [x, y, z] = position.numbers3();
            let light_target = model
                .borrow()
                .payload
                .light()
                .and_then(|l| l.target.clone());
            match light_target {
                Some(target) => {
                    target.borrow_mut().position = Vector3::new(x, y, z);
                    scene_graph.add(&target);
                }
                None => model.look_at(&Vector3::new(x, y, z)),
            }
        }
    }

    fn bind_skeleton(
        &self,
        skeletons: &[SkeletonDef],
        geometry_map: &[(f64, ParsedGeometry)],
        model_map: &[(f64, ObjectRef)],
    ) {
        for skeleton in skeletons {
            let bone_inverses: Vec<Matrix4> = (0..skeleton.bones.len())
                .map(|i| {
                    let mut inverse = Matrix4::identity();
                    if skeleton.bones[i].is_some() {
                        if let Some(raw) = skeleton.raw_bones.get(i) {
                            inverse.copy(&raw.transform_link);
                            inverse.invert();
                        }
                    }
                    inverse
                })
                .collect();
            let bones: Vec<ObjectRef> = skeleton
                .bones
                .iter()
                .map(|b| b.clone().unwrap_or_else(Bone::new))
                .collect();
            let parents = self.rel_or_empty(js_parse_int(&skeleton.id)).parents;
            for parent in &parents {
                if !geometry_map
                    .iter()
                    .any(|(id, _)| id_key(*id) == id_key(parent.id))
                {
                    continue;
                }
                for geo_parent in self.rel_or_empty(parent.id).parents {
                    let Some((_, model)) = model_map
                        .iter()
                        .find(|(id, _)| id_key(*id) == id_key(geo_parent.id))
                    else {
                        continue;
                    };
                    if model.borrow().payload.skinned_mesh().is_none() {
                        continue;
                    }
                    model.update_matrix_world(true);
                    let matrix_world = model.borrow().matrix_world;
                    let skeleton = Rc::new(RefCell::new(Skeleton::new(
                        bones.clone(),
                        Some(bone_inverses.clone()),
                    )));
                    SkinnedMesh::bind(model, skeleton, Some(matrix_world));
                }
            }
        }
    }

    fn parse_pose_nodes(&self) -> HashMap<String, Matrix4> {
        let mut bind_matrices = HashMap::new();
        for (_, pose) in self.kind("Pose").iter() {
            let Some(pose) = pose.as_object() else {
                continue;
            };
            let count = pose
                .get("NbPoseNodes")
                .map(FbxValue::to_number)
                .unwrap_or(f64::NAN);
            if pose.attr_type() != Some("BindPose") || !(count > 0.0) {
                continue;
            }
            let mut add = |node: &FbxObject| {
                let key = match node.get("Node") {
                    Some(FbxValue::Number(n)) => js_key(*n),
                    Some(FbxValue::String(s)) => s.clone(),
                    _ => "undefined".to_string(),
                };
                bind_matrices.insert(key, matrix_from(node.array("Matrix").unwrap_or(&[])));
            };
            match pose.get("PoseNode") {
                Some(FbxValue::List(list)) => {
                    for node in list.iter().filter_map(FbxValue::as_object) {
                        add(node);
                    }
                }
                Some(FbxValue::Object(node)) => add(node),
                _ => {}
            }
        }
        bind_matrices
    }

    fn add_global_scene_settings(&self, scene_graph: &ObjectRef) -> Option<f64> {
        let settings = self.tree.object("GlobalSettings")?;
        if let Some(ambient) = settings.prop("AmbientColor") {
            let [r, g, b] = ambient.numbers3();
            if r != 0.0 || g != 0.0 || b != 0.0 {
                let mut color = Color::default();
                color.set_rgb(r, g, b, ColorSpace::Srgb);
                scene_graph.add(&AmbientLight::new(color, 1.0));
            }
        }
        settings.prop("UnitScaleFactor").map(FbxValue::to_number)
    }
}

/// `return` out of `parseMorphTargets()`' loop: three returns `undefined`
/// for the whole list when a child is not a `BlendShapeChannel`, and the
/// deformer is kept with no targets.
fn return_early(raw_targets: &mut Vec<RawMorphTarget>) {
    raw_targets.clear();
}

fn inherit_type(node: &FbxObject) -> f64 {
    match node.prop("InheritType") {
        Some(FbxValue::Number(n)) => js_parse_int(&js_key(*n)),
        Some(FbxValue::String(s)) => js_parse_int(s),
        _ => f64::NAN,
    }
}

fn placeholder_texture() -> Texture {
    Texture::new(1, 1, Some(vec![255, 255, 255, 255]))
}

fn f32s(values: &[f64]) -> Vec<f32> {
    values.iter().map(|&v| v as f32).collect()
}

/// `ToInt32( v )`.
fn js_to_int32(v: f64) -> i32 {
    if !v.is_finite() {
        return 0;
    }
    (v.trunc().rem_euclid(4294967296.0) as u64 as u32) as i32
}

/// `ToUint16( v )`, a `Uint16Array` store.
fn js_to_uint16(v: f64) -> u16 {
    if !v.is_finite() {
        return 0;
    }
    v.trunc().rem_euclid(65536.0) as u16
}

fn decode_base64(input: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut buffer = 0u32;
    let mut bits = 0;
    for c in input.bytes() {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        buffer = (buffer << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// GeometryParser helpers

/// A layer element's data: `{ dataSize, buffer, indices, mappingType,
/// referenceType }`.
#[derive(Clone, Debug)]
struct LayerInfo {
    data_size: usize,
    buffer: Vec<f64>,
    indices: Vec<f64>,
    mapping_type: String,
    reference_type: String,
}

struct GeoInfo {
    vertex_positions: Vec<f64>,
    vertex_indices: Vec<f64>,
    base_vertex_positions: Option<Vec<f64>>,
    color: Option<LayerInfo>,
    material: Option<LayerInfo>,
    normal: Option<LayerInfo>,
    uv: Option<Vec<LayerInfo>>,
    /// `weightTable[ vertexIndex ]`: `( bone index, weight )` pairs.
    weight_table: HashMap<u64, Vec<(f64, f64)>>,
    skeleton: bool,
}

#[derive(Default)]
struct Buffers {
    vertex: Vec<f64>,
    normal: Vec<f64>,
    colors: Vec<f64>,
    uvs: Vec<Vec<f64>>,
    material_index: Vec<f64>,
    vertex_weights: Vec<f64>,
    weights_indices: Vec<f64>,
}

#[derive(Default)]
struct Face {
    position_indexes: Vec<f64>,
    normals: Vec<f64>,
    colors: Vec<f64>,
    uvs: Vec<Vec<f64>>,
    weights: Vec<f64>,
    weight_indices: Vec<f64>,
    material_index: f64,
}

fn text_of(node: &FbxObject, key: &str) -> String {
    node.get(key)
        .and_then(FbxValue::as_str)
        .unwrap_or("")
        .to_string()
}

fn layer_info(
    node: &FbxObject,
    data_size: usize,
    buffer_key: &str,
    index_keys: &[&str],
) -> LayerInfo {
    let reference_type = text_of(node, "ReferenceInformationType");
    let mut indices = Vec::new();
    if reference_type == "IndexToDirect" {
        for key in index_keys {
            if node.has(key) {
                indices = node.array(key).unwrap_or(&[]).to_vec();
                break;
            }
        }
    }
    LayerInfo {
        data_size,
        buffer: node.array(buffer_key).unwrap_or(&[]).to_vec(),
        indices,
        mapping_type: text_of(node, "MappingInformationType"),
        reference_type,
    }
}

fn parse_normals(node: &FbxObject) -> LayerInfo {
    layer_info(node, 3, "Normals", &["NormalIndex", "NormalsIndex"])
}

fn parse_uvs(node: &FbxObject) -> LayerInfo {
    layer_info(node, 2, "UV", &["UVIndex"])
}

fn parse_vertex_colors(node: &FbxObject) -> LayerInfo {
    let mut info = layer_info(node, 4, "Colors", &["ColorIndex"]);
    let buffer = &mut info.buffer;
    let mut i = 0;
    while i < buffer.len() {
        let get = |b: &Vec<f64>, k: usize| b.get(k).copied().unwrap_or(f64::NAN);
        let mut c = Color::default();
        c.set_rgb(
            get(buffer, i),
            get(buffer, i + 1),
            get(buffer, i + 2),
            ColorSpace::Srgb,
        );
        for (k, v) in [c.r, c.g, c.b].into_iter().enumerate() {
            if i + k < buffer.len() {
                buffer[i + k] = v;
            } else {
                buffer.push(v);
            }
        }
        i += 4;
    }
    info
}

fn parse_material_indices(node: &FbxObject) -> LayerInfo {
    let mapping_type = text_of(node, "MappingInformationType");
    let reference_type = text_of(node, "ReferenceInformationType");
    if mapping_type == "NoMappingInformation" {
        return LayerInfo {
            data_size: 1,
            buffer: vec![0.0],
            indices: vec![0.0],
            mapping_type: "AllSame".to_string(),
            reference_type,
        };
    }
    let buffer = node.array("Materials").unwrap_or(&[]).to_vec();
    let indices = (0..buffer.len()).map(|i| i as f64).collect();
    LayerInfo {
        data_size: 1,
        buffer,
        indices,
        mapping_type,
        reference_type,
    }
}

/// `getData( polygonVertexIndex, polygonIndex, vertexIndex, infoObject )`.
fn get_data(
    polygon_vertex_index: usize,
    polygon_index: usize,
    vertex_index: f64,
    info: &LayerInfo,
) -> [f64; 4] {
    let mut index = match info.mapping_type.as_str() {
        "ByPolygonVertex" => polygon_vertex_index as f64,
        "ByPolygon" => polygon_index as f64,
        "ByVertice" => vertex_index,
        "AllSame" => info.indices.first().copied().unwrap_or(f64::NAN),
        _ => f64::NAN,
    };
    if info.reference_type == "IndexToDirect" {
        index = at(&info.indices, index);
    }
    let from = index * info.data_size as f64;
    let mut out = [f64::NAN; 4];
    for (j, slot) in out.iter_mut().enumerate().take(info.data_size) {
        *slot = at(&info.buffer, from + j as f64);
    }
    out
}

/// `array[ index ]` for a JS index that may be fractional, negative or NaN.
fn at(array: &[f64], index: f64) -> f64 {
    if index >= 0.0 && index == index.trunc() {
        array.get(index as usize).copied().unwrap_or(f64::NAN)
    } else {
        f64::NAN
    }
}

/// `genFace(...)`: the face's triangles (an n-gon through
/// `ShapeUtils.triangulateShape` in the plane of its Newell normal).
fn gen_face(buffers: &mut Buffers, info: &GeoInfo, face: &Face, face_length: usize) {
    let triangles: Vec<[usize; 3]> = if face_length > 3 {
        let positions = info
            .base_vertex_positions
            .as_ref()
            .unwrap_or(&info.vertex_positions);
        let vertices: Vec<Vector3> = face
            .position_indexes
            .chunks(3)
            .map(|c| {
                Vector3::new(
                    at(positions, c[0]),
                    at(positions, c[1]),
                    at(positions, c[2]),
                )
            })
            .collect();
        let (tangent, bitangent) = normal_tangent_and_bitangent(&vertices);
        let mut input: Vec<Vector2> = vertices
            .iter()
            .map(|v| Vector2::new(v.dot(&tangent), v.dot(&bitangent)))
            .collect();
        triangulate_shape(&mut input, &mut [])
    } else {
        vec![[0, 1, 2]]
    };

    let get = |a: &[f64], i: usize| a.get(i).copied().unwrap_or(f64::NAN);
    for [i0, i1, i2] in triangles {
        for i in [i0, i1, i2] {
            for k in 0..3 {
                buffers.vertex.push(at(
                    &info.vertex_positions,
                    get(&face.position_indexes, i * 3 + k),
                ));
            }
        }
        if info.skeleton {
            for i in [i0, i1, i2] {
                for k in 0..4 {
                    buffers.vertex_weights.push(get(&face.weights, i * 4 + k));
                }
            }
            for i in [i0, i1, i2] {
                for k in 0..4 {
                    buffers
                        .weights_indices
                        .push(get(&face.weight_indices, i * 4 + k));
                }
            }
        }
        if info.color.is_some() {
            for i in [i0, i1, i2] {
                for k in 0..3 {
                    buffers.colors.push(get(&face.colors, i * 3 + k));
                }
            }
        }
        if info
            .material
            .as_ref()
            .is_some_and(|m| m.mapping_type != "AllSame")
        {
            for _ in 0..3 {
                buffers.material_index.push(face.material_index);
            }
        }
        if info.normal.is_some() {
            for i in [i0, i1, i2] {
                for k in 0..3 {
                    buffers.normal.push(get(&face.normals, i * 3 + k));
                }
            }
        }
        if let Some(uvs) = &info.uv {
            for j in 0..uvs.len() {
                if buffers.uvs.len() <= j {
                    buffers.uvs.resize(j + 1, Vec::new());
                }
                let face_uv = face.uvs.get(j).map(Vec::as_slice).unwrap_or(&[]);
                for i in [i0, i1, i2] {
                    buffers.uvs[j].push(get(face_uv, i * 2));
                    buffers.uvs[j].push(get(face_uv, i * 2 + 1));
                }
            }
        }
    }
}

/// `getNormalTangentAndBitangent( vertices )`: the Newell normal and a basis
/// of the face's plane.
fn normal_tangent_and_bitangent(vertices: &[Vector3]) -> (Vector3, Vector3) {
    let mut normal = Vector3::ZERO;
    for i in 0..vertices.len() {
        let current = vertices[i];
        let next = vertices[(i + 1) % vertices.len()];
        normal.x += (current.y - next.y) * (current.z + next.z);
        normal.y += (current.z - next.z) * (current.x + next.x);
        normal.z += (current.x - next.x) * (current.y + next.y);
    }
    normal.normalize();
    let mut up = if normal.z.abs() > 0.5 {
        Vector3::new(0.0, 1.0, 0.0)
    } else {
        Vector3::new(0.0, 0.0, 1.0)
    };
    up.cross(&normal);
    up.normalize();
    let tangent = up;
    let mut bitangent = normal;
    bitangent.cross(&tangent);
    bitangent.normalize();
    (tangent, bitangent)
}

// ---------------------------------------------------------------------------
// AnimationParser

/// One animated model in a layer: `layerCurveNodes[ i ]`.
#[derive(Clone, Debug, Default)]
struct LayerNode {
    model_name: String,
    transform: Option<Matrix4>,
    euler_order: Option<Option<EulerOrder>>,
    initial_rotation: Option<[f64; 3]>,
    pre_rotation: Option<[f64; 3]>,
    post_rotation: Option<[f64; 3]>,
    morph_name: Option<String>,
    t: Option<CurveNode>,
    r: Option<CurveNode>,
    s: Option<CurveNode>,
    deform_percent: Option<CurveNode>,
}

impl LayerNode {
    fn put(&mut self, node: &CurveNode) {
        match node.attr.as_str() {
            "T" => self.t = Some(node.clone()),
            "R" => self.r = Some(node.clone()),
            "S" => self.s = Some(node.clone()),
            "DeformPercent" => self.deform_percent = Some(node.clone()),
            _ => {}
        }
    }
}

struct RawClip {
    name: String,
    layer: Option<Vec<Option<LayerNode>>>,
    local_start: f64,
    local_stop: f64,
}

struct AnimationParser<'p, 'a> {
    tree: &'p TreeParser<'a>,
    trim: bool,
}

/// `attrName.match( /S|R|T|DeformPercent/ )`.
fn is_animated_attr(name: &str) -> bool {
    name.contains('S') || name.contains('R') || name.contains('T') || name.contains("DeformPercent")
}

impl AnimationParser<'_, '_> {
    fn parse(&self, scene_graph: &ObjectRef) -> Result<Vec<AnimationClip>, Error> {
        let mut clips = Vec::new();
        if !self.tree.objects.has("AnimationCurve") {
            return Ok(clips);
        }
        let mut curve_nodes = self.parse_animation_curve_nodes();
        self.parse_animation_curves(&mut curve_nodes);
        let layers = self.parse_animation_layers(&curve_nodes, scene_graph);
        for raw_clip in self.parse_anim_stacks(&layers) {
            clips.push(self.add_clip(raw_clip, scene_graph)?);
        }
        Ok(clips)
    }

    fn parse_animation_curve_nodes(&self) -> Vec<(f64, CurveNode)> {
        let mut map: Vec<(f64, CurveNode)> = Vec::new();
        for (_, raw) in self.tree.kind("AnimationCurveNode").iter() {
            let Some(raw) = raw.as_object() else {
                continue;
            };
            let attr = raw.attr_name().unwrap_or("");
            if !is_animated_attr(attr) {
                continue;
            }
            let id = raw.id().unwrap_or(f64::NAN);
            let node = CurveNode {
                attr: attr.to_string(),
                curves: Curves::default(),
            };
            match map.iter_mut().find(|(k, _)| id_key(*k) == id_key(id)) {
                Some(slot) => slot.1 = node,
                None => map.push((id, node)),
            }
        }
        map
    }

    fn parse_animation_curves(&self, curve_nodes: &mut [(f64, CurveNode)]) {
        for (_, raw) in self.tree.kind("AnimationCurve").iter() {
            let Some(raw) = raw.as_object() else {
                continue;
            };
            let id = raw.id().unwrap_or(f64::NAN);
            let curve = Curve {
                times: raw
                    .array("KeyTime")
                    .unwrap_or(&[])
                    .iter()
                    .map(|&t| fbx_time_to_seconds(t))
                    .collect(),
                values: raw.array("KeyValueFloat").unwrap_or(&[]).to_vec(),
            };
            let Some(relationships) = self.tree.rel(id) else {
                continue;
            };
            let Some(first) = relationships.parents.first() else {
                continue;
            };
            let relationship = first.relationship.as_deref().unwrap_or("");
            let Some((_, node)) = curve_nodes
                .iter_mut()
                .find(|(k, _)| id_key(*k) == id_key(first.id))
            else {
                continue;
            };
            if relationship.contains('X') {
                node.curves.x = Some(curve);
            } else if relationship.contains('Y') {
                node.curves.y = Some(curve);
            } else if relationship.contains('Z') {
                node.curves.z = Some(curve);
            } else if relationship.contains("DeformPercent") {
                node.curves.morph = Some(curve);
            }
        }
    }

    fn parse_animation_layers(
        &self,
        curve_nodes: &[(f64, CurveNode)],
        scene_graph: &ObjectRef,
    ) -> Vec<(f64, Vec<Option<LayerNode>>)> {
        let tree = self.tree;
        let mut layers = Vec::new();
        for (node_id, _) in tree.kind("AnimationLayer").iter() {
            let layer_id = js_parse_int(node_id);
            let Some(connection) = tree.rel(layer_id) else {
                continue;
            };
            let mut layer: Vec<Option<LayerNode>> = Vec::new();
            for (i, child) in connection.children.iter().enumerate() {
                let Some((_, curve_node)) = curve_nodes
                    .iter()
                    .find(|(k, _)| id_key(*k) == id_key(child.id))
                else {
                    continue;
                };
                if layer.len() <= i {
                    layer.resize(i + 1, None);
                }
                let curves = &curve_node.curves;
                if curves.x.is_some() || curves.y.is_some() || curves.z.is_some() {
                    if layer[i].is_none() {
                        let filtered: Vec<Connection> = tree
                            .rel_or_empty(child.id)
                            .parents
                            .into_iter()
                            .filter(|p| p.relationship.is_some())
                            .collect();
                        let Some(first) = filtered.first() else {
                            continue;
                        };
                        let model_id = first.id;
                        let Some(raw_model) = tree.node("Model", model_id) else {
                            // `console.warn( 'THREE.FBXLoader: Encountered a unused curve.' )`
                            continue;
                        };
                        let raw_id = raw_model.id().unwrap_or(f64::NAN);
                        let mut node = LayerNode {
                            model_name: match raw_model.attr_name() {
                                Some(n) if !n.is_empty() => sanitize_node_name(n),
                                _ => String::new(),
                            },
                            ..Default::default()
                        };
                        scene_graph.traverse(&mut |child| {
                            let object_id = child.borrow().id;
                            if tree.model_ids.get(&object_id).map(|v| id_key(*v))
                                == Some(id_key(raw_id))
                            {
                                node.transform = Some(child.borrow().matrix);
                                if let Some(data) = tree.transform_data.get(&object_id) {
                                    node.euler_order = data.euler_order;
                                    if let Some(r) = data.rotation {
                                        node.initial_rotation = Some(r);
                                    }
                                }
                            }
                        });
                        if node.transform.is_none() {
                            node.transform = Some(Matrix4::identity());
                        }
                        node.pre_rotation = vec3(raw_model.prop("PreRotation"));
                        node.post_rotation = vec3(raw_model.prop("PostRotation"));
                        layer[i] = Some(node);
                    }
                    if let Some(node) = layer[i].as_mut() {
                        node.put(curve_node);
                    }
                } else if curves.morph.is_some() {
                    if layer[i].is_none() {
                        let filtered: Vec<Connection> = tree
                            .rel_or_empty(child.id)
                            .parents
                            .into_iter()
                            .filter(|p| p.relationship.is_some())
                            .collect();
                        let Some(first) = filtered.first() else {
                            continue;
                        };
                        let deformer_id = first.id;
                        let morpher_id =
                            tree.rel_or_empty(deformer_id).parents.first().map(|p| p.id);
                        let geo_id = morpher_id
                            .and_then(|m| tree.rel_or_empty(m).parents.first().map(|p| p.id));
                        let model_id =
                            geo_id.and_then(|g| tree.rel_or_empty(g).parents.first().map(|p| p.id));
                        let raw_model = model_id
                            .and_then(|m| tree.node("Model", m))
                            .unwrap_or(empty_object());
                        layer[i] = Some(LayerNode {
                            model_name: match raw_model.attr_name() {
                                Some(n) if !n.is_empty() => sanitize_node_name(n),
                                _ => String::new(),
                            },
                            morph_name: tree
                                .node("Deformer", deformer_id)
                                .and_then(|d| d.attr_name())
                                .map(str::to_string),
                            ..Default::default()
                        });
                    }
                    if let Some(node) = layer[i].as_mut() {
                        node.put(curve_node);
                    }
                }
            }
            layers.push((layer_id, layer));
        }
        layers
    }

    fn parse_anim_stacks(&self, layers: &[(f64, Vec<Option<LayerNode>>)]) -> Vec<RawClip> {
        let tree = self.tree;
        let mut clips = Vec::new();
        for (node_id, raw_stack) in tree.kind("AnimationStack").iter() {
            let Some(raw_stack) = raw_stack.as_object() else {
                continue;
            };
            let children = tree.rel_or_empty(js_parse_int(node_id)).children;
            // `console.warn( '... multiple layers ...' )` past the first.
            let layer = children.first().and_then(|first| {
                layers
                    .iter()
                    .find(|(id, _)| id_key(*id) == id_key(first.id))
                    .map(|(_, l)| l.clone())
            });
            let time = |key: &str| {
                raw_stack
                    .prop(key)
                    .map(|v| fbx_time_to_seconds(v.to_number()))
                    .unwrap_or(0.0)
            };
            clips.push(RawClip {
                name: raw_stack.attr_name().unwrap_or("").to_string(),
                layer,
                local_start: time("LocalStart"),
                local_stop: time("LocalStop"),
            });
        }
        clips
    }

    fn add_clip(&self, raw_clip: RawClip, scene_graph: &ObjectRef) -> Result<AnimationClip, Error> {
        let mut tracks = Vec::new();
        for raw_tracks in raw_clip.layer.iter().flatten().flatten() {
            tracks.extend(self.generate_tracks(raw_tracks, scene_graph)?);
        }
        if self.trim && raw_clip.local_stop > raw_clip.local_start {
            tracks = trim_tracks(tracks, raw_clip.local_start, raw_clip.local_stop);
        }
        Ok(AnimationClip::from_tracks(&raw_clip.name, tracks))
    }

    fn generate_tracks(
        &self,
        raw: &LayerNode,
        scene_graph: &ObjectRef,
    ) -> Result<Vec<KeyframeTrack>, Error> {
        let mut tracks = Vec::new();
        let mut initial_position = Vector3::ZERO;
        let mut initial_scale = Vector3::ZERO;
        if let Some(transform) = &raw.transform {
            let mut q = Quaternion::default();
            transform.decompose(&mut initial_position, &mut q, &mut initial_scale);
        }
        if let Some(t) = raw.t.as_ref().filter(|t| t.curves.any()) {
            let initial = [initial_position.x, initial_position.y, initial_position.z];
            tracks.push(generate_vector_track(
                &raw.model_name,
                &t.curves,
                initial,
                "position",
            )?);
        }
        if let Some(r) = raw.r.as_ref().filter(|r| r.curves.any()) {
            if let Some(track) = generate_rotation_track(raw, &r.curves)? {
                tracks.push(track);
            }
        }
        if let Some(s) = raw.s.as_ref().filter(|s| s.curves.any()) {
            let initial = [initial_scale.x, initial_scale.y, initial_scale.z];
            tracks.push(generate_vector_track(
                &raw.model_name,
                &s.curves,
                initial,
                "scale",
            )?);
        }
        if raw.deform_percent.is_some() {
            if let Some(track) = generate_morph_track(raw, scene_graph)? {
                tracks.push(track);
            }
        }
        Ok(tracks)
    }
}

fn f32_round(values: Vec<f64>) -> Vec<f64> {
    values.into_iter().map(|v| f64::from(v as f32)).collect()
}

/// `getTimesForAllAxes( curves )`: the union of the axes' key times, sorted,
/// duplicates dropped.
fn times_for_all_axes(curves: &Curves) -> Vec<f64> {
    let mut times = Vec::new();
    for curve in [&curves.x, &curves.y, &curves.z].into_iter().flatten() {
        times.extend_from_slice(&curve.times);
    }
    // `times.sort( ( a, b ) => a - b )` (stable; NaN compares as equal)
    times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    if times.len() > 1 {
        let mut target = 1;
        let mut last = times[0];
        for i in 1..times.len() {
            let current = times[i];
            if current != last {
                times[target] = current;
                last = current;
                target += 1;
            }
        }
        times.truncate(target);
    }
    times
}

fn generate_vector_track(
    model_name: &str,
    curves: &Curves,
    initial: [f64; 3],
    kind: &str,
) -> Result<KeyframeTrack, Error> {
    let times = times_for_all_axes(curves);
    let mut previous = initial;
    let mut values = Vec::with_capacity(times.len() * 3);
    let (mut xi, mut yi, mut zi) = (None, None, None);
    let index_of = |curve: &Option<Curve>, time: f64| {
        curve
            .as_ref()
            .and_then(|c| c.times.iter().position(|&t| t == time))
    };
    for &time in &times {
        if curves.x.is_some() {
            xi = index_of(&curves.x, time);
        }
        if curves.y.is_some() {
            yi = index_of(&curves.y, time);
        }
        if curves.z.is_some() {
            zi = index_of(&curves.z, time);
        }
        for (axis, (index, curve)) in [(xi, &curves.x), (yi, &curves.y), (zi, &curves.z)]
            .into_iter()
            .enumerate()
        {
            match index {
                Some(i) => {
                    let v = curve
                        .as_ref()
                        .unwrap()
                        .values
                        .get(i)
                        .copied()
                        .unwrap_or(f64::NAN);
                    values.push(v);
                    previous[axis] = v;
                }
                None => values.push(previous[axis]),
            }
        }
    }
    KeyframeTrack::vector(
        &format!("{model_name}.{kind}"),
        f32_round(times),
        f32_round(values),
        None,
    )
}

/// `synchronizeCurve( curve, targetTimes, initialValue )`.
fn synchronize_curve(curve: &Option<Curve>, target_times: &[f64], initial: f64) -> Curve {
    let Some(curve) = curve else {
        return Curve {
            times: target_times.to_vec(),
            values: vec![initial; target_times.len()],
        };
    };
    if curve.times.len() == target_times.len() {
        return curve.clone();
    }
    let values = target_times
        .iter()
        .map(|&t| sample_curve_value(curve, t, initial))
        .collect();
    Curve {
        times: target_times.to_vec(),
        values,
    }
}

/// `sampleCurveValue( curve, time, initialValue )`.
fn sample_curve_value(curve: &Curve, time: f64, initial: f64) -> f64 {
    let times = &curve.times;
    let values = &curve.values;
    let value = |i: usize| values.get(i).copied().unwrap_or(f64::NAN);
    if times.is_empty() {
        // `time <= undefined` and `>= undefined` are false; the loop does not run.
        return initial;
    }
    if time <= times[0] {
        return value(0);
    }
    if time >= times[times.len() - 1] {
        return if values.is_empty() {
            f64::NAN
        } else {
            value(values.len() - 1)
        };
    }
    for i in 0..times.len() - 1 {
        if time >= times[i] && time <= times[i + 1] {
            if times[i] == time {
                return value(i);
            }
            let alpha = (time - times[i]) / (times[i + 1] - times[i]);
            return value(i) * (1.0 - alpha) + value(i + 1) * alpha;
        }
    }
    initial
}

/// `interpolateRotations( curvex, curvey, curvez, eulerOrder )`.
fn interpolate_rotations(
    cx: &Curve,
    cy: &Curve,
    cz: &Curve,
    order: Option<EulerOrder>,
) -> (Vec<f64>, Vec<f64>) {
    let order = order.unwrap_or(EulerOrder::XYZ);
    let v = |c: &Curve, i: usize| c.values.get(i).copied().unwrap_or(f64::NAN);
    let t = |c: &Curve, i: usize| c.times.get(i).copied().unwrap_or(f64::NAN);
    let mut times = vec![t(cx, 0)];
    let mut values = vec![
        deg_to_rad(v(cx, 0)),
        deg_to_rad(v(cy, 0)),
        deg_to_rad(v(cz, 0)),
    ];

    for i in 1..cx.values.len() {
        let initial = [v(cx, i - 1), v(cy, i - 1), v(cz, i - 1)];
        if initial.iter().any(|x| x.is_nan()) {
            continue;
        }
        let initial_rad = initial.map(deg_to_rad);
        let current = [v(cx, i), v(cy, i), v(cz, i)];
        if current.iter().any(|x| x.is_nan()) {
            continue;
        }
        let current_rad = current.map(deg_to_rad);
        let span = [
            current[0] - initial[0],
            current[1] - initial[1],
            current[2] - initial[2],
        ];
        let absolute = span.map(f64::abs);
        if absolute[0] >= 180.0 || absolute[1] >= 180.0 || absolute[2] >= 180.0 {
            let max_abs = absolute[0].max(absolute[1]).max(absolute[2]);
            let sub_intervals = max_abs / 180.0;
            let mut q1 = Quaternion::default();
            q1.set_from_euler(&Euler::new_with_order(
                initial_rad[0],
                initial_rad[1],
                initial_rad[2],
                order,
            ));
            let mut q2 = Quaternion::default();
            q2.set_from_euler(&Euler::new_with_order(
                current_rad[0],
                current_rad[1],
                current_rad[2],
                order,
            ));
            if q1.dot(&q2) < 0.0 {
                q2.set(-q2.x, -q2.y, -q2.z, -q2.w);
            }
            let initial_time = t(cx, i - 1);
            let time_span = t(cx, i) - initial_time;
            let mut e = Euler::default();
            let mut step = 0.0;
            while step < 1.0 {
                let mut q = q1;
                q.slerp(&q2, step);
                times.push(initial_time + step * time_span);
                e.set_from_quaternion(&q, order);
                values.push(e.x);
                values.push(e.y);
                values.push(e.z);
                step += 1.0 / sub_intervals;
            }
        } else {
            times.push(t(cx, i));
            values.push(deg_to_rad(v(cx, i)));
            values.push(deg_to_rad(v(cy, i)));
            values.push(deg_to_rad(v(cz, i)));
        }
    }
    (times, values)
}

/// `generateRotationTrack(...)`.
fn generate_rotation_track(
    raw: &LayerNode,
    curves: &Curves,
) -> Result<Option<KeyframeTrack>, Error> {
    let order = raw.euler_order.flatten();
    let mut times = None;
    let mut values = None;
    if curves.x.is_some() || curves.y.is_some() || curves.z.is_some() {
        let merged = times_for_all_axes(curves);
        if !merged.is_empty() {
            let initial = raw.initial_rotation.unwrap_or([0.0, 0.0, 0.0]);
            let sx = synchronize_curve(&curves.x, &merged, initial[0]);
            let sy = synchronize_curve(&curves.y, &merged, initial[1]);
            let sz = synchronize_curve(&curves.z, &merged, initial[2]);
            let (t, v) = interpolate_rotations(&sx, &sy, &sz, order);
            times = Some(t);
            values = Some(v);
        }
    }

    let default_order = EulerOrder::ZYX;
    let pre_rotation = raw.pre_rotation.map(|r| {
        let mut q = Quaternion::default();
        q.set_from_euler(&Euler::new_with_order(
            deg_to_rad(r[0]),
            deg_to_rad(r[1]),
            deg_to_rad(r[2]),
            default_order,
        ));
        q
    });
    let post_rotation = raw.post_rotation.map(|r| {
        let mut q = Quaternion::default();
        q.set_from_euler(&Euler::new_with_order(
            deg_to_rad(r[0]),
            deg_to_rad(r[1]),
            deg_to_rad(r[2]),
            default_order,
        ));
        q.invert();
        q
    });

    let (Some(times), Some(values)) = (times, values) else {
        return Ok(None);
    };
    let track_order = order.unwrap_or(EulerOrder::XYZ);
    let mut quaternion_values: Vec<f64> = Vec::with_capacity(values.len() / 3 * 4);
    let mut i = 0;
    while i + 2 < values.len() || (i < values.len()) {
        let get = |k: usize| values.get(k).copied().unwrap_or(f64::NAN);
        let euler = Euler::new_with_order(get(i), get(i + 1), get(i + 2), track_order);
        let mut q = Quaternion::default();
        q.set_from_euler(&euler);
        if let Some(pre) = &pre_rotation {
            q.premultiply(pre);
        }
        if let Some(post) = &post_rotation {
            q.multiply(post);
        }
        if i > 2 {
            let mut previous = Quaternion::default();
            previous.from_array(&quaternion_values, (i - 3) / 3 * 4);
            if previous.dot(&q) < 0.0 {
                q.set(-q.x, -q.y, -q.z, -q.w);
            }
        }
        quaternion_values.extend([q.x, q.y, q.z, q.w]);
        i += 3;
    }

    Ok(Some(KeyframeTrack::quaternion(
        &format!("{}.quaternion", raw.model_name),
        f32_round(times),
        f32_round(quaternion_values),
        None,
    )?))
}

/// `generateMorphTrack( rawTracks )`.
fn generate_morph_track(
    raw: &LayerNode,
    scene_graph: &ObjectRef,
) -> Result<Option<KeyframeTrack>, Error> {
    let Some(curve) = raw
        .deform_percent
        .as_ref()
        .and_then(|d| d.curves.morph.clone())
    else {
        return Ok(None);
    };
    let values: Vec<f64> = curve.values.iter().map(|v| v / 100.0).collect();
    let morph_index = scene_graph
        .get_object_by_name(&raw.model_name)
        .and_then(|node| {
            let n = node.borrow();
            let geometry = match &n.payload {
                Payload::Mesh(mesh) => Some(mesh.geometry.clone()),
                Payload::SkinnedMesh(skin) => Some(skin.mesh.geometry.clone()),
                _ => None,
            }?;
            let (_, attributes) = geometry.morph_attributes().next()?;
            let name = raw.morph_name.as_deref().unwrap_or("undefined");
            // `updateMorphTargets()`: `morphTargetDictionary[ name || String( m ) ] = m`,
            // a later duplicate name overwriting an earlier one.
            let mut found = None;
            for (m, attribute) in attributes.iter().enumerate() {
                let key = if attribute.name.is_empty() {
                    m.to_string()
                } else {
                    attribute.name.clone()
                };
                if key == name {
                    found = Some(m);
                }
            }
            found
        });
    let index = morph_index
        .map(|m| m.to_string())
        .unwrap_or_else(|| "undefined".to_string());
    Ok(Some(KeyframeTrack::number(
        &format!("{}.morphTargetInfluences[{index}]", raw.model_name),
        f32_round(curve.times.clone()),
        f32_round(values),
        None,
    )?))
}

/// `trimTracks( tracks, startTime, endTime )`.
fn trim_tracks(tracks: Vec<KeyframeTrack>, start_time: f64, end_time: f64) -> Vec<KeyframeTrack> {
    let start = f64::from(start_time as f32);
    let end = f64::from(end_time as f32);
    let mut trimmed = Vec::new();
    for mut track in tracks {
        let stride = track.get_value_size();
        let mut times = Vec::new();
        let mut values = Vec::new();
        for (j, &time) in track.times.iter().enumerate() {
            if time < start || time > end {
                continue;
            }
            times.push(time - start);
            for k in 0..stride {
                values.push(
                    track
                        .values
                        .get(j * stride + k)
                        .copied()
                        .unwrap_or(f64::NAN),
                );
            }
        }
        if times.is_empty() {
            continue;
        }
        track.times = f32_round(times);
        track.values = f32_round(values);
        trimmed.push(track);
    }
    trimmed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn js_number_parsers_match_javascript() {
        assert_eq!(js_parse_float(" 1.5e3,"), 1500.0);
        assert_eq!(js_parse_float("-.5"), -0.5);
        assert!(js_parse_float("").is_nan());
        assert!(js_parse_float(",").is_nan());
        assert_eq!(js_parse_float("7."), 7.0);
        assert_eq!(js_parse_float("1e"), 1.0);
        assert_eq!(js_parse_int("2035615390, \"x\""), 2035615390.0);
        assert!(js_parse_int("*8721").is_nan());
        assert_eq!(js_number(" 12 "), 12.0);
        assert!(js_number("1,").is_nan());
        assert_eq!(js_number(""), 0.0);
    }

    #[test]
    fn keys_iterate_in_javascript_order() {
        let mut o = FbxObject::default();
        o.set("b", FbxValue::Undefined);
        o.set("4294967296", FbxValue::Undefined);
        o.set("10", FbxValue::Undefined);
        o.set("2", FbxValue::Undefined);
        o.set("a", FbxValue::Undefined);
        assert_eq!(o.keys(), vec!["2", "10", "b", "4294967296", "a"]);
    }

    #[test]
    fn the_ascii_sniff_samples_characters_as_three_does() {
        assert!(is_fbx_format_ascii("; FBX 7.5.0 project file\n"));
        assert!(!is_fbx_format_ascii("Kaydara\\FBX\\Binary\\\\"));
    }

    #[test]
    fn a_small_ascii_file_parses_into_three_s_tree() {
        let text = "; FBX 7.3.0 project file\nFBXHeaderExtension:  {\n\tFBXVersion: 7300\n}\nObjects:  {\n\tModel: 100, \"Model::Box One\", \"Mesh\" {\n\t\tVersion: 232\n\t\tProperties70:  {\n\t\t\tP: \"Lcl Translation\", \"Lcl Translation\", \"\", \"A\",1,2,3\n\t\t\tP: \"RotationOrder\", \"enum\", \"\", \"\",4\n\t\t}\n\t}\n\tGeometry: 200, \"Geometry::\", \"Mesh\" {\n\t\tVertices: *3 {\n\t\t\ta: 0,1,2\n\t\t}\n\t\tLayerElementUV: 0 {\n\t\t\tMappingInformationType: \"ByPolygonVertex\"\n\t\t}\n\t}\n}\nConnections:  {\n\tC: \"OO\",200,100\n\tC: \"OP\",300,100, \"DiffuseColor\"\n}\n";
        let tree = parse_fbx_tree(text.as_bytes()).unwrap();
        let model = tree
            .object("Objects")
            .unwrap()
            .object("Model")
            .unwrap()
            .object("100")
            .unwrap();
        assert_eq!(model.attr_name(), Some("Box One"));
        assert_eq!(model.attr_type(), Some("Mesh"));
        assert_eq!(
            model.prop("Lcl_Translation"),
            Some(&FbxValue::Numbers(vec![1.0, 2.0, 3.0]))
        );
        assert_eq!(model.prop("RotationOrder"), Some(&FbxValue::Number(4.0)));
        assert_eq!(
            model.get("Version"),
            Some(&FbxValue::String("232".to_string()))
        );
        let geometry = tree
            .object("Objects")
            .unwrap()
            .object("Geometry")
            .unwrap()
            .object("200")
            .unwrap();
        assert_eq!(geometry.array("Vertices"), Some(&[0.0, 1.0, 2.0][..]));
        assert!(geometry
            .object("LayerElementUV")
            .unwrap()
            .object("0")
            .is_some());
        let connections = tree
            .object("Connections")
            .unwrap()
            .get("connections")
            .unwrap();
        assert_eq!(
            connections,
            &FbxValue::List(vec![
                FbxValue::List(vec![FbxValue::Number(200.0), FbxValue::Number(100.0)]),
                FbxValue::List(vec![
                    FbxValue::Number(300.0),
                    FbxValue::Number(100.0),
                    FbxValue::String("DiffuseColor".to_string())
                ]),
            ])
        );
    }

    #[test]
    fn the_transform_stack_composes_rotation_and_translation() {
        let data = TransformData {
            translation: Some([1.0, 2.0, 3.0]),
            rotation: Some([0.0, 90.0, 0.0]),
            euler_order: Some(Some(EulerOrder::ZYX)),
            ..Default::default()
        };
        let m = generate_transform(&data);
        let e = m.elements;
        assert!(
            (e[12] - 1.0).abs() < 1e-12
                && (e[13] - 2.0).abs() < 1e-12
                && (e[14] - 3.0).abs() < 1e-12
        );
        // a quarter turn about y takes x to -z
        assert!(e[0].abs() < 1e-12 && (e[2] + 1.0).abs() < 1e-12);
    }
}
