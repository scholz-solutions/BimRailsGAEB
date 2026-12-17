//! What the generated models need from XML: reading a parsed document into
//! them and writing them as Canonical XML 2.0.
//!
//! Text is read as Canonical XML 2.0 with its default parameters writes it:
//! comments are dropped and text nodes are trimmed, unless `xml:space` is
//! `preserve`. An element whose content does not fit its XSD type is kept as
//! [`Xml`] and written back unchanged.

use std::borrow::Cow;
use std::fmt::Write as _;
use std::ops::Range;

use roxmltree::Node;

use crate::generated::schemas::Xsd;
use crate::model::Kept;
use crate::shape::{self, Attribute, Shape, Slot};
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
pub(crate) struct Unfit {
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

/// What is said of an element whose child elements its XSD does not allow.
pub(crate) const UNFIT_CHILDREN: &str =
    "child elements are missing, too many or in the wrong order";

/// Reads elements into the central model as one XSD shapes them.
pub(crate) struct Reader {
    schema: Xsd,
    open: Vec<Option<(String, bool)>>,
    // The fields of the child elements read so far, of every open element.
    fields: Vec<u32>,
    /// The parts that do not fit, in document order.
    pub(crate) unfit: Vec<Unfit>,
    /// `xsi` attributes of the root element.
    pub(crate) root_xsi: Vec<(String, String)>,
}

/// The child elements of a type that holds elements.
pub(crate) fn elements<'a, 'input>(
    node: Node<'a, 'input>,
    shape: &Shape,
) -> impl Iterator<Item = Node<'a, 'input>> {
    let holds = matches!(shape.content, shape::Content::Elements(_));
    node.children()
        .filter(move |child| holds && child.is_element())
}

impl Reader {
    pub(crate) fn new(schema: Xsd) -> Self {
        Self {
            schema,
            open: Vec::new(),
            fields: Vec::new(),
            unfit: Vec::new(),
            root_xsi: Vec::new(),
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

    /// Start reading the content: note content the type does not hold. The
    /// result marks where the fields of the child elements begin.
    pub(crate) fn begin(&mut self, node: Node<'_, '_>, shape: &Shape) -> usize {
        match shape.content {
            shape::Content::Empty => {
                let _ = self.content(node);
            }
            shape::Content::Text => {}
            shape::Content::Elements(_) => {
                let text = |c: Node<'_, '_>| {
                    c.is_text() && !trimmed(c.text().unwrap_or_default(), false).is_empty()
                };
                if node.children().any(text) {
                    self.fail("text where the XSD allows only elements".to_owned());
                }
            }
        }
        self.fields.len()
    }

    /// The place the type has for a child element; an element it has no
    /// place for is noted.
    pub(crate) fn slot(&mut self, child: Node<'_, '_>, shape: &Shape) -> Option<&'static Slot> {
        let tag = child.tag_name();
        let found = tag.namespace().and_then(|namespace| {
            let foreign = Some(namespace).filter(|ns| *ns != self.schema.namespace());
            shape.element(foreign, tag.name())
        });
        match found {
            Some(slot) => self.fields.push(slot.field),
            None => self.unexpected(child),
        }
        found
    }

    /// Add a value to a field that the central model holds several times;
    /// this XSD may allow it once.
    pub(crate) fn put<T>(&mut self, field: &mut Vec<T>, value: Option<T>, slot: &Slot) {
        if !slot.many && !field.is_empty() {
            self.repeated(slot.name);
            if value.is_some() {
                field.clear();
            }
        }
        field.extend(value);
    }

    fn repeated(&mut self, name: &str) {
        self.fail(format!(
            "element {name} occurs more often than the XSD allows"
        ));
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
            self.repeated(name);
        }
        if value.is_some() {
            *field = value;
        }
    }

