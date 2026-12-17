//! What the generated models need from XML: reading a parsed document into
//! them and writing them as Canonical XML 2.0.
//!
//! Text is read as Canonical XML 2.0 with its default parameters writes it:
//! comments are dropped and text nodes are trimmed, unless `xml:space` is
//! `preserve`. An element whose content does not fit its XSD type is kept as
//! [`Xml`] and written back unchanged.

use std::borrow::Cow;
use std::fmt::Write as _;

use regex::Regex;
use roxmltree::Node;

use crate::{Decimal, Diagnostic};

const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";
const XSI_NAMESPACE: &str = "http://www.w3.org/2001/XMLSchema-instance";

/// Decode a file as XML 1.0 §4.3.3 requires of every processor: UTF-8, with
/// or without a byte order mark, or UTF-16 with one. An encoding declaration
/// must name the encoding found; any other encoding is rejected.
pub(crate) fn decode(bytes: &[u8]) -> Result<Cow<'_, str>, Diagnostic> {
    let (text, found) = match bytes {
        [0xFE, 0xFF, rest @ ..] => (utf16(rest, u16::from_be_bytes)?, "UTF-16"),
        [0xFF, 0xFE, rest @ ..] => (utf16(rest, u16::from_le_bytes)?, "UTF-16"),
        _ => {
            let rest = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
            let text = std::str::from_utf8(rest).map_err(|e| {
                let valid = rest.get(..e.valid_up_to()).unwrap_or_default();
                not_encoded(&String::from_utf8_lossy(valid), &e.to_string())
            })?;
            (Cow::Borrowed(text), "UTF-8")
        }
    };
    match declared_encoding(&text) {
        Some(name) if !name.eq_ignore_ascii_case(found) => Err(not_encoded(
            "",
            &format!("the XML declaration names {name}, but the file is {found}"),
        )),
        _ => Ok(text),
    }
}

fn utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> Result<Cow<'static, str>, Diagnostic> {
    let (pairs, odd) = bytes.as_chunks::<2>();
    let mut text = String::with_capacity(bytes.len() / 2);
    for c in char::decode_utf16(pairs.iter().map(|&pair| unit(pair))) {
        match c {
            Ok(c) => text.push(c),
            Err(e) => return Err(not_encoded(&text, &e.to_string())),
        }
    }
    if odd.is_empty() {
        Ok(Cow::Owned(text))
    } else {
        Err(not_encoded(&text, "UTF-16 ends in half a code unit"))
    }
}

// Not a GAEB problem: the position follows the text decoded before the fault.
fn not_encoded(before: &str, message: &str) -> Diagnostic {
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let line = count(before.split('\n').count());
    let column = count(
        before
            .rsplit('\n')
            .next()
            .unwrap_or_default()
            .chars()
            .count(),
    );
    Diagnostic::new(
        "xml.encoding",
        format!("not well-formed XML, not a GAEB error: {message}"),
        line,
        column.saturating_add(1),
    )
}

// The encoding pseudo-attribute of the XML declaration (XML 1.0 [23], [80]).
fn declared_encoding(text: &str) -> Option<&str> {
    let declaration = text
        .strip_prefix("<?xml")
        .filter(|rest| rest.starts_with([' ', '\t', '\r', '\n']))?
        .split_once("?>")?
        .0;
    let rest = declaration.split_once("encoding")?.1;
    let rest = rest
        .trim_start_matches([' ', '\t', '\r', '\n'])
        .strip_prefix('=')?;
    let rest = rest.trim_start_matches([' ', '\t', '\r', '\n']);
    let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    rest.get(1..)?.split(quote).next()
}

/// An element kept as written, because its XSD type does not describe it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Xml {
    pub(crate) name: Name,
    pub(crate) attributes: Vec<(Name, String)>,
    pub(crate) content: Vec<Content>,
}

/// A namespace-qualified name and the prefix it was written with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Name {
    pub(crate) namespace: Option<String>,
    pub(crate) prefix: Option<String>,
    pub(crate) local: String,
}

/// A child of a kept element.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Content {
    Element(Xml),
    Text(String),
    Instruction(String, Option<String>),
}

fn name_of(node: Node<'_, '_>, namespace: Option<&str>, local: &str) -> Name {
    Name {
        namespace: namespace.map(str::to_owned),
        prefix: namespace
            .and_then(|uri| node.lookup_prefix(uri))
            .map(str::to_owned),
        local: local.to_owned(),
    }
}

