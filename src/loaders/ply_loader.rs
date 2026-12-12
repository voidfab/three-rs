//! Port of `three.js/examples/jsm/loaders/PLYLoader.js` (r187, 5f610f5).
//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! The Polygon File Format (Stanford Triangle Format): an ASCII header naming
//! elements and their properties, then the elements as ASCII tokens or as
//! little- or big-endian binary. `vertex` elements give `position`, `normal`,
//! `uv` and `color` (and any custom attribute the caller maps); `face`
//! elements give the index (triangles, and quads split `0 1 2` / `0 2 3`),
//! and per-face texture coordinates or colours, which make the geometry
//! non-indexed, as in three.
//!
//! Each attribute keeps the array type its property declares (`uchar` colours
//! are a normalized `Uint8Array`, `float` positions a `Float32Array`), as
//! three's `getBufferAttributeClass()` picks it. One divergence: a `double`
//! property is stored as `Float32Array`, since this crate's attributes have no
//! 64-bit float kind (WebGPU has no 64-bit vertex format either; three uploads
//! a `Float64Array` it cannot draw).
//!
//! Synchronous, like the crate's other loaders: [`PlyLoader::load`] is
//! `loader.loadAsync( url )` and [`PlyLoader::parse`] `loader.parse( data )`
//! over the file's bytes (three's `ArrayBuffer` path; a string handed to
//! three's `parse()` is the same as its UTF-8 bytes here).

use std::collections::HashMap;
use std::path::Path;

use crate::core::{BufferAttribute, BufferGeometry, TypedArray};
use crate::error::Error;
use crate::math::{Color, ColorSpace};

/// `new PLYLoader()`.
#[derive(Clone, Debug, Default)]
pub struct PlyLoader {
    /// `loader.propertyNameMapping` — a property's name in the file, mapped to
    /// the name the loader looks it up by.
    property_name_mapping: HashMap<String, String>,
    /// `loader.customPropertyMapping` — an attribute name and the element
    /// properties that fill it, in the order three's `Object.keys()` gives
    /// (insertion order).
    custom_property_mapping: Vec<(String, Vec<String>)>,
}

/// One property of an element, as `make_ply_element_property()` records it.
#[derive(Clone, Debug)]
struct Property {
    /// `type`: a scalar type name, or `list`.
    ty: String,
    name: String,
    /// `countType` / `itemType` of a `list`.
    count_type: String,
    item_type: String,
}

#[derive(Clone, Debug)]
struct Element {
    name: String,
    count: usize,
    properties: Vec<Property>,
}

#[derive(Clone, Debug, Default)]
struct Header {
    format: String,
    version: String,
    comments: Vec<String>,
    elements: Vec<Element>,
    header_length: usize,
    obj_info: String,
}

/// A parsed element property: a number, or a list of them. JS numbers, so
/// `f64`; `NaN` where `parseInt` / `parseFloat` found nothing.
#[derive(Clone, Debug)]
enum Value {
    Scalar(f64),
    List(Vec<f64>),
}

type ElementValues = HashMap<String, Value>;

/// One attribute's slot of `getAttributeDescriptor()`.
#[derive(Clone, Debug)]
struct Slot {
    names: Vec<String>,
    ty: String,
    usage: bool,
}

#[derive(Clone, Debug)]
struct Descriptor {
    position: Slot,
    normal: Slot,
    uv: Slot,
    texcoord: Slot,
    color: Slot,
    custom: Vec<(String, Slot)>,
}

#[derive(Debug, Default)]
struct Buffer {
    indices: Vec<f64>,
    vertices: Vec<f64>,
    normals: Vec<f64>,
    uvs: Vec<f64>,
    face_vertex_uvs: Vec<f64>,
    colors: Vec<f64>,
    face_vertex_colors: Vec<f64>,
    custom: Vec<(String, Vec<f64>)>,
    descriptors: HashMap<String, Descriptor>,
}