    /// Finish an element: check the order and number of its children against
    /// the XSD and keep it as written if anything did not fit. `mark` is
    /// what [`Self::begin`] returned.
    pub(crate) fn close(
        &mut self,
        node: Node<'_, '_>,
        shape: &Shape,
        mark: usize,
    ) -> Option<Box<Kept>> {
        let fields = self.fields.get(mark..).unwrap_or_default();
        let fits = shape.fits(fields);
        self.fields.truncate(mark);
        if !fits {
            self.fail(UNFIT_CHILDREN.to_owned());
        }
        let (message, error) = self.open.pop().flatten()?;
        self.unfit.push(Unfit {
            path: path(node),
            message,
            error,
        });
        Some(Box::new(Kept {
            schema: self.schema,
            xml: Xml::of(node),
        }))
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

    /// Read a child element of text into a field that occurs at most once.
    pub(crate) fn text_into(
        &mut self,
        node: Node<'_, '_>,
        field: &mut Option<String>,
        slot: &Slot,
    ) {
        let value = self.text(node);
        self.set(field, value, slot.name);
    }

    /// Read a child element of a decimal into a field that occurs at most once.
    pub(crate) fn decimal_into(
        &mut self,
        node: Node<'_, '_>,
        field: &mut Option<Decimal>,
        slot: &Slot,
    ) {
        let value = self.text_decimal(node);
        self.set(field, value, slot.name);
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

/// What a writer notes of the document it writes, so that the document
/// need not be read to know where its elements are.
pub(crate) struct Record {
    /// The elements written, each with where it starts and ends.
    pub(crate) index: crate::locations::Builder<'static>,
    /// The elements with nothing but text that were asked for.
    pub(crate) leaves: Vec<Leaf>,
    // Which elements with nothing but text to note, by the names of the
    // element around them and their own.
    wanted: fn(&str, &str) -> bool,
    open: Vec<Frame>,
    /// Whether the notes do not say what a reader of the text finds: it
    /// holds content that no XSD type wrote, text that a reader trims or
    /// refuses, or elements nested deeper than a reader follows.
    pub(crate) must_read: bool,
}

/// An element with nothing but text, as it was written.
pub(crate) struct Leaf {
    /// Where its start tag begins.
    pub(crate) start: usize,
    /// The name of the element around it.
    pub(crate) parent: &'static str,
    pub(crate) name: &'static str,
    /// Where its text is in the document.
    pub(crate) text: Range<usize>,
}

// An element whose end tag is not written yet.
struct Frame {
    name: &'static str,
    start: usize,
    // Where its content starts.
    content: usize,
    leaf: bool,
}

impl Record {
    /// A record that notes the elements with nothing but text that `wanted`
    /// names by the element around them and their own name.
    pub(crate) fn new(wanted: fn(&str, &str) -> bool) -> Box<Self> {
        Box::new(Self {
            index: crate::locations::Builder::default(),
            leaves: Vec::new(),
            wanted,
            open: Vec::new(),
            must_read: false,
        })
    }

    fn close(&mut self, text_end: usize, end: usize) {
        self.index.close(end);
        let Some(closed) = self.open.pop() else {
            return;
        };
        let Some(parent) = self.open.last() else {
            return;
        };
        if closed.leaf && (self.wanted)(parent.name, closed.name) {
            self.leaves.push(Leaf {
                start: closed.start,
                parent: parent.name,
                name: closed.name,
                text: closed.content..text_end,
            });
        }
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
    // The start tag that is still open: its attributes follow it.
    open: bool,
    // The name of the open element, unless it is of the XSD's namespace.
    foreign: Option<Name>,
    // The attributes of the open element; their text is in `scratch`.
    attributes: Vec<Pending>,
    scratch: String,
    // Where the open start tag begins, and its name.
    opened: (usize, &'static str),
    record: Option<Box<Record>>,
}

// An attribute of the open start tag, as ranges of `Writer::scratch`.
struct Pending {
    namespace: Option<Range<usize>>,
    prefix: Option<Range<usize>>,
    local: Range<usize>,
    value: Range<usize>,
}

// A character that XML 1.0 §2.2 does not allow in a document.
const fn forbidden(c: char) -> bool {
    matches!(
        c,
        '\0'..='\u{8}' | '\u{B}' | '\u{C}' | '\u{E}'..='\u{1F}' | '\u{FFFE}' | '\u{FFFF}'
    )
}

// Returns whether a reader takes the text as it is given here: XML allows
// every character of it.
fn escape_text(out: &mut String, value: &str) -> bool {
    let mut allowed = true;
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' => out.push_str("&#xD;"),
            c => {
                allowed &= !forbidden(c);
                out.push(c);
            }
        }
    }
    allowed
}

// Returns whether XML allows every character of the value.
pub(crate) fn escape_attribute(out: &mut String, value: &str) -> bool {
    let mut allowed = true;
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&#x9;"),
            '\n' => out.push_str("&#xA;"),
            '\r' => out.push_str("&#xD;"),
            c => {
                allowed &= !forbidden(c);
                out.push(c);
            }
        }
    }
    allowed
}

// Whether a reader trims the text: it begins or ends with white space.
fn trimmable(value: &str) -> bool {
    let space = |c: Option<&u8>| c.is_some_and(|c| matches!(c, b' ' | b'\t' | b'\r' | b'\n'));
    space(value.as_bytes().first()) || space(value.as_bytes().last())
}

impl Writer {
    pub(crate) fn new(namespace: &str, prefix: Option<&str>) -> Self {
        Self {
            after: String::new(),
            out: String::new(),
            namespace: namespace.to_owned(),
            prefix: prefix.map(str::to_owned),
            scopes: Vec::new(),
            open: false,
            foreign: None,
            attributes: Vec::new(),
            scratch: String::new(),
            opened: (0, ""),
            record: None,
        }
    }