/// Whether text keeps its surrounding whitespace (XML 1.0 §2.10).
fn preserves(node: Node<'_, '_>) -> bool {
    node.ancestors()
        .find_map(|n| n.attribute((XML_NAMESPACE, "space")))
        .is_some_and(|v| v == "preserve")
}

fn trimmed(text: &str, preserve: bool) -> &str {
    if preserve {
        text
    } else {
        text.trim_matches([' ', '\t', '\r', '\n'])
    }
}

impl Xml {
    /// Copy an element as Canonical XML 2.0 reads it.
    pub(crate) fn of(node: Node<'_, '_>) -> Self {
        let tag = node.tag_name();
        let preserve = preserves(node);
        let content = node
            .children()
            .filter_map(|c| {
                if c.is_element() {
                    Some(Content::Element(Self::of(c)))
                } else if let Some(pi) = c.pi() {
                    Some(Content::Instruction(
                        pi.target.to_owned(),
                        pi.value.map(str::to_owned),
                    ))
                } else if c.is_text() {
                    let text = trimmed(c.text().unwrap_or_default(), preserve);
                    (!text.is_empty()).then(|| Content::Text(text.to_owned()))
                } else {
                    None
                }
            })
            .collect();
        Self {
            name: name_of(node, tag.namespace(), tag.name()),
            attributes: node
                .attributes()
                .map(|a| (name_of(node, a.namespace(), a.name()), a.value().to_owned()))
                .collect(),
            content,
        }
    }
}

/// A part of a file that does not fit its XSD.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unfit {
    /// Where it is, such as `/GAEB/Award/BoQ/BoQBody/Itemlist/Item[3]`.
    pub path: String,
    /// What does not fit.
    pub message: String,
    /// Whether GAEB forbids it, rather than only the XSD lacking it.
    pub error: bool,
}

/// GAEB has no polymorphic types: no abstract types, no substitution groups,
/// and every derived type is named where it is used. A type substitution with
/// `xsi:type` is therefore not part of a GAEB document.
const NO_TYPE_SUBSTITUTION: &str = "GAEB has no polymorphic types, so xsi:type is not allowed";

fn substitutes_type(node: Node<'_, '_>) -> bool {
    node.attribute((XSI_NAMESPACE, "type")).is_some()
}

/// The path of an element: names from the root, with the position among
/// equally named siblings where there is more than one.
pub(crate) fn path(node: Node<'_, '_>) -> String {
    let mut steps: Vec<String> = node
        .ancestors()
        .filter(Node::is_element)
        .map(|n| {
            let name = n.tag_name().name();
            let same = |s: &Node<'_, '_>| s.is_element() && s.tag_name() == n.tag_name();
            let before = n.prev_siblings().skip(1).filter(same).count();
            let after = n.next_siblings().skip(1).filter(same).count();
            if before == 0 && after == 0 {
                name.to_owned()
            } else {
                format!("{name}[{}]", before.saturating_add(1))
            }
        })
        .collect();
    steps.reverse();
    let mut out = String::new();
    for step in steps {
        out.push('/');
        out.push_str(&step);
    }
    out
}

/// Reads elements into the generated types of one XSD.
pub(crate) struct Reader {
    namespace: String,
    open: Vec<Option<(String, bool)>>,
    /// The parts that do not fit, in document order.
    pub(crate) unfit: Vec<Unfit>,
    /// `xsi` attributes of the root element.
    pub(crate) root_xsi: Vec<(String, String)>,
}

impl Reader {
    pub(crate) fn new(namespace: &str) -> Self {
        Self {
            namespace: namespace.to_owned(),
            open: Vec::new(),
            unfit: Vec::new(),
            root_xsi: Vec::new(),
        }
    }

    /// The name a generated `match` compares: the local name in the XSD's own
    /// namespace and `{namespace}local` otherwise.
    pub(crate) fn key<'a>(&self, node: Node<'a, '_>) -> Cow<'a, str> {
        let tag = node.tag_name();
        match tag.namespace() {
            Some(ns) if ns == self.namespace => Cow::Borrowed(tag.name()),
            Some(ns) => Cow::Owned(format!("{{{ns}}}{}", tag.name())),
            None => Cow::Owned(format!("{{}}{}", tag.name())),
        }
    }

    fn fail(&mut self, message: String) {
        if let Some(slot @ None) = self.open.last_mut() {
            *slot = Some((message, false));
        }
    }

