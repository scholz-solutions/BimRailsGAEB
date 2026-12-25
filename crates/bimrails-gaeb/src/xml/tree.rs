//! XML as a tree of elements: parsing it, and writing it as Canonical XML 1.0.

use std::borrow::Cow;
use std::error::Error as _;

use quick_xml::encoding::{self, DetectedEncoding, detect_encoding};
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesRef, BytesStart, Event};

use crate::Error;

/// How deep elements may be nested. Real files stay far below this. The limit
/// turns a broken file into an error instead of a stack overflow.
const MAX_DEPTH: usize = 64;

/// Whether XML allows the character at all, even escaped.
pub(crate) fn is_xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | ' '..='\u{fffd}' | '\u{10000}'..)
}

/// An element, or an attribute, which is stored as a child whose name starts
/// with `@`. Names have no namespace prefix, except those of other namespaces,
/// e.g. `MWM:OZ` from a vendor, and `xml:`. These therefore never match a GAEB
/// name.
#[derive(Clone, Default)]
pub(crate) struct Element {
    pub(crate) name: Cow<'static, str>,
    /// All text directly in the element.
    pub(crate) text: String,
    /// Attributes and child elements. Text next to child elements is also
    /// stored as a child without a name, unless it is only white space.
    pub(crate) children: Vec<Element>,
    /// The text keeps its meaning without the element around it.
    pub(crate) bare: bool,
}

impl Element {
    pub(crate) fn new(name: impl Into<Cow<'static, str>>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    pub(crate) fn is_attribute(&self) -> bool {
        self.name.starts_with('@')
    }

    /// The child elements, without the attributes.
    pub(crate) fn elements(&self) -> impl Iterator<Item = &Self> {
        self.children.iter().filter(|c| !c.is_attribute())
    }

    /// Follows `names` downwards and returns the last element. On each level
    /// the last child element is used if it has the name; otherwise a new one
    /// is added.
    pub(crate) fn descend(&mut self, names: &[&'static str]) -> &mut Self {
        names.iter().fold(self, |element, name| {
            let last = element.children.iter().rposition(|c| !c.is_attribute());
            let at = last
                .filter(|i| element.children[*i].name == *name)
                .unwrap_or_else(|| {
                    element.children.push(Self::new(*name));
                    element.children.len() - 1
                });
            &mut element.children[at]
        })
    }
}

/// An element whose end tag has not been read yet.
#[derive(Default)]
struct Open {
    element: Element,
    /// Length of its text up to the last child element.
    before: usize,
}

impl Open {
    /// Stores the text since the last child element as a child.
    fn keep_text(&mut self) {
        let text = &self.element.text[self.before..];
        if !text.trim_ascii().is_empty() {
            self.element.children.push(Element {
                text: text.to_owned(),
                ..Element::default()
            });
        }
        self.before = self.element.text.len();
    }
}

/// Parses a document into its root element.
///
/// Errors that leave the content clear are accepted:
///
/// - Characters that XML forbids are dropped, also as a reference like `&#0;`.
/// - A `&` that starts no known reference is text. The names of HTML such as
///   `&nbsp;` are known.
/// - Attributes may be repeated or lack the quotes.
/// - Text outside the root element is ignored.
///
/// A missing or wrong end tag is an error, because the file may be truncated.
pub(crate) fn parse(data: &[u8]) -> Result<Element, Error> {
    let text = decode(data)?;
    let mut reader = quick_xml::Reader::from_str(&text);
    let config = reader.config_mut();
    config.expand_empty_elements = true;
    config.allow_dangling_amp = true;
    // The first entry is an artificial parent of the root element.
    let mut open = vec![Open::default()];
    let mut root_prefix = None;
    loop {
        let event = reader.read_event().map_err(|error| {
            // Only the source of the error says what is wrong.
            let reason = error.source().map(ToString::to_string);
            Error::new("XML", reason.unwrap_or_else(|| error.to_string()))
        })?;
        let Some(current) = open.last_mut() else {
            break;
        };
        match event {
            Event::Start(tag) => {
                current.keep_text();
                if open.len() > MAX_DEPTH {
                    return Err(Error::new(
                        "XML",
                        format!("elements nested deeper than {MAX_DEPTH}"),
                    ));
                }
                let mut element = start(&tag);
                let prefix = tag.name().prefix().map(|p| p.into_inner().to_owned());
                let expected = root_prefix.get_or_insert_with(|| prefix.clone());
                if prefix.is_some() && prefix != *expected {
                    element.name = tag.name().into_inner().to_owned().into();
                }
                open.push(Open { element, before: 0 });
            }
            Event::End(_) => {
                if current.element.elements().next().is_some() {
                    current.keep_text();
                }
                if let Some(closed) = open.pop()
                    && let Some(parent) = open.last_mut()
                {
                    parent.element.children.push(closed.element);
                }
            }
            Event::Text(text) => push(&mut current.element.text, &text.xml10_content()),
            Event::CData(text) => push(&mut current.element.text, &text.xml10_content()),
            Event::GeneralRef(entity) => push_entity(&mut current.element.text, &entity),
            Event::Eof => break,
            Event::Empty(_)
            | Event::Comment(_)
            | Event::Decl(_)
            | Event::PI(_)
            | Event::DocType(_) => {}
        }
    }
    let (Some(holder), None) = (open.pop(), open.pop()) else {
        return Err(Error::new("XML", "missing end tag"));
    };
    let children = holder.element.children.into_iter();
    let mut roots = children.filter(|child| !child.name.is_empty());
    match (roots.next(), roots.next()) {
        (Some(root), None) => Ok(root),
        (None, _) => Err(Error::new("XML", "no root element")),
        (_, Some(second)) => Err(Error::new(
            "XML",
            format!("second root element {}", second.name),
        )),
    }
}

/// The text of a file. The declaration comes after UTF-8, because text that was
/// decoded before still has the declaration of its file.
fn decode(data: &[u8]) -> Result<Cow<'_, str>, Error> {
    let detected = detect_encoding(data);
    let detected = detected.filter(|it| !matches!(it, DetectedEncoding::AsciiCompatible));
    let (encoding, start) = if let Some(detected) = detected {
        (detected.encoding(), detected.bom_len())
    } else if let Ok(text) = str::from_utf8(data) {
        return Ok(text.into());
    } else if let Ok(Event::Decl(declaration)) =
        quick_xml::Reader::from_str(String::from_utf8_lossy(data).trim_ascii_start()).read_event()
        && let Some(encoding) = declaration.encoder()
    {
        (encoding, 0)
    } else {
        return Err(Error::new(
            "XML",
            "not UTF-8, and no known encoding is declared",
        ));
    };
    let text = encoding::decode(&data[start..], encoding);
    text.map_err(|error| Error::new("XML", error.to_string()))
}