/// JS `\s`, as far as a PLY header or body can contain it.
fn is_js_whitespace(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

/// `parseInt( n )` on a token that is already whitespace-free: an optional
/// sign and the leading decimal digits; `NaN` with no digits.
fn parse_int(token: &str) -> f64 {
    let (sign, rest) = match token.as_bytes().first() {
        Some(b'-') => (-1.0, &token[1..]),
        Some(b'+') => (1.0, &token[1..]),
        _ => (1.0, token),
    };
    let digits: &str = &rest[..rest.bytes().take_while(u8::is_ascii_digit).count()];
    if digits.is_empty() {
        return f64::NAN;
    }
    sign * digits.parse::<f64>().unwrap_or(f64::NAN)
}

/// `parseFloat( n )`: the longest prefix that is a decimal literal
/// (`Infinity` included); `NaN` when there is none.
fn parse_float(token: &str) -> f64 {
    let bytes = token.as_bytes();
    let mut end = 0;
    if matches!(bytes.first(), Some(b'+' | b'-')) {
        end = 1;
    }
    if token[end..].starts_with("Infinity") {
        let sign = if token.starts_with('-') { -1.0 } else { 1.0 };
        return sign * f64::INFINITY;
    }
    let mantissa_start = end;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    if end < bytes.len() && bytes[end] == b'.' {
        end += 1;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
        }
    }
    let mantissa = &token[mantissa_start..end];
    if mantissa.is_empty() || mantissa == "." {
        return f64::NAN;
    }
    // An exponent counts only when digits follow it.
    if end < bytes.len() && (bytes[end] == b'e' || bytes[end] == b'E') {
        let mut exp_end = end + 1;
        if exp_end < bytes.len() && matches!(bytes[exp_end], b'+' | b'-') {
            exp_end += 1;
        }
        let digits_start = exp_end;
        while exp_end < bytes.len() && bytes[exp_end].is_ascii_digit() {
            exp_end += 1;
        }
        if exp_end > digits_start {
            end = exp_end;
        }
    }
    token[..end].parse::<f64>().unwrap_or(f64::NAN)
}

/// `parseASCIINumber( n, type )`; an unknown type is `undefined` in three,
/// `NaN` here.
fn parse_ascii_number(token: &str, ty: &str) -> f64 {
    match ty {
        "char" | "uchar" | "short" | "ushort" | "int" | "uint" | "int8" | "uint8" | "int16"
        | "uint16" | "int32" | "uint32" => parse_int(token),
        "float" | "double" | "float32" | "float64" => parse_float(token),
        _ => f64::NAN,
    }
}

/// `getColorScale( type )`.
fn color_scale(ty: &str) -> f64 {
    match ty {
        "uchar" | "uint8" => 1.0 / 255.0,
        "ushort" | "uint16" => 1.0 / 65535.0,
        "float" | "float32" | "double" | "float64" => 1.0,
        _ => 1.0 / 255.0,
    }
}

/// `isFloatType( type )`.
fn is_float_type(ty: &str) -> bool {
    matches!(ty, "float" | "float32" | "double" | "float64")
}

/// ECMAScript `ToInt32`-style wrapping of a JS number to an integer of
/// `bits` bits (`ToInt8`, `ToUint16`, …): `NaN` and infinities are 0, the
/// value is truncated toward zero, then taken modulo `2^bits`.
fn wrap(value: f64, bits: u32, signed: bool) -> i64 {
    if !value.is_finite() {
        return 0;
    }
    let modulus = 2f64.powi(bits as i32);
    let mut v = value.trunc() % modulus;
    if v < 0.0 {
        v += modulus;
    }
    let v = v as i64;
    if signed && v >= (1i64 << (bits - 1)) {
        v - (1i64 << bits)
    } else {
        v
    }
}