    // An error replaces a message about the XSD: it is the reason to report.
    fn forbid(&mut self, message: &str) {
        if let Some(slot) = self.open.last_mut()
            && !slot.as_ref().is_some_and(|(_, error)| *error)
        {
            *slot = Some((message.to_owned(), true));
        }
    }

    /// Start reading an element of a complex type.
    pub(crate) fn open(&mut self, node: Node<'_, '_>) {
        self.open.push(None);
        if substitutes_type(node) {
            self.forbid(NO_TYPE_SUBSTITUTION);
        }
        for child in node.children() {
            if let Some(pi) = child.pi() {
                self.fail(format!("processing instruction <?{}?>", pi.target));
            }
        }
    }

    /// The element children of a complex type without text content.
    pub(crate) fn children<'a, 'input>(&mut self, node: Node<'a, 'input>) -> Vec<Node<'a, 'input>> {
        if node
            .children()
            .any(|c| c.is_text() && !trimmed(c.text().unwrap_or_default(), false).is_empty())
        {
            self.fail("text where the XSD allows only elements".to_owned());
        }
        node.children().filter(Node::is_element).collect()
    }

    /// An attribute or child element that the XSD type does not have.
    pub(crate) fn unexpected_attribute(
        &mut self,
        node: Node<'_, '_>,
        name: &str,
        ns: Option<&str>,
        value: &str,
    ) {
        let location = matches!(name, "schemaLocation" | "noNamespaceSchemaLocation");
        if ns == Some(XSI_NAMESPACE) && location && node.parent().is_some_and(|p| p.is_root()) {
            self.root_xsi.push((name.to_owned(), value.to_owned()));
        } else if ns == Some(XSI_NAMESPACE) && name == "type" {
            // Reported by `open`.
        } else {
            self.fail(format!("attribute {name} is not in the XSD"));
        }
    }

    pub(crate) fn unexpected(&mut self, child: Node<'_, '_>) {
        self.fail(format!(
            "element {} is not in the XSD here",
            child.tag_name().name()
        ));
    }

    /// Set a field that occurs at most once.
    pub(crate) fn set<T>(&mut self, field: &mut Option<T>, value: Option<T>, name: &str) {
        if field.is_some() {
            self.fail(format!(
                "element {name} occurs more often than the XSD allows"
            ));
        }
        if value.is_some() {
            *field = value;
        }
    }

    /// Finish an element: check the order and number of its children against
    /// the XSD and keep it as written if anything did not fit.
    pub(crate) fn close(&mut self, node: Node<'_, '_>, grammar: &Regex) -> Option<Xml> {
        let mut tokens = String::new();
        for child in node.children().filter(Node::is_element) {
            tokens.push_str(&self.key(child));
            tokens.push(' ');
        }
        if !grammar.is_match(&tokens) {
            self.fail("child elements are missing, too many or in the wrong order".to_owned());
        }
        self.close_simple(node)
    }

    /// Finish an element without child elements.
    pub(crate) fn close_simple(&mut self, node: Node<'_, '_>) -> Option<Xml> {
        let (message, error) = self.open.pop().flatten()?;
        self.unfit.push(Unfit {
            path: path(node),
            message,
            error,
        });
        Some(Xml::of(node))
    }

    /// The text of an element with simple content.
    pub(crate) fn content(&mut self, node: Node<'_, '_>) -> String {
        if node.children().any(|c| c.is_element()) {
            self.fail("child elements where the XSD allows only text".to_owned());
        }
        let preserve = preserves(node);
        node.children()
            .filter(Node::is_text)
            .map(|c| trimmed(c.text().unwrap_or_default(), preserve))
            .collect()
    }

    /// The value of an element with simple content as a decimal.
    pub(crate) fn content_decimal(&mut self, node: Node<'_, '_>) -> Option<Decimal> {
        let text = self.content(node);
        self.decimal(&text)
    }

    pub(crate) fn decimal(&mut self, text: &str) -> Option<Decimal> {
        let value = Decimal::parse(text);
        if value.is_none() {
            self.fail(format!("{text:?} is not a decimal"));
        }
        value
    }

    /// A child element whose XSD type is simple text.
    pub(crate) fn text(&mut self, node: Node<'_, '_>) -> Option<String> {
        if substitutes_type(node) {
            self.forbid(NO_TYPE_SUBSTITUTION);
            return None;
        }
        if node.attributes().len() > 0 || node.children().any(|c| c.pi().is_some()) {
            self.fail(format!(
                "element {} has more than text",
                node.tag_name().name()
            ));
            return None;
        }
        self.open.push(None);
        let text = self.content(node);
        let failed = self.open.pop().flatten();
        if let Some((message, _)) = failed {
            self.fail(message);
            return None;
        }
        Some(text)
    }

