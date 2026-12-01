//! Port of `edu.mit.csail.sdg.alloy4.XMLNode` (the small XML parser the visualizer reads
//! instances and themes with). Same grammar subset, same pushback model (`read`/`peek`),
//! same line/column bookkeeping and the same error messages as the Java `IOException`s.
//!
//! Java reads UTF-16 code units from a `Reader`; we do the same (`Vec<u16>`), so `&#...;`
//! entities are truncated to 16 bits exactly like `(char) ch`.

use std::path::Path;

/// Java `IOException` raised by the parser; the message is Java's text
/// (`Error at line Y column X: ...`) or the I/O error text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlError(pub String);

impl std::fmt::Display for XmlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for XmlError {}

pub type XmlResult<T> = Result<T, XmlError>;

/// An element (`type`, attributes, children) or a text node (`type == ""`, `text` set).
// Java: XMLNode
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct XmlNode {
    ty: String,
    text: String,
    /// Java `LinkedHashMap`: insertion order; a repeated key keeps its first position.
    attrs: Vec<(String, String)>,
    sub: Vec<XmlNode>,
}

impl XmlNode {
    /// `new XMLNode(Reader)` (parseText = false).
    pub fn parse(input: &str) -> XmlResult<XmlNode> {
        Self::parse_with_text(input, false)
    }

    /// `new XMLNode(Reader, parseText)`: with `parse_text`, non-empty character data becomes
    /// text child nodes (including whitespace-only runs, as in Java).
    pub fn parse_with_text(input: &str, parse_text: bool) -> XmlResult<XmlNode> {
        let units: Vec<u16> = input.encode_utf16().collect();
        Self::parse_units(&units, parse_text)
    }

    /// `new XMLNode(File)`: the file is decoded as UTF-8 (malformed bytes become U+FFFD, as
    /// Java's `InputStreamReader` does), and text is not parsed.
    pub fn from_file(path: &Path) -> XmlResult<XmlNode> {
        let bytes = std::fs::read(path).map_err(|e| XmlError(e.to_string()))?;
        let text = String::from_utf8_lossy(&bytes);
        Self::parse(&text)
    }

    fn parse_units(units: &[u16], parse_text: bool) -> XmlResult<XmlNode> {
        let mut p = Parser {
            src: units,
            pos: 0,
            x: 1,
            y: 1,
            read: -2,
            want_text: parse_text,
        };
        let mut root = XmlNode::default();
        if p.skip_nondata(false)? != '<' as i32 {
            return p.malform("Expects start of root element.");
        }
        p.parse_element(&mut root)?;
        if p.skip_nondata(false)? != -1 {
            return p.malform("Expects end of file.");
        }
        Ok(root)
    }

    /// Element name, or `""` for a text node.
    pub fn get_type(&self) -> &str {
        &self.ty
    }

    /// Character data of a text node, `""` for elements.
    pub fn get_text(&self) -> &str {
        &self.text
    }

    /// Java `is(type)`.
    pub fn is(&self, ty: &str) -> bool {
        self.ty == ty
    }

    /// Number of direct children (text nodes included).
    pub fn count(&self) -> usize {
        self.sub.len()
    }

