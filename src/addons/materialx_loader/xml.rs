//! The XML a MaterialX document is written in, read into a tree of elements
//! (`DOMParser.parseFromString( text, 'application/xml' )` in
//! `MaterialXParser.js`). The subset MaterialX uses: elements, attributes
//! in single or double quotes, self-closing tags, comments, processing
//! instructions, `CDATA` and the five predefined entities and character
//! references. Text content is not kept: MaterialX holds every value in an
//! attribute.

/// One element: its tag, its attributes in document order and its child
/// elements.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct XmlElement {
    /// `nodeName`.
    pub name: String,
    /// `( name, value )`, entities resolved.
    pub attributes: Vec<(String, String)>,
    /// The child elements, in order.
    pub children: Vec<XmlElement>,
}

impl XmlElement {
    /// `getAttribute( name )`.
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

/// Parses `text` and returns its root element, or what is wrong with it.
///
/// # Errors
///
/// A message naming the byte offset where the text stops being XML.
pub fn parse(text: &str) -> Result<XmlElement, String> {
    let mut parser = Parser {
        s: text.as_bytes(),
        i: 0,
    };
    parser.skip_misc()?;
    let root = parser.element()?;
    parser.skip_misc()?;
    if parser.i < parser.s.len() {
        return Err(format!("content after the root element at {}", parser.i));
    }
    Ok(root)
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn starts(&self, prefix: &str) -> bool {
        self.s[self.i..].starts_with(prefix.as_bytes())
    }

    fn skip_until(&mut self, end: &str) -> Result<(), String> {
        let at = self.i;
        while self.i < self.s.len() {
            if self.starts(end) {
                self.i += end.len();
                return Ok(());
            }
            self.i += 1;
        }
        Err(format!("unterminated construct at {at} (expected {end:?})"))
    }

    fn skip_space(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }

    /// Whitespace, comments, processing instructions and a doctype.
    fn skip_misc(&mut self) -> Result<(), String> {
        loop {
            self.skip_space();
            if self.starts("<?") {
                self.skip_until("?>")?;
            } else if self.starts("<!--") {
                self.skip_until("-->")?;
            } else if self.starts("<!DOCTYPE") {
                self.skip_until(">")?;
            } else {
                return Ok(());
            }
        }
    }

    fn name(&mut self) -> Result<String, String> {
        let start = self.i;
        while self.i < self.s.len() {
            let c = self.s[self.i];
            if c.is_ascii_whitespace() || matches!(c, b'=' | b'>' | b'/' | b'<') {
                break;
            }
            self.i += 1;
        }
        if start == self.i {
            return Err(format!("a name expected at {start}"));
        }
        Ok(String::from_utf8_lossy(&self.s[start..self.i]).into_owned())
    }

    fn element(&mut self) -> Result<XmlElement, String> {
        if !self.starts("<") {
            return Err(format!("an element expected at {}", self.i));
        }
        self.i += 1;
        let mut element = XmlElement {
            name: self.name()?,
            ..XmlElement::default()
        };
        loop {
            self.skip_space();
            if self.starts("/>") {
                self.i += 2;
                return Ok(element);
            }
            if self.starts(">") {
                self.i += 1;
                break;
            }
            let name = self.name()?;
            self.skip_space();
            if !self.starts("=") {
                return Err(format!("'=' expected after {name} at {}", self.i));
            }
            self.i += 1;
            self.skip_space();
            let quote = *self
                .s
                .get(self.i)
                .ok_or_else(|| "an attribute value expected".to_string())?;
            if quote != b'"' && quote != b'\'' {
                return Err(format!("a quoted value expected at {}", self.i));
            }
            self.i += 1;
            let start = self.i;
            while self.i < self.s.len() && self.s[self.i] != quote {
                self.i += 1;
            }
            if self.i >= self.s.len() {
                return Err(format!("unterminated attribute value at {start}"));
            }
            let raw = String::from_utf8_lossy(&self.s[start..self.i]).into_owned();
            self.i += 1;
            element.attributes.push((name, unescape(&raw)));
        }
        // Content: child elements, text, comments, CDATA, until the end tag.
        loop {
            if self.i >= self.s.len() {
                return Err(format!("<{}> is never closed", element.name));
            }
            if self.starts("</") {
                self.i += 2;
                let name = self.name()?;
                if name != element.name {
                    return Err(format!("</{name}> closes <{}>", element.name));
                }
                self.skip_space();
                if !self.starts(">") {
                    return Err(format!("'>' expected at {}", self.i));
                }
                self.i += 1;
                return Ok(element);
            }
            if self.starts("<!--") {
                self.skip_until("-->")?;
            } else if self.starts("<![CDATA[") {
                self.skip_until("]]>")?;
            } else if self.starts("<?") {
                self.skip_until("?>")?;
            } else if self.starts("<") {
                element.children.push(self.element()?);
            } else {
                self.i += 1;
            }
        }
    }
}

/// The predefined entities and character references.
fn unescape(raw: &str) -> String {
    if !raw.contains('&') {
        return raw.to_string();
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest.find(';') else {
            out.push_str(rest);
            return out;
        };
        let entity = &rest[1..end];
        let decoded = match entity {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => entity
                .strip_prefix("#x")
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match decoded {
            Some(c) => out.push(c),
            None => out.push_str(&rest[..=end]),
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_materialx_document() {
        let root = parse(
            r#"<?xml version="1.0"?>
<!-- a comment -->
<materialx version="1.39" colorspace="lin_rec709">
  <nodegraph name="NG">
    <image name="img" type="color3"><input name="file" type="filename" value="a&amp;b.png" /></image>
    <output name="out" type='color3' nodename="img"/>
  </nodegraph>
</materialx>"#,
        )
        .unwrap();
        assert_eq!(root.name, "materialx");
        assert_eq!(root.attribute("colorspace"), Some("lin_rec709"));
        let graph = &root.children[0];
        assert_eq!(graph.children.len(), 2);
        assert_eq!(
            graph.children[0].children[0].attribute("value"),
            Some("a&b.png")
        );
        assert_eq!(graph.children[1].attribute("type"), Some("color3"));
    }

    #[test]
    fn refuses_a_mismatched_end_tag() {
        assert!(parse("<a><b></a>").is_err());
    }
}