    /// A child element whose XSD type is a simple decimal.
    pub(crate) fn text_decimal(&mut self, node: Node<'_, '_>) -> Option<Decimal> {
        let text = self.text(node)?;
        self.decimal(&text)
    }
}

/// Writes the generated models as Canonical XML 2.0.
/// The processing instructions before and after the document element. No
/// XSD describes them; they are content, so they are kept and written.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Outside {
    before: Vec<(String, Option<String>)>,
    after: Vec<(String, Option<String>)>,
}

impl Outside {
    pub(crate) fn of(root: Node<'_, '_>) -> Self {
        let mut outside = Self::default();
        let mut seen = false;
        for node in root.document().root().children() {
            if node == root {
                seen = true;
            } else if let Some(pi) = node.pi() {
                let list = if seen {
                    &mut outside.after
                } else {
                    &mut outside.before
                };
                list.push((pi.target.to_owned(), pi.value.map(str::to_owned)));
            }
        }
        outside
    }

    /// The targets of the instructions, in document order.
    pub(crate) fn targets(&self) -> impl Iterator<Item = &str> {
        self.before
            .iter()
            .chain(&self.after)
            .map(|(target, _)| target.as_str())
    }
}

pub(crate) struct Writer {
    // What follows the document element.
    after: String,
    out: String,
    namespace: String,
    prefix: Option<String>,
    // Namespace bindings in scope on output, one frame per open element.
    scopes: Vec<Vec<(String, String)>>,
    pending: Option<Vec<(Name, String)>>,
}

fn escape_text(out: &mut String, value: &str) {
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' => out.push_str("&#xD;"),
            c => out.push(c),
        }
    }
}

pub(crate) fn escape_attribute(out: &mut String, value: &str) {
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&#x9;"),
            '\n' => out.push_str("&#xA;"),
            '\r' => out.push_str("&#xD;"),
            c => out.push(c),
        }
    }
}

impl Writer {
    pub(crate) fn new(namespace: &str, prefix: Option<&str>) -> Self {
        Self {
            after: String::new(),
            out: String::new(),
            namespace: namespace.to_owned(),
            prefix: prefix.map(str::to_owned),
            scopes: Vec::new(),
            pending: None,
        }
    }

    /// A writer of a document with the instructions around its element.
    /// Canonical XML puts a line feed between them and the element.
    pub(crate) fn around(namespace: &str, prefix: Option<&str>, outside: &Outside) -> Self {
        let mut w = Self::new(namespace, prefix);
        for (target, data) in &outside.before {
            w.instruction(target, data.as_deref());
            w.out.push('\n');
        }
        let mut after = Self::new(namespace, prefix);
        for (target, data) in &outside.after {
            after.out.push('\n');
            after.instruction(target, data.as_deref());
        }
        w.after = after.out;
        w
    }

    pub(crate) fn finish(mut self) -> String {
        self.out.push_str(&self.after);
        self.out
    }

    fn bound(&self, prefix: &str) -> Option<&str> {
        self.scopes
            .iter()
            .rev()
            .flatten()
            .find(|(p, _)| p == prefix)
            .map(|(_, uri)| uri.as_str())
    }

    fn own(&self, local: &str) -> Name {
        Name {
            namespace: Some(self.namespace.clone()),
            prefix: self.prefix.clone(),
            local: local.to_owned(),
        }
    }