    /// All direct children in document order.
    pub fn children(&self) -> std::slice::Iter<'_, XmlNode> {
        self.sub.iter()
    }

    /// Java `getChildren(type)`: direct children whose type equals `ty`, in order.
    pub fn children_of<'a>(&'a self, ty: &'a str) -> impl Iterator<Item = &'a XmlNode> + 'a {
        self.sub.iter().filter(move |c| c.ty == ty)
    }

    /// Attributes in insertion order (Java `attributes()`).
    pub fn attributes(&self) -> impl Iterator<Item = (&str, &str)> {
        self.attrs.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    /// Java `getAttribute(name)`: `""` when missing.
    pub fn get_attribute(&self, name: &str) -> &str {
        self.get_attribute_or(name, "")
    }

    /// Java `getAttribute(name, defaultValue)`.
    pub fn get_attribute_or<'a>(&'a self, name: &str, default: &'a str) -> &'a str {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
            .unwrap_or(default)
    }

    fn add_text(&mut self, buf: &mut Vec<u16>) {
        if buf.is_empty() {
            return;
        }
        let node = XmlNode {
            ty: String::new(),
            text: String::from_utf16_lossy(buf),
            attrs: Vec::new(),
            sub: Vec::new(),
        };
        buf.clear();
        self.sub.push(node);
    }

    /// Java `LinkedHashMap.put`: replaces the value of an existing key in place.
    fn put_attr(&mut self, key: String, value: String) {
        if let Some(slot) = self.attrs.iter_mut().find(|(k, _)| *k == key) {
            slot.1 = value;
        } else {
            self.attrs.push((key, value));
        }
    }
}

/// Java `XMLParser`. `read` holds the one-character pushback: `-2` = empty, `-1` = end of input.
struct Parser<'a> {
    src: &'a [u16],
    pos: usize,
    /// Current column (1-based) and line (1-based), as Java's `x` and `y`.
    x: i32,
    y: i32,
    read: i32,
    want_text: bool,
}

fn is_ws(ch: i32) -> bool {
    ch == ' ' as i32 || ch == '\t' as i32 || ch == '\r' as i32 || ch == '\n' as i32
}

/// Java `Integer.parseInt(s, radix)` for ASCII input: optional sign, digits, no overflow.
fn java_parse_int(s: &[u16], radix: u32) -> Option<i64> {
    let (neg, digits) = match s.first() {
        Some(&c) if c == '-' as u16 => (true, &s[1..]),
        Some(&c) if c == '+' as u16 => (false, &s[1..]),
        _ => (false, s),
    };
    if digits.is_empty() {
        return None;
    }
    let mut v: i64 = 0;
    for &c in digits {
        let d = char::from_u32(c as u32)?.to_digit(radix)? as i64;
        v = v * radix as i64 + d;
        if v > i32::MAX as i64 + 1 {
            return None;
        }
    }
    let v = if neg { -v } else { v };
    if v < i32::MIN as i64 || v > i32::MAX as i64 {
        None
    } else {
        Some(v)
    }
}

impl<'a> Parser<'a> {
    fn malform<T>(&self, msg: &str) -> XmlResult<T> {
        Err(XmlError(format!(
            "Error at line {} column {}: {}",
            self.y, self.x, msg
        )))
    }

    /// Java `read()`: consumes one character (or the pushback); EOF is an error.
    fn read(&mut self) -> XmlResult<i32> {
        if self.read < -1 {
            self.read = self.raw_read();
        }
        if self.read < 0 {
            return self.malform("Unexpected end of file.");
        }
        if self.read == '\n' as i32 {
            self.x = 1;
            self.y += 1;
        } else {
            self.x += 1;
        }
        let ans = self.read;
        self.read = -2;
        Ok(ans)
    }

    /// Java `peek()`: looks at the next character without consuming it (-1 at EOF).
    fn peek(&mut self) -> i32 {
        if self.read < -1 {
            self.read = self.raw_read();
        }
        self.read
    }

    fn raw_read(&mut self) -> i32 {
        match self.src.get(self.pos) {
            Some(&c) => {
                self.pos += 1;
                c as i32
            }
            None => -1,
        }
    }

    /// Java `skipUntil(char1, char2)`: skips up to and including the two-character sequence.
    fn skip_until(&mut self, c1: char, c2: char) -> XmlResult<()> {
        loop {
            let ch = self.read()?;
            if ch == c1 as i32 && self.peek() == c2 as i32 {
                self.read = -2;
                return Ok(());
            }
        }
    }

    /// Java `expect(String)`: the next characters must spell `s`; column/line are restored on error.
    fn expect(&mut self, s: &str) -> XmlResult<()> {
        let (save_x, save_y) = (self.x, self.y);
        for c in s.chars() {
            if self.read()? != c as i32 {
                self.x = save_x;
                self.y = save_y;
                return self.malform(&format!("Expects the string \"{}\"", s));
            }
        }
        Ok(())
    }