/// `new ( getBufferAttributeClass( type ) )( values, itemSize, normalized )`.
fn attribute(
    values: &[f64],
    ty: &str,
    item_size: usize,
    normalized: bool,
) -> Result<BufferAttribute, Error> {
    let array = match ty {
        "int8" | "char" => TypedArray::I8(values.iter().map(|&v| wrap(v, 8, true) as i8).collect()),
        "uint8" | "uchar" => {
            TypedArray::U8(values.iter().map(|&v| wrap(v, 8, false) as u8).collect())
        }
        "int16" | "short" => {
            TypedArray::I16(values.iter().map(|&v| wrap(v, 16, true) as i16).collect())
        }
        "uint16" | "ushort" => {
            TypedArray::U16(values.iter().map(|&v| wrap(v, 16, false) as u16).collect())
        }
        "int32" | "int" => {
            TypedArray::I32(values.iter().map(|&v| wrap(v, 32, true) as i32).collect())
        }
        "uint32" | "uint" => {
            TypedArray::U32(values.iter().map(|&v| wrap(v, 32, false) as u32).collect())
        }
        // `Float64BufferAttribute` is stored as `Float32Array`: see the module docs.
        "float32" | "float" | "float64" | "double" => {
            TypedArray::F32(values.iter().map(|&v| v as f32).collect())
        }
        _ => {
            return Err(Error::UnsupportedFormat {
                what: "PLY property type",
                value: ty.to_string(),
            })
        }
    };
    Ok(BufferAttribute::from_typed(array, item_size, normalized))
}