    fn qualified(name: &Name) -> Cow<'_, str> {
        match &name.prefix {
            Some(p) => Cow::Owned(format!("{p}:{}", name.local)),
            None => Cow::Borrowed(&name.local),
        }
    }

    fn start_name(&mut self, name: &Name) {
        self.flush();
        self.out.push('<');
        self.out.push_str(&Self::qualified(name));
        self.scopes.push(Vec::new());
        self.pending = Some(vec![(name.clone(), String::new())]);
    }

    /// Open an element of the XSD's namespace. Attributes follow, sorted.
    pub(crate) fn start(&mut self, local: &str) {
        let name = self.own(local);
        self.start_name(&name);
    }

    pub(crate) fn attribute(&mut self, local: &str, value: Option<&str>) {
        if let (Some(value), Some(pending)) = (value, self.pending.as_mut()) {
            pending.push((
                Name {
                    namespace: None,
                    prefix: None,
                    local: local.to_owned(),
                },
                value.to_owned(),
            ));
        }
    }

    pub(crate) fn attribute_in(
        &mut self,
        namespace: &str,
        prefix: &str,
        local: &str,
        value: Option<&str>,
    ) {
        if let (Some(value), Some(pending)) = (value, self.pending.as_mut()) {
            pending.push((
                Name {
                    namespace: Some(namespace.to_owned()),
                    prefix: Some(prefix.to_owned()),
                    local: local.to_owned(),
                },
                value.to_owned(),
            ));
        }
    }

    pub(crate) fn decimal_attribute(&mut self, local: &str, value: Option<&Decimal>) {
        self.attribute(local, value.map(Decimal::lexical));
    }

    // C14N 2.0 §2.3: namespace declarations that the element and its
    // attributes use and that are not already in scope, sorted by prefix,
    // then the attributes sorted by namespace URI and local name.
    fn flush(&mut self) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        let mut declarations: Vec<(String, String)> = Vec::new();
        for (i, (name, _)) in pending.iter().enumerate() {
            let element = i == 0;
            let prefix = name.prefix.clone().unwrap_or_default();
            if prefix == "xml" || (!element && name.namespace.is_none()) {
                continue;
            }
            let uri = name.namespace.clone().unwrap_or_default();
            let current = self.bound(&prefix).unwrap_or_default();
            if current != uri && !declarations.iter().any(|(p, _)| *p == prefix) {
                declarations.push((prefix, uri));
            }
        }
        declarations.sort();
        for (prefix, uri) in &declarations {
            if prefix.is_empty() {
                self.out.push_str(" xmlns=\"");
            } else {
                let _ = write!(self.out, " xmlns:{prefix}=\"");
            }
            escape_attribute(&mut self.out, uri);
            self.out.push('"');
        }
        if let Some(frame) = self.scopes.last_mut() {
            frame.extend(declarations);
        }
        let mut attributes: Vec<&(Name, String)> = pending.iter().skip(1).collect();
        attributes.sort_by(|(a, _), (b, _)| {
            (a.namespace.as_deref().unwrap_or_default(), &a.local)
                .cmp(&(b.namespace.as_deref().unwrap_or_default(), &b.local))
        });
        for (name, value) in attributes {
            self.out.push(' ');
            self.out.push_str(&Self::qualified(name));
            self.out.push_str("=\"");
            escape_attribute(&mut self.out, value);
            self.out.push('"');
        }
        self.out.push('>');
    }

    pub(crate) fn end(&mut self, local: &str) {
        let name = self.own(local);
        self.end_name(&name);
    }

    fn end_name(&mut self, name: &Name) {
        self.flush();
        self.scopes.pop();
        self.out.push_str("</");
        self.out.push_str(&Self::qualified(name));
        self.out.push('>');
    }

    /// Character data of the open element.
    pub(crate) fn text(&mut self, value: &str) {
        self.flush();
        escape_text(&mut self.out, value);
    }

    /// A child element with text only.
    pub(crate) fn text_element(&mut self, local: &str, value: &str) {
        self.start(local);
        self.text(value);
        self.end(local);
    }

    pub(crate) fn decimal_element(&mut self, local: &str, value: &Decimal) {
        self.text_element(local, value.lexical());
    }

    /// A processing instruction outside the root element: C14N 2.0 puts a
    /// line break between it and the root.
    pub(crate) fn instruction(&mut self, target: &str, data: Option<&str>) {
        self.flush();
        self.out.push_str("<?");
        self.out.push_str(target);
        if let Some(data) = data {
            self.out.push(' ');
            self.out.push_str(data);
        }
        self.out.push_str("?>");
    }

    pub(crate) fn line_break(&mut self) {
        self.out.push('\n');
    }

    /// An element kept as written.
    pub(crate) fn xml(&mut self, xml: &Xml) {
        self.start_name(&xml.name);
        self.xml_rest(xml);
        self.end_name(&xml.name);
    }

    /// An element of the XSD's namespace whose content is kept as written.
    pub(crate) fn xml_as(&mut self, local: &str, xml: &Xml) {
        self.start(local);
        self.xml_rest(xml);
        self.end(local);
    }

    fn xml_rest(&mut self, xml: &Xml) {
        if let Some(pending) = self.pending.as_mut() {
            pending.extend(xml.attributes.iter().cloned());
        }
        for content in &xml.content {
            match content {
                Content::Element(e) => self.xml(e),
                Content::Text(t) => self.text(t),
                Content::Instruction(target, data) => self.instruction(target, data.as_deref()),
            }
        }
    }
}