    /// Java `skipSpace()`: skips XML whitespace and returns the first other character.
    fn skip_space(&mut self) -> XmlResult<i32> {
        loop {
            let ch = self.read()?;
            if !is_ws(ch) {
                return Ok(ch);
            }
        }
    }

    /// Java `skipNondata(inner)`: skips whitespace, `<?...?>`, comments and `<!...>`; returns
    /// the next significant character, or -1 at end of input.
    fn skip_nondata(&mut self, inner: bool) -> XmlResult<i32> {
        loop {
            let mut ch = self.peek();
            if ch < 0 {
                return Ok(-1);
            }
            self.read = -2;
            if is_ws(ch) {
                continue;
            }
            if ch == '<' as i32 {
                ch = self.read()?;
                if ch == '?' as i32 {
                    self.skip_until('?', '>')?;
                    continue;
                }
                if ch != '!' as i32 {
                    self.read = ch;
                    return Ok('<' as i32);
                }
                if self.peek() == '-' as i32 {
                    self.read = -2;
                    if self.read()? != '-' as i32 {
                        return self.malform("Expects start of <!--...-->");
                    }
                    self.skip_until('-', '-')?;
                    if self.read()? != '>' as i32 {
                        return self.malform("Expects end of <!--...-->");
                    }
                    continue;
                }
                if self.skip_nondata(true)? != '>' as i32 {
                    return self.malform("Expects end of <!...>");
                }
            } else if !inner || ch == ']' as i32 || ch == '>' as i32 {
                return Ok(ch);
            } else if ch == '[' as i32 {
                if self.skip_nondata(true)? != ']' as i32 {
                    return self.malform("Expects end of [...]");
                }
            } else if ch == '\'' as i32 || ch == '"' as i32 {
                while self.read()? != ch {}
            }
        }
    }

    /// Java `parseName()`: reads up to a delimiter, which is pushed back.
    fn parse_name(&mut self) -> XmlResult<String> {
        let mut sb: Vec<u16> = Vec::new();
        loop {
            let ch = self.read()?;
            let delim = is_ws(ch)
                || matches!(
                    char::from_u32(ch as u32),
                    Some('=' | '/' | '<' | '>' | '[' | ']')
                );
            if delim {
                self.read = ch;
                return Ok(String::from_utf16_lossy(&sb));
            }
            sb.push(ch as u16);
        }
    }

    /// Java `parseValue(delim)`: reads an attribute value or character data up to `delim`
    /// (consumed), decoding `&amp;`-style and numeric entities.
    fn parse_value(&mut self, delim: i32) -> XmlResult<Vec<u16>> {
        let mut sb: Vec<u16> = Vec::new();
        loop {
            let mut ch = self.read()?;
            if ch == delim {
                return Ok(sb);
            }
            if ch == '&' as i32 {
                let mut sb2: Vec<u16> = Vec::new();
                loop {
                    ch = self.read()?;
                    if ch == ';' as i32 {
                        break;
                    }
                    sb2.push(ch as u16);
                }
                let name = String::from_utf16_lossy(&sb2);
                let hex = sb2.len() > 2 && sb2[0] == '#' as u16 && sb2[1] == 'x' as u16;
                let dec = !hex && sb2.len() > 1 && sb2[0] == '#' as u16;
                ch = if hex {
                    java_parse_int(&sb2[2..], 16)
                        .map(|v| v as i32)
                        .unwrap_or(-1)
                } else if dec {
                    java_parse_int(&sb2[1..], 10)
                        .map(|v| v as i32)
                        .unwrap_or(-1)
                } else {
                    match name.as_str() {
                        "amp" => '&' as i32,
                        "quot" => '"' as i32,
                        "apos" => '\'' as i32,
                        "lt" => '<' as i32,
                        "gt" => '>' as i32,
                        _ => -1,
                    }
                };
                if ch < 0 {
                    return self.malform(&format!("The entity \"&{};\" is unknown.", name));
                }
            }
            sb.push(ch as u16);
        }
    }