/// The element of a start tag, with its attributes.
fn start(tag: &BytesStart<'_>) -> Element {
    let mut element = Element::new(tag.local_name().as_ref().to_owned());
    for attribute in tag.html_attributes().with_checks(false).flatten() {
        let name: &str = attribute.key.as_ref();
        if name == "xmlns" || name.starts_with("xmlns:") {
            continue;
        }
        let mut child = Element::new(format!("@{name}"));
        push_attribute(&mut child.text, &attribute.value);
        element.children.push(child);
    }
    element
}

/// Adds the characters that XML allows.
fn push(text: &mut String, added: &str) {
    text.extend(added.chars().filter(|c| is_xml_char(*c)));
}

/// Adds the value of an attribute. White space in it stands for spaces, except as
/// a reference.
fn push_attribute(text: &mut String, value: &str) {
    let value = value.replace("\r\n", " ").replace(['\r', '\n', '\t'], " ");
    let mut parts = value.split('&');
    push(text, parts.next().unwrap_or_default());
    for part in parts {
        if let Some((name, rest)) = part.split_once(';') {
            push_entity(text, &BytesRef::new(name));
            push(text, rest);
        } else {
            text.push('&');
            push(text, part);
        }
    }
}

/// Adds the text that a reference such as `&amp;` or `&#x41;` stands for.
fn push_entity(text: &mut String, entity: &BytesRef<'_>) {
    match (entity.resolve_char_ref(), resolve_predefined_entity(entity)) {
        (Ok(Some(c)), _) => push(text, c.encode_utf8(&mut [0; 4])),
        (_, Some(value)) => text.push_str(value),
        _ if entity.starts_with('#') => {}
        _ => push(text, &format!("&{};", &**entity)),
    }
}

/// Writes the root element with its namespace as Canonical XML 1.0.
pub(crate) fn write(root: &Element, namespace: &str) -> String {
    let mut out = String::new();
    write_element(&mut out, root, Some(namespace));
    out
}

fn write_element(out: &mut String, element: &Element, namespace: Option<&str>) {
    out.push('<');
    out.push_str(&element.name);
    if let Some(namespace) = namespace {
        write_attribute(out, "xmlns", namespace);
    }
    let mut attributes: Vec<&Element> = element
        .children
        .iter()
        .filter(|c| c.is_attribute())
        .collect();
    attributes.sort_by(|a, b| a.name.cmp(&b.name));
    for attribute in attributes {
        write_attribute(out, &attribute.name[1..], &attribute.text);
    }
    out.push('>');
    for c in element.text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' => out.push_str("&#xD;"),
            c => out.push(c),
        }
    }
    for child in element.elements() {
        write_element(out, child, None);
    }
    out.push_str("</");
    out.push_str(&element.name);
    out.push('>');
}

fn write_attribute(out: &mut String, name: &str, value: &str) {
    out.push(' ');
    out.push_str(name);
    out.push_str("=\"");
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
    out.push('"');
}
