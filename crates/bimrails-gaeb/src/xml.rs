//! Element tree, lenient parser, Canonical XML 1.0 writer and the traits the
//! `Gaeb` derive builds on.

use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesRef, BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

use crate::{Error, Version};

#[derive(Debug, Default)]
pub(crate) struct Element {
    pub(crate) name: String,
    pub(crate) attributes: Vec<(String, String)>,
    pub(crate) children: Vec<Element>,
    pub(crate) text: String,
}

impl Element {
    pub(crate) fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            ..Self::default()
        }
    }

    fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

/// A value written as element text or attribute value.
pub(crate) trait XmlText: Sized {
    fn parse(text: &str) -> Option<Self>;
    fn text(&self) -> String;
}

/// A type mapped to an XML element.
pub(crate) trait XmlNode: Sized {
    fn read(e: &Element, v: Version) -> Result<Self, Error>;
    fn write(&self, e: &mut Element, v: Version);
}

impl<T: XmlText> XmlNode for T {
    fn read(e: &Element, _: Version) -> Result<Self, Error> {
        let text = e.text.trim();
        T::parse(text).ok_or_else(|| Error::InvalidValue(text.to_owned()))
    }

    fn write(&self, e: &mut Element, _: Version) {
        e.text = self.text();
    }
}

/// How a field maps to elements: required, optional or repeated.
pub(crate) trait Field: Sized {
    fn read(found: &[&Element], path: &str, v: Version) -> Result<Self, Error>;
    fn absent(name: &str) -> Result<Self, Error>;
    fn write(&self, e: &mut Element, path: &str, v: Version);
}

impl<T: XmlNode> Field for T {
    fn read(found: &[&Element], path: &str, v: Version) -> Result<Self, Error> {
        found
            .first()
            .map_or_else(|| Self::absent(path), |e| T::read(e, v))
    }

    fn absent(name: &str) -> Result<Self, Error> {
        Err(Error::Missing(name.to_owned()))
    }

    fn write(&self, e: &mut Element, path: &str, v: Version) {
        XmlNode::write(self, create(e, path, true), v);
    }
}

impl<T: XmlNode> Field for Option<T> {
    fn read(found: &[&Element], _: &str, v: Version) -> Result<Self, Error> {
        found.first().map(|e| T::read(e, v)).transpose()
    }

    fn absent(_: &str) -> Result<Self, Error> {
        Ok(None)
    }

    fn write(&self, e: &mut Element, path: &str, v: Version) {
        if let Some(value) = self {
            Field::write(value, e, path, v);
        }
    }
}

impl<T: XmlNode> Field for Vec<T> {
    fn read(found: &[&Element], _: &str, v: Version) -> Result<Self, Error> {
        found.iter().map(|e| T::read(e, v)).collect()
    }

    fn absent(_: &str) -> Result<Self, Error> {
        Ok(Vec::new())
    }

    fn write(&self, e: &mut Element, path: &str, v: Version) {
        for value in self {
            XmlNode::write(value, create(e, path, false), v);
        }
    }
}

/// How a field maps to an attribute: required or optional.
pub(crate) trait AttrField: Sized {
    fn read(value: Option<&str>, name: &str) -> Result<Self, Error>;
    fn text(&self) -> Option<String>;
}

impl<T: XmlText> AttrField for T {
    fn read(value: Option<&str>, name: &str) -> Result<Self, Error> {
        let value = value.ok_or_else(|| Error::Missing(name.to_owned()))?;
        T::parse(value).ok_or_else(|| Error::InvalidValue(value.to_owned()))
    }

    fn text(&self) -> Option<String> {
        Some(XmlText::text(self))
    }
}

impl<T: XmlText> AttrField for Option<T> {
    fn read(value: Option<&str>, name: &str) -> Result<Self, Error> {
        value
            .map(|_| <T as AttrField>::read(value, name))
            .transpose()
    }

    fn text(&self) -> Option<String> {
        self.as_ref().map(XmlText::text)
    }
}

/// The name of a field in version `v`, or `None` if the version lacks it.
pub(crate) fn select(
    v: Version,
    default: &'static str,
    overrides: &[(Version, &'static str)],
    since: Option<Version>,
    until: Option<Version>,
) -> Option<&'static str> {
    if since.is_some_and(|s| v < s) || until.is_some_and(|u| v > u) {
        return None;
    }
    Some(
        overrides
            .iter()
            .find(|(o, _)| *o == v)
            .map_or(default, |(_, name)| name),
    )
}

pub(crate) fn read_field<F: Field>(
    e: &Element,
    path: Option<&str>,
    v: Version,
) -> Result<F, Error> {
    match path {
        Some(path) => F::read(&find(e, path), path, v),
        None => F::absent(""),
    }
}

pub(crate) fn write_field<F: Field>(value: &F, e: &mut Element, path: Option<&str>, v: Version) {
    if let Some(path) = path {
        value.write(e, path, v);
    }
}

pub(crate) fn read_attr<F: AttrField>(
    e: &Element,
    name: Option<&str>,
    _: Version,
) -> Result<F, Error> {
    let name = name.unwrap_or_default();
    F::read(e.attribute(name), name)
}

pub(crate) fn write_attr<F: AttrField>(value: &F, e: &mut Element, name: Option<&str>, _: Version) {
    if let (Some(name), Some(text)) = (name, value.text()) {
        e.attributes.push((name.to_owned(), text));
    }
}

pub(crate) fn exists(e: &Element, path: &str) -> bool {
    !find(e, path).is_empty()
}

/// All elements at `path`, matched by name in any order.
fn find<'a>(e: &'a Element, path: &str) -> Vec<&'a Element> {
    let mut current = vec![e];
    for segment in path.split('/') {
        current = current
            .iter()
            .flat_map(|c| c.children.iter().filter(move |child| child.name == segment))
            .collect();
    }
    current
}