/// `extractHeaderText( bytes )`: the header lines up to `end_header`, joined
/// by `\r`, and where the body starts.
fn extract_header_text(bytes: &[u8]) -> (String, usize) {
    let mut i = 0;
    let mut cont = true;
    let mut line = String::new();
    let mut lines: Vec<String> = Vec::new();

    let has_crnl = bytes.starts_with(b"ply\r\n");

    while cont && i < bytes.len() {
        // `String.fromCharCode( bytes[ i ++ ] )`: one Latin-1 char per byte.
        let c = bytes[i] as char;
        i += 1;
        if c != '\n' && c != '\r' {
            line.push(c);
        } else {
            if line == "end_header" {
                cont = false;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
        }
    }

    // "ascii section using \r\n as line endings"
    if has_crnl {
        i += 1;
    }

    (lines.join("\r") + "\r", i)
}

impl PlyLoader {
    /// `new PLYLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.setPropertyNameMapping( mapping )`: a property named `from` in
    /// the file is read as `to` (`diffuse_red` as `red`, say).
    pub fn set_property_name_mapping<I, K, V>(&mut self, mapping: I) -> &mut Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        self.property_name_mapping = mapping
            .into_iter()
            .map(|(k, v)| (k.into(), v.into()))
            .collect();
        self
    }

    /// `loader.setCustomPropertyNameMapping( mapping )`: an attribute filled
    /// from the named vertex properties, its item size their count.
    pub fn set_custom_property_name_mapping<I, K, P, S>(&mut self, mapping: I) -> &mut Self
    where
        I: IntoIterator<Item = (K, P)>,
        K: Into<String>,
        P: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.custom_property_mapping = mapping
            .into_iter()
            .map(|(k, p)| (k.into(), p.into_iter().map(Into::into).collect()))
            .collect();
        self
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load<P: AsRef<Path>>(&self, path: P) -> Result<BufferGeometry, Error> {
        let bytes = crate::io::read(path.as_ref())?;
        self.parse(&bytes)
    }

    /// `loader.parse( data )` over the file's bytes.
    pub fn parse(&self, data: &[u8]) -> Result<BufferGeometry, Error> {
        let (header_text, header_length) = extract_header_text(data);
        let header = self.parse_header(&header_text, header_length);

        if header.format == "ascii" {
            // `new TextDecoder().decode( bytes )`
            let text = String::from_utf8_lossy(data);
            self.parse_ascii(&text, &header)
        } else {
            self.parse_binary(data, &header)
        }
    }

    /// `parseHeader( data, headerLength )`.
    fn parse_header(&self, data: &str, header_length: usize) -> Header {
        // `/^ply([\s\S]*)end_header(\r\n|\r|\n)/` — greedy, so the last
        // `end_header` followed by a line break.
        let mut header_text = "";
        if let Some(rest) = data.strip_prefix("ply") {
            let mut search = rest.len();
            while let Some(at) = rest[..search].rfind("end_header") {
                let after = &rest[at + "end_header".len()..];
                if after.starts_with('\r') || after.starts_with('\n') {
                    header_text = &rest[..at];
                    break;
                }
                search = at;
            }
        }

        let mut header = Header {
            header_length,
            ..Header::default()
        };

        let mut current: Option<Element> = None;

        for line in header_text.split(['\r', '\n']) {
            let line = line.trim_matches(is_js_whitespace);
            if line.is_empty() {
                continue;
            }
            let mut values: Vec<&str> = line
                .split(is_js_whitespace)
                .filter(|s| !s.is_empty())
                .collect();
            let line_type = values.remove(0);
            let rest = values.join(" ");

            match line_type {
                "format" => {
                    header.format = values.first().copied().unwrap_or("").to_string();
                    header.version = values.get(1).copied().unwrap_or("").to_string();
                }
                "comment" => header.comments.push(rest),
                "element" => {
                    if let Some(element) = current.take() {
                        header.elements.push(element);
                    }
                    current = Some(Element {
                        name: values.first().copied().unwrap_or("").to_string(),
                        // `parseInt( lineValues[ 1 ] )`; a count that is no
                        // number reads no elements.
                        count: {
                            let n = parse_int(values.get(1).copied().unwrap_or(""));
                            if n.is_finite() && n > 0.0 {
                                n as usize
                            } else {
                                0
                            }
                        },
                        properties: Vec::new(),
                    });
                }
                "property" => {
                    if let Some(element) = current.as_mut() {
                        element.properties.push(self.make_property(&values));
                    }
                }
                "obj_info" => header.obj_info = rest,
                // `console.log( 'unhandled', lineType, lineValues )`
                _ => {}
            }
        }

        if let Some(element) = current.take() {
            header.elements.push(element);
        }

        header
    }

    /// `make_ply_element_property( propertyValues, propertyNameMapping )`.
    fn make_property(&self, values: &[&str]) -> Property {
        let get = |i: usize| values.get(i).copied().unwrap_or("").to_string();
        let ty = get(0);
        let (name, count_type, item_type) = if ty == "list" {
            (get(3), get(1), get(2))
        } else {
            (get(1), String::new(), String::new())
        };
        let name = self
            .property_name_mapping
            .get(&name)
            .cloned()
            .unwrap_or(name);
        Property {
            ty,
            name,
            count_type,
            item_type,
        }
    }

    /// `getAttributeDescriptor( properties )`.
    fn attribute_descriptor(&self, properties: &[Property]) -> Descriptor {
        let find = |names: &[&str]| -> Option<&Property> {
            names
                .iter()
                .find_map(|name| properties.iter().find(|p| p.name == *name))
        };

        let slot =
            |found: [Option<&Property>; 3], defaults: [&str; 3], default_ty: &str, n: usize| {
                let names = (0..n)
                    .map(|i| found[i].map_or(defaults[i].to_string(), |p| p.name.clone()))
                    .collect();
                Slot {
                    names,
                    ty: found[0].map_or(default_ty.to_string(), |p| p.ty.clone()),
                    usage: found[..n].iter().all(Option::is_some),
                }
            };

        let x = find(&["x", "px", "posx"]);
        let y = find(&["y", "py", "posy"]);
        let z = find(&["z", "pz", "posz"]);
        let nx = find(&["nx", "normalx"]);
        let ny = find(&["ny", "normaly"]);
        let nz = find(&["nz", "normalz"]);
        let s = find(&["s", "u", "texture_u", "tx"]);
        let t = find(&["t", "v", "texture_v", "ty"]);
        let r = find(&["red", "diffuse_red", "r", "diffuse_r"]);
        let g = find(&["green", "diffuse_green", "g", "diffuse_g"]);
        let b = find(&["blue", "diffuse_blue", "b", "diffuse_b"]);
        let texcoord = find(&["texcoord"]);

        let custom = self
            .custom_property_mapping
            .iter()
            .map(|(attribute, names)| {
                let matched: Vec<Option<&Property>> = names
                    .iter()
                    .map(|name| properties.iter().find(|p| &p.name == name))
                    .collect();
                let types: Vec<&str> = matched.iter().flatten().map(|p| p.ty.as_str()).collect();
                let uniform = !types.is_empty() && types.iter().all(|ty| *ty == types[0]);
                (
                    attribute.clone(),
                    Slot {
                        names: names.clone(),
                        ty: if uniform {
                            types[0].to_string()
                        } else {
                            "float32".to_string()
                        },
                        usage: matched.iter().all(Option::is_some),
                    },
                )
            })
            .collect();

        Descriptor {
            position: slot([x, y, z], ["x", "y", "z"], "float32", 3),
            normal: slot([nx, ny, nz], ["nx", "ny", "nz"], "float32", 3),
            uv: slot([s, t, None], ["s", "t", ""], "float32", 2),
            texcoord: Slot {
                names: Vec::new(),
                ty: texcoord.map_or("float32".to_string(), |p| p.item_type.clone()),
                usage: texcoord.is_some(),
            },
            color: slot([r, g, b], ["red", "green", "blue"], "uchar", 3),
            custom,
        }
    }

    fn create_buffer(&self) -> Buffer {
        Buffer {
            custom: self
                .custom_property_mapping
                .iter()
                .map(|(name, _)| (name.clone(), Vec::new()))
                .collect(),
            ..Buffer::default()
        }
    }

    /// `parseASCII( data, header )`.
    fn parse_ascii(&self, data: &str, header: &Header) -> Result<BufferGeometry, Error> {
        let mut buffer = self.create_buffer();

        // `/end_header\s+(\S[\s\S]*\S|\S)\s*$/`: the first `end_header`
        // followed by whitespace, then everything to the last non-space.
        let mut body: Vec<&str> = Vec::new();
        let mut from = 0;
        while let Some(at) = data[from..].find("end_header") {
            let after = &data[from + at + "end_header".len()..];
            if after.starts_with(is_js_whitespace) {
                let trimmed = after.trim_matches(is_js_whitespace);
                if !trimmed.is_empty() {
                    body = trimmed
                        .split(is_js_whitespace)
                        .filter(|s| !s.is_empty())
                        .collect();
                }
                break;
            }
            from += at + "end_header".len();
        }

        let mut tokens = body.into_iter();

        'elements: for element_desc in &header.elements {
            let descriptor = self.attribute_descriptor(&element_desc.properties);
            buffer
                .descriptors
                .insert(element_desc.name.clone(), descriptor.clone());

            for _ in 0..element_desc.count {
                let Some(element) = parse_ascii_element(&element_desc.properties, &mut tokens)
                else {
                    break 'elements;
                };
                self.handle_element(&mut buffer, &element_desc.name, &element, &descriptor);
            }
        }

        self.post_process(buffer)
    }

    /// `parseBinary( data, header )`.
    fn parse_binary(&self, data: &[u8], header: &Header) -> Result<BufferGeometry, Error> {
        let mut buffer = self.create_buffer();

        let little_endian = header.format == "binary_little_endian";
        let body = data.get(header.header_length..).unwrap_or(&[]);
        let mut loc = 0usize;

        for element_desc in &header.elements {
            let descriptor = self.attribute_descriptor(&element_desc.properties);
            buffer
                .descriptors
                .insert(element_desc.name.clone(), descriptor.clone());

            for _ in 0..element_desc.count {
                let (element, read) =
                    binary_read_element(body, loc, &element_desc.properties, little_endian)?;
                loc += read;
                self.handle_element(&mut buffer, &element_desc.name, &element, &descriptor);
            }
        }

        self.post_process(buffer)
    }

    /// `handleElement( buffer, elementName, element, attributeDescriptor )`.
    fn handle_element(
        &self,
        buffer: &mut Buffer,
        element_name: &str,
        element: &ElementValues,
        descriptor: &Descriptor,
    ) {
        // `element[ name ]`: `undefined` (NaN once in a typed array) when the
        // element has no such property.
        let scalar = |name: &str| match element.get(name) {
            Some(Value::Scalar(v)) => *v,
            _ => f64::NAN,
        };

        if element_name == "vertex" {
            let Descriptor {
                position,
                normal,
                uv,
                color,
                ..
            } = descriptor;

            if position.usage {
                buffer
                    .vertices
                    .extend(position.names.iter().map(|n| scalar(n)));
            }
            if normal.usage {
                buffer
                    .normals
                    .extend(normal.names.iter().map(|n| scalar(n)));
            }
            if uv.usage {
                buffer.uvs.extend(uv.names.iter().map(|n| scalar(n)));
            }
            if color.usage {
                let scale = color_scale(&color.ty);
                let is_float = is_float_type(&color.ty);

                // "convert to float for color space conversion"
                let mut c = Color::new(0.0, 0.0, 0.0);
                c.set_rgb(
                    scalar(&color.names[0]) * scale,
                    scalar(&color.names[1]) * scale,
                    scalar(&color.names[2]) * scale,
                    ColorSpace::Srgb,
                );

                // "convert back to original type"
                let inv_scale = 1.0 / scale;
                for v in [c.r, c.g, c.b] {
                    buffer
                        .colors
                        .push(if is_float { v } else { js_round(v * inv_scale) });
                }
            }

            for (attribute, names) in &self.custom_property_mapping {
                let values = &mut buffer
                    .custom
                    .iter_mut()
                    .find(|(name, _)| name == attribute)
                    .expect("one buffer per custom attribute")
                    .1;
                values.extend(names.iter().map(|n| scalar(n)));
            }
        } else if element_name == "face" {
            // `element.vertex_indices || element.vertex_index` (issue #9338)
            let list = |name: &str| match element.get(name) {
                Some(Value::List(v)) => Some(v.as_slice()),
                _ => None,
            };
            // (an empty list is truthy in JS, so a present `vertex_indices`
            // wins however long it is; neither present is a TypeError in
            // three and no face here).
            let vertex_indices = list("vertex_indices")
                .or_else(|| list("vertex_index"))
                .unwrap_or(&[]);
            let texcoord = list("texcoord");

            if vertex_indices.len() == 3 {
                buffer.indices.extend_from_slice(&vertex_indices[..3]);
                if let Some(tc) = texcoord.filter(|tc| tc.len() == 6) {
                    buffer.face_vertex_uvs.extend_from_slice(&tc[..6]);
                }
            } else if vertex_indices.len() == 4 {
                // "according to the spec, quads need to be split along a
                // specific rule: 4 0 1 2 3 results in 0,1,2 and 0,2,3"
                let v = vertex_indices;
                buffer
                    .indices
                    .extend_from_slice(&[v[0], v[1], v[2], v[0], v[2], v[3]]);
                if let Some(tc) = texcoord.filter(|tc| tc.len() == 8) {
                    buffer.face_vertex_uvs.extend_from_slice(&[
                        tc[0], tc[1], tc[2], tc[3], tc[4], tc[5], tc[0], tc[1], tc[4], tc[5],
                        tc[6], tc[7],
                    ]);
                }
            }

            // face colors
            let color = &descriptor.color;
            if color.usage {
                let scale = color_scale(&color.ty);
                let mut c = Color::new(0.0, 0.0, 0.0);
                c.set_rgb(
                    scalar(&color.names[0]) * scale,
                    scalar(&color.names[1]) * scale,
                    scalar(&color.names[2]) * scale,
                    ColorSpace::Srgb,
                );
                let inv_scale = 1.0 / scale;
                let rgb = [c.r * inv_scale, c.g * inv_scale, c.b * inv_scale];
                let corners = if vertex_indices.len() == 4 { 6 } else { 3 };
                for _ in 0..corners {
                    buffer.face_vertex_colors.extend_from_slice(&rgb);
                }
            }
        }
    }

    /// `postProcess( buffer )`.
    fn post_process(&self, buffer: Buffer) -> Result<BufferGeometry, Error> {
        let mut geometry = BufferGeometry::default();

        let vertex = buffer.descriptors.get("vertex");

        // mandatory buffer data
        if !buffer.indices.is_empty() {
            let indices: Vec<u32> = buffer
                .indices
                .iter()
                .map(|&i| wrap(i, 32, false) as u32)
                .collect();
            geometry.set_index(&indices);
        }

        let position_type = vertex.map_or("float32", |d| d.position.ty.as_str());
        geometry.set_attribute(
            "position",
            attribute(&buffer.vertices, position_type, 3, false)?,
        );

        // optional buffer data
        if let Some(vertex) = vertex {
            if !buffer.normals.is_empty() {
                geometry.set_attribute(
                    "normal",
                    attribute(&buffer.normals, &vertex.normal.ty, 3, false)?,
                );
            }
            if !buffer.uvs.is_empty() {
                geometry.set_attribute("uv", attribute(&buffer.uvs, &vertex.uv.ty, 2, false)?);
            }
            if !buffer.colors.is_empty() {
                let ty = &vertex.color.ty;
                geometry.set_attribute(
                    "color",
                    attribute(&buffer.colors, ty, 3, !is_float_type(ty))?,
                );
            }
        }

        if !buffer.face_vertex_uvs.is_empty() || !buffer.face_vertex_colors.is_empty() {
            geometry = geometry.to_non_indexed();
            let face = buffer.descriptors.get("face");

            if !buffer.face_vertex_uvs.is_empty() {
                let ty = face.map_or("float32", |d| d.texcoord.ty.as_str());
                geometry.set_attribute("uv", attribute(&buffer.face_vertex_uvs, ty, 2, false)?);
            }
            if !buffer.face_vertex_colors.is_empty() {
                let ty = face.map_or("uchar", |d| d.color.ty.as_str());
                geometry.set_attribute(
                    "color",
                    attribute(&buffer.face_vertex_colors, ty, 3, !is_float_type(ty))?,
                );
            }
        }

        // custom buffer data
        for (name, values) in &buffer.custom {
            if values.is_empty() {
                continue;
            }
            let ty = vertex
                .and_then(|d| d.custom.iter().find(|(n, _)| n == name))
                .map_or("float32", |(_, slot)| slot.ty.as_str());
            let item_size = self
                .custom_property_mapping
                .iter()
                .find(|(n, _)| n == name)
                .map_or(1, |(_, names)| names.len());
            geometry.set_attribute(name, attribute(values, ty, item_size, false)?);
        }

        let _ = geometry.compute_bounding_sphere();

        Ok(geometry)
    }
}