    /// Java `parseElement(target)`: after `<`, reads the name, attributes, then `/>` or
    /// `>content</name>`.
    fn parse_element(&mut self, target: &mut XmlNode) -> XmlResult<()> {
        target.ty = self.parse_name()?;
        loop {
            let mut space = false;
            let mut ch = self.read()?;
            if is_ws(ch) {
                space = true;
                ch = self.skip_space()?;
            }
            if ch == '=' as i32 {
                return self.malform("Unexpected '='");
            }
            if ch == '/' as i32 {
                if self.read()? != '>' as i32 {
                    return self.malform("Expects '/>'");
                }
                break;
            }
            if ch == '>' as i32 {
                self.parse_content(target)?;
                if target.ty != self.parse_name()? {
                    return self.malform("Start tag and end tag must have matching types.");
                }
                if self.skip_space()? != '>' as i32 {
                    return self.malform(&format!("Expects '</{}>'", target.ty));
                }
                break;
            }
            if !space {
                return self.malform("Whitespace needed before a (key,value) pair.");
            }
            self.read = ch;
            let key = self.parse_name()?;
            if key.is_empty() {
                return self.malform("Attribute name cannot be empty.");
            }
            if self.skip_space()? != '=' as i32 {
                return self.malform("Expects = after the attribute name.");
            }
            ch = self.skip_space()?;
            if ch != '\'' as i32 && ch != '"' as i32 {
                return self.malform("Expects ' or \" as the start of the attribute value.");
            }
            let value = self.parse_value(ch)?;
            target.put_attr(key, String::from_utf16_lossy(&value));
        }
        Ok(())
    }

