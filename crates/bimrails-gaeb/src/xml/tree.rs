//! XML as a tree of elements: parsing it, and writing it as Canonical XML 1.0.

use std::borrow::Cow;

use quick_xml::XmlVersion;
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

/// First character of an XML name without colon (`[\i-[:]]`): XML 1.0
/// 5th edition up to U+FFFF.
fn is_name_start(c: char) -> bool {
    matches!(c,
        'A'..='Z' | '_' | 'a'..='z' | '\u{c0}'..='\u{d6}' | '\u{d8}'..='\u{f6}'
        | '\u{f8}'..='\u{2ff}' | '\u{370}'..='\u{37d}' | '\u{37f}'..='\u{1fff}'
        | '\u{200c}'..='\u{200d}' | '\u{2070}'..='\u{218f}' | '\u{2c00}'..='\u{2fef}'
        | '\u{3001}'..='\u{d7ff}' | '\u{f900}'..='\u{fdcf}' | '\u{fdf0}'..='\u{fffd}')
}

/// Further character of an XML name without colon (`[\c-[:]]`).
fn is_name_char(c: char) -> bool {
    is_name_start(c)
        || matches!(c,
            '-' | '.' | '0'..='9' | '\u{b7}' | '\u{300}'..='\u{36f}' | '\u{203f}'..='\u{2040}')
}

/// An element, or an attribute, which is stored as a child whose name starts
/// with `@`. Names have no namespace prefix, except those of other namespaces,
/// e.g. `MWM:OZ` from a vendor, and `xml:`. These therefore never match a GAEB
/// name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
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
pub(crate) fn parse(text: &str) -> Result<Element, Error> {
    check_chars(text)?;
    let mut reader = quick_xml::Reader::from_str(text.strip_prefix('\u{feff}').unwrap_or(text));
    let config = reader.config_mut();
    config.expand_empty_elements = true;
    config.check_comments = true;
    // The first entry is an artificial parent of the root element.
    let mut open = vec![Open::default()];
    let mut root_prefix = None;
    loop {
        let event = reader.read_event().map_err(malformed)?;
        let Some(current) = open.last_mut() else {
            break;
        };
        match event {
            Event::Start(tag) => {
                current.keep_text();
                if open.len() > MAX_DEPTH {
                    return Err(Error::InvalidValue(format!(
                        "elements nested deeper than {MAX_DEPTH}"
                    )));
                }
                let mut element = start(&tag)?;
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
            Event::Text(text) if text.contains("]]>") => return Err(invalid("]]>")),
            Event::Text(text) => current.element.text.push_str(&text.xml10_content()),
            Event::CData(text) => current.element.text.push_str(&text.xml10_content()),
            Event::GeneralRef(entity) => push_entity(&mut current.element.text, &entity)?,
            Event::Eof => break,
            Event::Empty(_)
            | Event::Comment(_)
            | Event::Decl(_)
            | Event::PI(_)
            | Event::DocType(_) => {}
        }
    }
    let (Some(mut holder), None) = (open.pop(), open.pop()) else {
        return Err(Error::Missing("end tag".to_owned()));
    };
    holder.keep_text();
    let mut children = holder.element.children;
    match (children.pop(), children.pop()) {
        (Some(root), None) if !root.name.is_empty() => Ok(root),
        (None, _) => Err(Error::Missing("root element".to_owned())),
        _ => Err(invalid("content besides the root")),
    }
}

fn malformed(error: impl Into<quick_xml::Error>) -> Error {
    Error::Read(Box::new(error.into()))
}

fn invalid(text: &str) -> Error {
    Error::InvalidValue(text.to_owned())
}

fn check_chars(text: &str) -> Result<(), Error> {
    match text.chars().find(|c| !is_xml_char(*c)) {
        Some(c) => Err(invalid(&c.to_string())),
        None => Ok(()),
    }
}

/// Checks the name of an element or attribute, with or without a prefix.
/// Characters above U+FFFF are refused, because not every validator accepts
/// them.
fn check_name(name: &str) -> Result<(), Error> {
    let is_name = |part: &str| {
        let mut chars = part.chars();
        chars.next().is_some_and(is_name_start) && chars.all(is_name_char)
    };
    if name.splitn(2, ':').all(is_name) {
        Ok(())
    } else {
        Err(invalid(name))
    }
}

/// The element of a start tag, with its attributes.
fn start(tag: &BytesStart<'_>) -> Result<Element, Error> {
    check_name(tag.name().into_inner())?;
    let mut element = Element::new(tag.local_name().as_ref().to_owned());
    for attribute in tag.attributes() {
        let attribute = attribute.map_err(malformed)?;
        let name: &str = attribute.key.as_ref();
        check_name(name)?;
        if attribute.value.contains('<') {
            return Err(invalid(&attribute.value));
        }
        let text = attribute.normalized_value(XmlVersion::Implicit1_0);
        let text = text.map_err(malformed)?;
        check_chars(&text)?;
        if name == "xmlns" || name.starts_with("xmlns:") {
            continue;
        }
        element.children.push(Element {
            name: format!("@{name}").into(),
            text: text.into_owned(),
            ..Element::default()
        });
    }
    Ok(element)
}

/// Adds the character that a reference such as `&amp;` or `&#x41;` stands for.
fn push_entity(text: &mut String, entity: &BytesRef<'_>) -> Result<(), Error> {
    if let Some(c) = entity.resolve_char_ref().map_err(malformed)? {
        check_chars(&c.to_string())?;
        text.push(c);
    } else if let Some(value) = resolve_predefined_entity(entity) {
        text.push_str(value);
    } else {
        let name: &str = entity;
        return Err(invalid(&format!("&{name};")));
    }
    Ok(())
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