/// `Math.round( x )`: half-way cases go up (toward +∞).
fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// `parseASCIIElement( properties, tokens )`: `None` when the tokens run out.
fn parse_ascii_element<'a>(
    properties: &[Property],
    tokens: &mut impl Iterator<Item = &'a str>,
) -> Option<ElementValues> {
    let mut element = ElementValues::new();
    for property in properties {
        let token = tokens.next()?;
        if property.ty == "list" {
            let n = parse_ascii_number(token, &property.count_type);
            let mut list = Vec::new();
            let mut j = 0.0;
            while j < n {
                list.push(parse_ascii_number(tokens.next()?, &property.item_type));
                j += 1.0;
            }
            element.insert(property.name.clone(), Value::List(list));
        } else {
            element.insert(
                property.name.clone(),
                Value::Scalar(parse_ascii_number(token, &property.ty)),
            );
        }
    }
    Some(element)
}

/// `getBinaryReader( dataview, type, little_endian )`: the value at `at` and
/// its size.
fn read_binary(
    body: &[u8],
    at: usize,
    ty: &str,
    little_endian: bool,
) -> Result<(f64, usize), Error> {
    let size = match ty {
        "int8" | "char" | "uint8" | "uchar" => 1,
        "int16" | "short" | "uint16" | "ushort" => 2,
        "int32" | "int" | "uint32" | "uint" | "float32" | "float" => 4,
        "float64" | "double" => 8,
        _ => {
            return Err(Error::UnsupportedFormat {
                what: "PLY property type",
                value: ty.to_string(),
            })
        }
    };
    // `DataView.get*()` past the end throws a RangeError.
    let bytes = body
        .get(at..at + size)
        .ok_or_else(|| Error::UnsupportedFormat {
            what: "PLY binary body",
            value: format!("read of {size} bytes at {at} past the end ({})", body.len()),
        })?;
    let mut raw = [0u8; 8];
    raw[..size].copy_from_slice(bytes);
    if !little_endian {
        raw[..size].reverse();
    }
    let value = match ty {
        "int8" | "char" => f64::from(raw[0] as i8),
        "uint8" | "uchar" => f64::from(raw[0]),
        "int16" | "short" => f64::from(i16::from_le_bytes([raw[0], raw[1]])),
        "uint16" | "ushort" => f64::from(u16::from_le_bytes([raw[0], raw[1]])),
        "int32" | "int" => f64::from(i32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]])),
        "uint32" | "uint" => f64::from(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]])),
        "float32" | "float" => f64::from(f32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]])),
        _ => f64::from_le_bytes(raw),
    };
    Ok((value, size))
}

