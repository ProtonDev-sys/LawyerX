//! XmpMetadataReader with a small namespace-aware XML parser standing in for
//! `XmlReader` + `XDocument` (DTDs prohibited, any well-formedness error drops the packet).

use super::util::Collector;

const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";
const MAXIMUM_DEPTH: usize = 256;

struct Attribute {
    namespace: String,
    local: String,
    value: String,
    is_namespace_declaration: bool,
}

struct Element {
    namespace: String,
    local: String,
    attributes: Vec<Attribute>,
    /// Indices of child elements in the arena.
    children: Vec<usize>,
    parent: Option<usize>,
    text: String,
}

/// XmpMetadataReader.Read.
pub(crate) fn read(data: &[u8], metadata: &mut Collector) {
    if data.is_empty() {
        return;
    }
    let Some(start) = data.iter().position(|&b| b == b'<') else { return };
    let Some(end) = data.iter().rposition(|&b| b == b'>') else { return };
    if end <= start {
        return;
    }
    let Ok(text) = std::str::from_utf8(&data[start..=end]) else { return };
    let Some(elements) = parse(text) else { return };

    let mut count = 0;
    for element in &elements {
        for attribute in &element.attributes {
            if attribute.is_namespace_declaration || is_structural(&attribute.local) {
                continue;
            }
            metadata.add("XMP", &friendly_name(&attribute.namespace, &attribute.local), &attribute.value);
            count += 1;
            if count >= 256 {
                return;
            }
        }
    }

    for element in elements.iter().filter(|element| element.children.is_empty()) {
        if is_structural(&element.local) {
            continue;
        }
        let value = element.text.trim();
        if value.is_empty() {
            continue;
        }
        let language = element
            .attributes
            .iter()
            .find(|attribute| attribute.namespace == XML_NAMESPACE && attribute.local == "lang");
        let parent = element.parent.map(|index| &elements[index]);
        let mut name = match parent {
            Some(parent) if parent.local == "Alt" => match parent.parent.map(|index| &elements[index]) {
                Some(grandparent) => friendly_name(&grandparent.namespace, &grandparent.local),
                None => friendly_name(&element.namespace, &element.local),
            },
            _ => friendly_name(&element.namespace, &element.local),
        };
        if let Some(language) = language {
            name.push_str(&format!(" ({})", language.value));
        }
        metadata.add("XMP", &name, value);
        count += 1;
        if count >= 256 {
            return;
        }
    }
}

fn is_structural(local: &str) -> bool {
    matches!(local, "about" | "parseType" | "Description" | "RDF" | "Alt" | "Bag" | "Seq" | "li")
}

fn friendly_name(namespace: &str, local: &str) -> String {
    let prefix = match namespace {
        "http://purl.org/dc/elements/1.1/" => "Dublin Core",
        "http://ns.adobe.com/xap/1.0/" => "XMP",
        "http://ns.adobe.com/photoshop/1.0/" => "Photoshop",
        "http://ns.adobe.com/exif/1.0/" => "EXIF",
        "http://ns.adobe.com/tiff/1.0/" => "TIFF",
        _ => "",
    };
    if prefix.is_empty() { local.to_string() } else { format!("{prefix} {local}") }
}

// ---------------------------------------------------------------------------------------
// Parser
// ---------------------------------------------------------------------------------------

struct Parser {
    text: Vec<char>,
    pos: usize,
    elements: Vec<Element>,
    scopes: Vec<Vec<(String, String)>>,
}

/// Parses a document into elements in document order (`Descendants()`), or None on any
/// error an XmlReader with DtdProcessing.Prohibit would raise.
fn parse(source: &str) -> Option<Vec<Element>> {
    let normalized = source.replace("\r\n", "\n").replace('\r', "\n");
    if normalized.chars().count() > 16 * 1024 * 1024 {
        return None;
    }
    let mut parser = Parser {
        text: normalized.chars().collect(),
        pos: 0,
        elements: Vec::new(),
        scopes: vec![vec![("xml".into(), XML_NAMESPACE.into()), ("xmlns".into(), "http://www.w3.org/2000/xmlns/".into())]],
    };
    parser.document()?;
    Some(parser.elements)
}

fn is_xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r') || (c >= ' ' && c != '\u{FFFE}' && c != '\u{FFFF}')
}

fn is_name_start(c: char) -> bool {
    c == '_' || c == ':' || c.is_alphabetic()
}