    /// Java `parseContent(parent)`: children, character data (when wanted), comments, CDATA
    /// and processing instructions, up to the closing `</`.
    fn parse_content(&mut self, parent: &mut XmlNode) -> XmlResult<()> {
        let mut sb: Option<Vec<u16>> = if self.want_text {
            Some(Vec::new())
        } else {
            None
        };
        'again: loop {
            match sb.as_mut() {
                None => while self.read()? != '<' as i32 {},
                Some(buf) => {
                    let text = self.parse_value('<' as i32)?;
                    buf.extend(text.into_iter().map(|c| {
                        if c == '\r' as u16 || c == '\n' as u16 {
                            ' ' as u16
                        } else {
                            c
                        }
                    }));
                    parent.add_text(buf);
                }
            }
            let mut ch = self.read()?;
            if ch == '/' as i32 {
                return Ok(());
            }
            if ch == '?' as i32 {
                self.skip_until('?', '>')?;
                continue;
            }
            if ch == '!' as i32 {
                ch = self.read()?;
                if ch == '-' as i32 {
                    if self.read()? != '-' as i32 {
                        return self.malform("Expects start of <!--...-->");
                    }
                    self.skip_until('-', '-')?;
                    if self.read()? != '>' as i32 {
                        return self.malform("Expects end of <!--...-->");
                    }
                    continue;
                }
                if ch != '[' as i32 {
                    return self.malform("Expects <![CDATA[...]]>");
                }
                self.expect("CDATA[")?;
                let (mut ah, mut bh) = (0i32, 0i32);
                loop {
                    ch = self.read()?;
                    if ah == ']' as i32 && bh == ']' as i32 && ch == '>' as i32 {
                        if let Some(buf) = sb.as_mut() {
                            parent.add_text(buf);
                        }
                        continue 'again;
                    }
                    if ah > 0 {
                        if let Some(buf) = sb.as_mut() {
                            buf.push(ah as u16);
                        }
                    }
                    ah = bh;
                    bh = ch;
                }
            }
            self.read = ch;
            let mut child = XmlNode::default();
            self.parse_element(&mut child)?;
            parent.sub.push(child);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elements_attributes_and_entities() {
        let n = XmlNode::parse(r#"<?xml version="1.0"?><!-- c --><a x='1' y="a&amp;&#65;&#x42;&lt;"><b/><b k="v">t</b></a>"#)
            .unwrap();
        assert_eq!(n.get_type(), "a");
        assert_eq!(n.get_attribute("x"), "1");
        assert_eq!(n.get_attribute("y"), "a&AB<");
        assert_eq!(n.get_attribute("missing"), "");
        assert_eq!(n.get_attribute_or("missing", "d"), "d");
        assert_eq!(n.count(), 2);
        assert_eq!(n.children_of("b").count(), 2);
        assert_eq!(n.children().next().unwrap().count(), 0);
        let attrs: Vec<_> = n.attributes().collect();
        assert_eq!(attrs, vec![("x", "1"), ("y", "a&AB<")]);
    }

    #[test]
    fn text_nodes_only_when_requested() {
        let src = "<a>\n <b>x</b>\n</a>";
        let plain = XmlNode::parse(src).unwrap();
        assert_eq!(plain.count(), 1);
        let with_text = XmlNode::parse_with_text(src, true).unwrap();
        assert_eq!(with_text.count(), 3);
        let first = with_text.children().next().unwrap();
        assert!(first.is(""));
        assert_eq!(first.get_text(), "  ");
        assert_eq!(with_text.children().nth(2).unwrap().get_text(), " ");
    }

    #[test]
    fn cdata_and_duplicate_attribute() {
        let n = XmlNode::parse_with_text("<a><![CDATA[x]]y]]></a>", true).unwrap();
        assert_eq!(n.children().next().unwrap().get_text(), "x]]y");
        let d = XmlNode::parse(r#"<a k="1" j="2" k="3"/>"#).unwrap();
        let attrs: Vec<_> = d.attributes().collect();
        assert_eq!(attrs, vec![("k", "3"), ("j", "2")]);
    }

    #[test]
    fn java_error_messages() {
        let e = XmlNode::parse("<a></b>").unwrap_err();
        assert_eq!(
            e.0,
            "Error at line 1 column 9: Start tag and end tag must have matching types."
        );
        let e = XmlNode::parse("<a x=1/>").unwrap_err();
        assert_eq!(
            e.0,
            "Error at line 1 column 10: Expects ' or \" as the start of the attribute value."
        );
        let e = XmlNode::parse_with_text("<a>&foo;</a>", true).unwrap_err();
        assert_eq!(
            e.0,
            "Error at line 1 column 10: The entity \"&foo;\" is unknown."
        );
        let e = XmlNode::parse_with_text("<a>&#x;</a>", true).unwrap_err();
        assert_eq!(
            e.0,
            "Error at line 1 column 9: The entity \"&#x;\" is unknown."
        );
        assert_eq!(XmlNode::parse("<a>&foo;</a>").unwrap().count(), 0);
        let e = XmlNode::parse("<a>").unwrap_err();
        assert_eq!(e.0, "Error at line 1 column 5: Unexpected end of file.");
        let e = XmlNode::parse("x<a/>").unwrap_err();
        assert_eq!(
            e.0,
            "Error at line 1 column 1: Expects start of root element."
        );
        let e = XmlNode::parse("<a/>x").unwrap_err();
        assert_eq!(e.0, "Error at line 1 column 6: Expects end of file.");
    }

    #[test]
    fn parses_every_visualizer_input() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../harness/viz/inputs");
        let Ok(rd) = std::fs::read_dir(&dir) else {
            return; // harness not present in this checkout
        };
        let mut n = 0;
        for ent in rd {
            let path = ent.unwrap().path();
            if path.extension().and_then(|e| e.to_str()) != Some("xml") {
                continue;
            }
            let root =
                XmlNode::from_file(&path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
            assert!(!root.get_type().is_empty(), "{}", path.display());
            n += 1;
        }
        assert!(n == 0 || n >= 200, "expected ~215 inputs, found {n}");
    }
}