/// `binaryReadElement( at, properties )`: the element and the bytes read.
fn binary_read_element(
    body: &[u8],
    at: usize,
    properties: &[Property],
    little_endian: bool,
) -> Result<(ElementValues, usize), Error> {
    let mut element = ElementValues::new();
    let mut read = 0;
    for property in properties {
        if property.ty == "list" {
            let (n, size) = read_binary(body, at + read, &property.count_type, little_endian)?;
            read += size;
            let mut list = Vec::new();
            let mut j = 0.0;
            while j < n {
                let (value, size) =
                    read_binary(body, at + read, &property.item_type, little_endian)?;
                read += size;
                list.push(value);
                j += 1.0;
            }
            element.insert(property.name.clone(), Value::List(list));
        } else {
            let (value, size) = read_binary(body, at + read, &property.ty, little_endian)?;
            read += size;
            element.insert(property.name.clone(), Value::Scalar(value));
        }
    }
    Ok((element, read))
}

#[cfg(test)]
mod tests {
    use super::{parse_float, parse_int, wrap};

    #[test]
    fn parse_int_and_parse_float_read_prefixes_as_js_does() {
        assert_eq!(parse_int("12"), 12.0);
        assert_eq!(parse_int("-3.7"), -3.0);
        assert!(parse_int("x").is_nan());
        assert_eq!(parse_float("1.5e3"), 1500.0);
        assert_eq!(parse_float("-0.25abc"), -0.25);
        assert_eq!(parse_float("2e"), 2.0);
        assert!(parse_float(".").is_nan());
    }

    #[test]
    fn typed_array_conversion_wraps_as_js_does() {
        assert_eq!(wrap(300.0, 8, false), 44);
        assert_eq!(wrap(-1.0, 8, false), 255);
        assert_eq!(wrap(200.0, 8, true), -56);
        assert_eq!(wrap(f64::NAN, 16, false), 0);
        assert_eq!(wrap(254.9, 8, false), 254);
    }
}