fn is_name_char(c: char) -> bool {
    is_name_start(c) || c == '-' || c == '.' || c.is_alphanumeric() || c == '\u{B7}'
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.text.get(self.pos).copied()
    }

    fn starts_with(&self, literal: &str) -> bool {
        literal.chars().enumerate().all(|(offset, c)| self.text.get(self.pos + offset) == Some(&c))
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(' ' | '\t' | '\n')) {
            self.pos += 1;
        }
    }

    fn document(&mut self) -> Option<()> {
        let mut first = true;
        // Prolog.
        loop {
            self.skip_whitespace();
            if self.starts_with("<?") {
                self.processing_instruction(first)?;
            } else if self.starts_with("<!--") {
                self.comment()?;
            } else if self.starts_with("<!") {
                return None; // DOCTYPE is prohibited, anything else is malformed.
            } else if self.starts_with("<") {
                break;
            } else {
                return None;
            }
            first = false;
        }
        self.element(None, 0)?;
        // Misc after the root.
        loop {
            self.skip_whitespace();
            if self.pos >= self.text.len() {
                return Some(());
            }
            if self.starts_with("<?") {
                self.processing_instruction(false)?;
            } else if self.starts_with("<!--") {
                self.comment()?;
            } else {
                return None;
            }
        }
    }

    fn processing_instruction(&mut self, at_start: bool) -> Option<()> {
        self.pos += 2;
        let target = self.name()?;
        if target.eq_ignore_ascii_case("xml") && (!at_start || self.pos != 5 || target != "xml") {
            return None;
        }
        loop {
            if self.starts_with("?>") {
                self.pos += 2;
                return Some(());
            }
            let c = self.peek()?;
            if !is_xml_char(c) {
                return None;
            }
            self.pos += 1;
        }
    }

    fn comment(&mut self) -> Option<()> {
        self.pos += 4;
        loop {
            if self.starts_with("--") {
                if self.starts_with("-->") {
                    self.pos += 3;
                    return Some(());
                }
                return None;
            }
            let c = self.peek()?;
            if !is_xml_char(c) {
                return None;
            }
            self.pos += 1;
        }
    }

    fn name(&mut self) -> Option<String> {
        let start = self.pos;
        match self.peek() {
            Some(c) if is_name_start(c) => self.pos += 1,
            _ => return None,
        }
        while matches!(self.peek(), Some(c) if is_name_char(c)) {
            self.pos += 1;
        }
        Some(self.text[start..self.pos].iter().collect())
    }

    fn split_name(name: &str) -> Option<(Option<&str>, &str)> {
        match name.split_once(':') {
            None => Some((None, name)),
            Some((prefix, local)) => {
                if prefix.is_empty() || local.is_empty() || local.contains(':') {
                    None
                } else {
                    Some((Some(prefix), local))
                }
            }
        }
    }

    fn resolve(&self, prefix: &str) -> Option<String> {
        for scope in self.scopes.iter().rev() {
            if let Some((_, uri)) = scope.iter().rev().find(|(name, _)| name == prefix) {
                return Some(uri.clone());
            }
        }
        None
    }

    fn element(&mut self, parent: Option<usize>, depth: usize) -> Option<()> {
        // Deliberate limit (XmlReader has none): the parser recurses per level, and a
        // crafted packet must not overflow the stack.
        if depth >= MAXIMUM_DEPTH {
            return None;
        }
        self.pos += 1; // '<'
        let name = self.name()?;
        let mut raw_attributes: Vec<(String, String)> = Vec::new();
        let self_closing;
        loop {
            let had_space = matches!(self.peek(), Some(' ' | '\t' | '\n'));
            self.skip_whitespace();
            if self.starts_with("/>") {
                self.pos += 2;
                self_closing = true;
                break;
            }
            if self.starts_with(">") {
                self.pos += 1;
                self_closing = false;
                break;
            }
            if !had_space {
                return None;
            }
            let attribute_name = self.name()?;
            self.skip_whitespace();
            if self.peek() != Some('=') {
                return None;
            }
            self.pos += 1;
            self.skip_whitespace();
            let value = self.attribute_value()?;
            if raw_attributes.iter().any(|(existing, _)| *existing == attribute_name) {
                return None;
            }
            raw_attributes.push((attribute_name, value));
        }

        // Namespace declarations of this element.
        let mut scope = Vec::new();
        for (attribute_name, value) in &raw_attributes {
            if attribute_name == "xmlns" {
                scope.push((String::new(), value.clone()));
            } else if let Some(prefix) = attribute_name.strip_prefix("xmlns:") {
                if value.is_empty() || prefix == "xmlns" || (prefix == "xml" && value != XML_NAMESPACE) {
                    return None;
                }
                scope.push((prefix.to_string(), value.clone()));
            }
        }
        self.scopes.push(scope);

        let (prefix, local) = Self::split_name(&name)?;
        let namespace = match prefix {
            Some(prefix) => self.resolve(prefix)?,
            None => self.resolve("").unwrap_or_default(),
        };
        let mut attributes = Vec::new();
        for (attribute_name, value) in raw_attributes {
            let (prefix, attribute_local) = Self::split_name(&attribute_name)?;
            let is_declaration = attribute_name == "xmlns" || prefix == Some("xmlns");
            let attribute_namespace = match prefix {
                Some(prefix) => self.resolve(prefix)?,
                None => String::new(),
            };
            attributes.push(Attribute {
                namespace: attribute_namespace,
                local: attribute_local.to_string(),
                value,
                is_namespace_declaration: is_declaration,
            });
        }
        for (index, attribute) in attributes.iter().enumerate() {
            if !attribute.namespace.is_empty()
                && attributes[..index]
                    .iter()
                    .any(|other| other.namespace == attribute.namespace && other.local == attribute.local)
            {
                return None;
            }
        }

        let index = self.elements.len();
        self.elements.push(Element {
            namespace,
            local: local.to_string(),
            attributes,
            children: Vec::new(),
            parent,
            text: String::new(),
        });
        if let Some(parent) = parent {
            self.elements[parent].children.push(index);
        }

        if !self_closing {
            self.content(index, depth)?;
            // End tag.
            self.pos += 2; // "</"
            let end_name = self.name()?;
            if end_name != name {
                return None;
            }
            self.skip_whitespace();
            if self.peek() != Some('>') {
                return None;
            }
            self.pos += 1;
        }
        self.scopes.pop();
        Some(())
    }

    fn content(&mut self, index: usize, depth: usize) -> Option<()> {
        loop {
            if self.starts_with("</") {
                return Some(());
            }
            if self.starts_with("<!--") {
                self.comment()?;
            } else if self.starts_with("<![CDATA[") {
                self.pos += 9;
                loop {
                    if self.starts_with("]]>") {
                        self.pos += 3;
                        break;
                    }
                    let c = self.peek()?;
                    if !is_xml_char(c) {
                        return None;
                    }
                    self.elements[index].text.push(c);
                    self.pos += 1;
                }
            } else if self.starts_with("<?") {
                self.processing_instruction(false)?;
            } else if self.starts_with("<!") {
                return None;
            } else if self.starts_with("<") {
                self.element(Some(index), depth + 1)?;
            } else if self.starts_with("&") {
                let c = self.reference()?;
                self.elements[index].text.push_str(&c);
            } else {
                if self.starts_with("]]>") {
                    return None;
                }
                let c = self.peek()?;
                if !is_xml_char(c) {
                    return None;
                }
                self.elements[index].text.push(c);
                self.pos += 1;
            }
        }
    }

    fn attribute_value(&mut self) -> Option<String> {
        let quote = self.peek()?;
        if quote != '"' && quote != '\'' {
            return None;
        }
        self.pos += 1;
        let mut value = String::new();
        loop {
            let c = self.peek()?;
            if c == quote {
                self.pos += 1;
                return Some(value);
            }
            match c {
                '<' => return None,
                '&' => value.push_str(&self.reference()?),
                '\t' | '\n' => {
                    value.push(' ');
                    self.pos += 1;
                }
                _ => {
                    if !is_xml_char(c) {
                        return None;
                    }
                    value.push(c);
                    self.pos += 1;
                }
            }
        }
    }

    fn reference(&mut self) -> Option<String> {
        self.pos += 1; // '&'
        let start = self.pos;
        while self.peek()? != ';' {
            self.pos += 1;
            if self.pos - start > 32 {
                return None;
            }
        }
        let body: String = self.text[start..self.pos].iter().collect();
        self.pos += 1;
        let resolved = match body.as_str() {
            "lt" => '<',
            "gt" => '>',
            "amp" => '&',
            "quot" => '"',
            "apos" => '\'',
            _ => {
                let code = if let Some(hex) = body.strip_prefix("#x") {
                    u32::from_str_radix(hex, 16).ok()?
                } else {
                    body.strip_prefix('#')?.parse::<u32>().ok()?
                };
                let c = char::from_u32(code)?;
                if !is_xml_char(c) {
                    return None;
                }
                c
            }
        };
        Some(resolved.to_string())
    }
}