/// Creates the elements of `path`. Wrapper elements continue the last child
/// of the same name; the last element does so only if `reuse` is set.
fn create<'a>(e: &'a mut Element, path: &str, reuse: bool) -> &'a mut Element {
    let segments: Vec<&str> = path.split('/').collect();
    let mut current = e;
    for (i, segment) in segments.iter().enumerate() {
        let continue_last = (reuse || i + 1 < segments.len())
            && current.children.last().is_some_and(|c| c.name == *segment);
        if !continue_last {
            current.children.push(Element::new(segment));
        }
        let last = current.children.len() - 1;
        current = &mut current.children[last];
    }
    current
}

pub(crate) fn parse(text: &str) -> Result<Element, Error> {
    let mut reader = Reader::from_str(text.strip_prefix('\u{feff}').unwrap_or(text));
    let mut stack: Vec<Element> = Vec::new();
    loop {
        match reader.read_event()? {
            Event::Start(start) => stack.push(open(&start)?),
            Event::Empty(start) => {
                let element = open(&start)?;
                attach(&mut stack, element)?;
            }
            Event::End(_) => {
                let element = stack.pop().ok_or(Error::Malformed("unexpected end tag"))?;
                if stack.is_empty() {
                    return Ok(element);
                }
                attach(&mut stack, element)?;
            }
            Event::Text(text) => push_text(&mut stack, &text.xml10_content()),
            Event::CData(data) => push_text(&mut stack, &data.xml10_content()),
            Event::GeneralRef(reference) => push_text(&mut stack, &resolve(&reference)?),
            Event::Eof => return Err(Error::Malformed("no root element")),
            Event::Comment(_) | Event::Decl(_) | Event::PI(_) | Event::DocType(_) => {}
        }
    }
}

fn open(start: &BytesStart<'_>) -> Result<Element, Error> {
    let mut element = Element::new(start.local_name().into_inner());
    for attribute in start.attributes() {
        let attribute = attribute.map_err(quick_xml::Error::from)?;
        let value = attribute.normalized_value(XmlVersion::Implicit1_0)?;
        let name = attribute.key.local_name().into_inner().to_owned();
        element.attributes.push((name, value.into_owned()));
    }
    Ok(element)
}

fn attach(stack: &mut [Element], element: Element) -> Result<(), Error> {
    let parent = stack
        .last_mut()
        .ok_or(Error::Malformed("element outside of root"))?;
    parent.children.push(element);
    Ok(())
}

fn push_text(stack: &mut [Element], text: &str) {
    if let Some(element) = stack.last_mut() {
        element.text.push_str(text);
    }
}

fn resolve(reference: &BytesRef<'_>) -> Result<String, Error> {
    if let Some(character) = reference.resolve_char_ref()? {
        return Ok(character.to_string());
    }
    resolve_predefined_entity(&reference.xml10_content())
        .map(str::to_owned)
        .ok_or(Error::Malformed("unknown entity reference"))
}

/// Serializes following Canonical XML 1.0: namespace declarations first,
/// attributes sorted, no empty-element tags.
pub(crate) fn serialize(e: &Element, out: &mut String) {
    let mut attributes: Vec<&(String, String)> = e.attributes.iter().collect();
    attributes.sort_by_key(|(name, _)| (name != "xmlns", name.as_str()));
    out.push('<');
    out.push_str(&e.name);
    for (name, value) in attributes {
        out.push(' ');
        out.push_str(name);
        out.push_str("=\"");
        escape(out, value, true);
        out.push('"');
    }
    out.push('>');
    escape(out, &e.text, false);
    for child in &e.children {
        serialize(child, out);
    }
    out.push_str("</");
    out.push_str(&e.name);
    out.push('>');
}

fn escape(out: &mut String, text: &str, attribute: bool) {
    for c in text.chars() {
        match (c, attribute) {
            ('&', _) => out.push_str("&amp;"),
            ('<', _) => out.push_str("&lt;"),
            ('>', false) => out.push_str("&gt;"),
            ('"', true) => out.push_str("&quot;"),
            ('\t', true) => out.push_str("&#x9;"),
            ('\n', true) => out.push_str("&#xA;"),
            ('\r', _) => out.push_str("&#xD;"),
            _ => out.push(c),
        }
    }
}