    /// Note the document while it is written.
    pub(crate) fn recording(mut self, record: Box<Record>) -> Self {
        self.record = Some(record);
        self
    }

    /// The document and what was noted of it.
    pub(crate) fn finish_recorded(mut self) -> (String, Option<Box<Record>>) {
        let record = self.record.take();
        (self.finish(), record)
    }

    /// The element that starts at `start` and has just ended, as a reader
    /// of the document keeps an element that does not fit its XSD.
    pub(crate) fn kept(&self, start: usize) -> Option<Xml> {
        let element = self.out.get(start..)?;
        // The element alone lacks the namespaces declared around it.
        let mut text = String::with_capacity(element.len().saturating_add(64));
        text.push_str("<x");
        let mut bound: Vec<&str> = Vec::new();
        for (prefix, uri) in self.scopes.iter().rev().flatten() {
            if bound.contains(&prefix.as_str()) {
                continue;
            }
            bound.push(prefix);
            if prefix.is_empty() {
                text.push_str(" xmlns=\"");
            } else {
                let _ = write!(text, " xmlns:{prefix}=\"");
            }
            escape_attribute(&mut text, uri);
            text.push('"');
        }
        text.push('>');
        text.push_str(element);
        text.push_str("</x>");
        let xml = roxmltree::Document::parse(&text).ok()?;
        xml.root_element().first_element_child().map(Xml::of)
    }

    // The document holds what the record cannot describe.
    fn read_instead(&mut self) {
        if let Some(record) = &mut self.record {
            record.must_read = true;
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

    /// Make room for a document of about this size.
    pub(crate) fn reserve(&mut self, bytes: usize) {
        self.out.reserve(bytes);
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

    // `prefix:local` of an element of the XSD's namespace.
    fn own(&mut self, local: &str) {
        if let Some(prefix) = &self.prefix {
            self.out.push_str(prefix);
            self.out.push(':');
        }
        self.out.push_str(local);
    }

    fn qualified(out: &mut String, name: &Name) {
        if let Some(prefix) = &name.prefix {
            out.push_str(prefix);
            out.push(':');
        }
        out.push_str(&name.local);
    }

    fn begin(&mut self) {
        self.scopes.push(Vec::new());
        self.open = true;
        self.attributes.clear();
        self.scratch.clear();
    }

    fn start_name(&mut self, name: &Name) {
        self.flush();
        self.read_instead();
        self.out.push('<');
        Self::qualified(&mut self.out, name);
        self.begin();
        self.foreign = Some(name.clone());
    }

    /// Open an element of the XSD's namespace. Attributes follow, sorted.
    /// Returns where the element starts in the document.
    pub(crate) fn start(&mut self, local: &'static str) -> usize {
        self.flush();
        let start = self.out.len();
        self.opened = (start, local);
        self.out.push('<');
        self.own(local);
        self.begin();
        start
    }

    // The value of an attribute without a namespace of the open start tag.
    fn pending(&self, local: &str) -> Option<&str> {
        let part = |range: &Range<usize>| self.scratch.get(range.clone());
        self.attributes
            .iter()
            .find(|a| a.namespace.is_none() && part(&a.local) == Some(local))
            .and_then(|a| part(&a.value))
    }

    // Note the element whose start tag is complete.
    fn note(&mut self, foreign: bool) {
        let Some(mut record) = self.record.take() else {
            return;
        };
        if !foreign {
            let (start, name) = self.opened;
            // K13: a reader follows no more than this many levels.
            record.must_read |= record.open.len() >= crate::translator::MAX_DEPTH;
            if let Some(parent) = record.open.last_mut() {
                parent.leaf = false;
            }
            record
                .index
                .open(start, None, name, |local| self.pending(local));
            record.open.push(Frame {
                name,
                start,
                content: self.out.len(),
                leaf: true,
            });
        }
        self.record = Some(record);
    }

    fn keep(&mut self, text: &str) -> Range<usize> {
        let start = self.scratch.len();
        self.scratch.push_str(text);
        start..self.scratch.len()
    }

    fn push(&mut self, namespace: Option<&str>, prefix: Option<&str>, local: &str, value: &str) {
        if !self.open {
            return;
        }
        let attribute = Pending {
            namespace: namespace.map(|n| self.keep(n)),
            prefix: prefix.map(|p| self.keep(p)),
            local: self.keep(local),
            value: self.keep(value),
        };
        self.attributes.push(attribute);
    }

    pub(crate) fn attribute(&mut self, local: &str, value: Option<&str>) {
        if let Some(value) = value {
            self.push(None, None, local, value);
        }
    }

    pub(crate) fn attribute_in(
        &mut self,
        namespace: &str,
        prefix: &str,
        local: &str,
        value: Option<&str>,
    ) {
        if let Some(value) = value {
            self.push(Some(namespace), Some(prefix), local, value);
        }
    }

    // The declaration a name needs: its prefix is not bound to its namespace.
    fn undeclared(&self, prefix: &str, uri: &str, declared: &[(String, String)]) -> bool {
        prefix != "xml"
            && self.bound(prefix).unwrap_or_default() != uri
            && !declared.iter().any(|(p, _)| p == prefix)
    }

    // C14N 2.0 §2.3: namespace declarations that the element and its
    // attributes use and that are not already in scope, sorted by prefix,
    // then the attributes sorted by namespace URI and local name.
    fn flush(&mut self) {
        if !self.open {
            return;
        }
        self.open = false;
        let foreign = self.foreign.take();
        let text = |range: &Option<Range<usize>>| {
            range
                .as_ref()
                .and_then(|r| self.scratch.get(r.clone()))
                .unwrap_or_default()
        };
        let (prefix, uri) = foreign.as_ref().map_or_else(
            || {
                (
                    self.prefix.as_deref().unwrap_or_default(),
                    self.namespace.as_str(),
                )
            },
            |name| {
                (
                    name.prefix.as_deref().unwrap_or_default(),
                    name.namespace.as_deref().unwrap_or_default(),
                )
            },
        );
        let mut declarations: Vec<(String, String)> = Vec::new();
        if self.undeclared(prefix, uri, &declarations) {
            declarations.push((prefix.to_owned(), uri.to_owned()));
        }
        for attribute in self.attributes.iter().filter(|a| a.namespace.is_some()) {
            let (prefix, uri) = (text(&attribute.prefix), text(&attribute.namespace));
            if self.undeclared(prefix, uri, &declarations) {
                declarations.push((prefix.to_owned(), uri.to_owned()));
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
        let mut allowed = true;
        let scratch = &self.scratch;
        let part = |range: &Range<usize>| scratch.get(range.clone()).unwrap_or_default();
        let key = |a: &Pending| (a.namespace.as_ref().map_or_default(part), part(&a.local));
        self.attributes.sort_by(|a, b| key(a).cmp(&key(b)));
        for attribute in &self.attributes {
            self.out.push(' ');
            if let Some(prefix) = &attribute.prefix {
                self.out.push_str(part(prefix));
                self.out.push(':');
            }
            self.out.push_str(part(&attribute.local));
            self.out.push_str("=\"");
            allowed &= escape_attribute(&mut self.out, part(&attribute.value));
            self.out.push('"');
        }
        self.out.push('>');
        if !allowed {
            self.read_instead();
        }
        self.note(foreign.is_some());
    }

    pub(crate) fn end(&mut self, local: &str) {
        self.flush();
        self.scopes.pop();
        let text_end = self.out.len();
        self.out.push_str("</");
        self.own(local);
        self.out.push('>');
        if let Some(record) = &mut self.record {
            record.close(text_end, self.out.len());
        }
    }

    fn end_name(&mut self, name: &Name) {
        self.flush();
        self.scopes.pop();
        self.out.push_str("</");
        Self::qualified(&mut self.out, name);
        self.out.push('>');
    }

    /// Character data of the open element.
    pub(crate) fn text(&mut self, value: &str) {
        self.flush();
        if !escape_text(&mut self.out, value) || trimmable(value) {
            self.read_instead();
        }
    }

    /// The attribute that holds a field, if the XSD has one for it.
    pub(crate) fn field(&mut self, shape: &Shape, field: u32, value: Option<&str>) {
        match shape.attribute_of(field) {
            Some(Attribute {
                name,
                namespace: Some(namespace),
                ..
            }) => self.attribute_in(namespace, "xml", name, value),
            Some(attribute) => self.attribute(attribute.name, value),
            None => {}
        }
    }

    /// A child element of any content: of its own name where the XSD names
    /// another namespace, under the XSD's name otherwise.
    pub(crate) fn any(&mut self, slot: &Slot, xml: &Xml) {
        if slot.namespace.is_some() {
            self.xml(xml);
        } else {
            self.xml_as(slot.name, xml);
        }
    }

    /// A child element with text only.
    /// Returns where the element starts in the document.
    pub(crate) fn text_element(&mut self, local: &'static str, value: &str) -> usize {
        let start = self.start(local);
        self.text(value);
        self.end(local);
        start
    }

    /// A child element with a decimal only. Returns where it starts.
    pub(crate) fn decimal_element(&mut self, local: &'static str, value: &Decimal) -> usize {
        self.text_element(local, value.lexical())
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

    /// An element kept as written.
    pub(crate) fn xml(&mut self, xml: &Xml) {
        self.start_name(&xml.name);
        self.xml_rest(xml);
        self.end_name(&xml.name);
    }

    /// An element of the XSD's namespace whose content is kept as written.
    pub(crate) fn xml_as(&mut self, local: &'static str, xml: &Xml) {
        self.read_instead();
        self.start(local);
        self.xml_rest(xml);
        self.end(local);
    }

    fn xml_rest(&mut self, xml: &Xml) {
        for (name, value) in &xml.attributes {
            self.push(
                name.namespace.as_deref(),
                name.prefix.as_deref(),
                &name.local,
                value,
            );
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
