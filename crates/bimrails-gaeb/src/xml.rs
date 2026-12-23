//! XML as a tree of elements: parsing, and writing as Canonical XML 1.0.

use std::borrow::Cow;

use quick_xml::XmlVersion;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesRef, BytesStart, Event};
use quick_xml::name::ResolveResult;

use crate::Error;

/// Elements may be nested this deep; more is an error, not a stack overflow.
/// Even with seven levels of categories, items need less than half of it.
pub(crate) const MAX_DEPTH: usize = 64;

/// The text without white space around it, as XML defines it: a no-break
/// space is content.
pub(crate) fn trim(text: &str) -> &str {
    text.trim_matches([' ', '\t', '\n', '\r'])
}

/// An element, or an attribute: a child whose name starts with `@`. Only names
/// of other namespaces than that of the root have a prefix, e.g. `xml:`; so
/// they never match a name of GAEB.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Element {
    pub(crate) name: Cow<'static, str>,
    /// The text of an element without child elements.
    pub(crate) text: String,
    /// Attributes and child elements. GAEB has no text next to child elements;
    /// if there is some, it is a child without a name.
    pub(crate) children: Vec<Element>,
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

    /// The last child element if it has this name, else a new one.
    pub(crate) fn wrapper(&mut self, name: &'static str) -> &mut Self {
        let last = self.children.iter().rposition(|c| !c.is_attribute());
        let at = match last {
            Some(i) if self.children[i].name == name => i,
            _ => {
                self.children.push(Self::new(name));
                self.children.len() - 1
            }
        };
        &mut self.children[at]
    }

    /// All text directly in the element. Child elements within a text are
    /// unknown ones.
    pub(crate) fn content(&self) -> Cow<'_, str> {
        let mut parts = self.children.iter().filter(|c| c.name.is_empty());
        match parts.next() {
            None => Cow::Borrowed(&self.text),
            Some(first) => {
                let rest = parts.map(|c| c.text.as_str());
                let texts = [self.text.as_str(), &first.text];
                Cow::Owned(texts.into_iter().chain(rest).collect())
            }
        }
    }

    /// Makes the text read so far a child, if it is more than white space.
    fn keep_text(&mut self) {
        let text = std::mem::take(&mut self.text);
        if !trim(&text).is_empty() {
            self.children.push(Self {
                text,
                ..Self::default()
            });
        }
    }
}

/// Parses a document into its root element.
pub(crate) fn parse(text: &str) -> Result<Element, Error> {
    let mut reader = quick_xml::NsReader::from_str(text.strip_prefix('\u{feff}').unwrap_or(text));
    let config = reader.config_mut();
    config.expand_empty_elements = true;
    // The open elements below a holder of the root.
    let mut open = vec![Element::default()];
    let mut namespace = None;
    loop {
        let event = reader.read_event()?;
        let Some(current) = open.last_mut() else {
            break;
        };
        match event {
            Event::Start(tag) => {
                current.keep_text();
                if open.len() > MAX_DEPTH {
                    return Err(Error::InvalidValue(too_deep()));
                }
                let mut element = start(&tag)?;
                let (found, _) = reader.resolver().resolve_element(tag.name());
                let found = match &found {
                    ResolveResult::Bound(name) => name.into_inner(),
                    ResolveResult::Unknown(prefix) => prefix,
                    ResolveResult::Unbound => "",
                };
                let root = namespace.get_or_insert_with(|| found.to_owned());
                if tag.name().prefix().is_some() && found != root {
                    element.name = tag.name().into_inner().to_owned().into();
                }
                open.push(element);
            }
            Event::End(_) => {
                if current.elements().next().is_some() {
                    current.keep_text();
                }
                if let Some(element) = open.pop()
                    && let Some(parent) = open.last_mut()
                {
                    parent.children.push(element);
                }
            }
            Event::Text(text) => current.text.push_str(&text.xml10_content()),
            Event::CData(text) => current.text.push_str(&text.xml10_content()),
            Event::GeneralRef(entity) => push_entity(&mut current.text, &entity)?,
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
    match (holder.children.pop(), holder.children.pop()) {
        (Some(root), None) if !root.name.is_empty() => Ok(root),
        (None, _) => Err(Error::Missing("root element".to_owned())),
        _ => Err(Error::InvalidValue("content besides the root".to_owned())),
    }
}

/// Why an element is not read or written.
pub(crate) fn too_deep() -> String {
    format!("elements nested deeper than {MAX_DEPTH}")
}

/// The element of a start tag, with its attributes.
fn start(tag: &BytesStart<'_>) -> Result<Element, Error> {
    let mut element = Element::new(tag.local_name().as_ref().to_owned());
    if !(element.name).starts_with(|c: char| c.is_alphabetic() || c == '_') {
        return Err(Error::InvalidValue(format!("<{}>", element.name)));
    }
    for attribute in tag.attributes() {
        let attribute = attribute.map_err(quick_xml::Error::from)?;
        let name: &str = attribute.key.as_ref();
        if name == "xmlns" || name.starts_with("xmlns:") {
            continue;
        }
        element.children.push(Element {
            name: format!("@{name}").into(),
            text: attribute
                .normalized_value(XmlVersion::Implicit1_0)?
                .into_owned(),
            children: Vec::new(),
        });
    }
    Ok(element)
}

/// Adds the character of `&amp;`, `&#x41;` and so on.
fn push_entity(text: &mut String, entity: &BytesRef<'_>) -> Result<(), Error> {
    if let Some(c) = entity.resolve_char_ref()? {
        text.push(c);
    } else if let Some(value) = resolve_predefined_entity(entity) {
        text.push_str(value);
    } else {
        let name: &str = entity;
        return Err(Error::InvalidValue(format!("&{name};")));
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

#[cfg(test)]
mod tests {
    use super::*;

    fn canonical(text: &str) -> String {
        write(&parse(text).unwrap(), "urn:x")
    }

    #[test]
    fn writes_canonical_xml() {
        assert_eq!(
            canonical(
                "<?xml version='1.0'?><!-- c --><g:a xmlns:g='u' b='2' a='&quot;&#9;&lt;>\n'>\
                 <e/><t>1 &lt; 2 &#x41;<![CDATA[&]]></t></g:a>"
            ),
            "<a xmlns=\"urn:x\" a=\"&quot;&#x9;&lt;> \" b=\"2\">\
             <e></e><t>1 &lt; 2 A&amp;</t></a>"
        );
    }

    #[test]
    fn keeps_white_space_of_leaves_only() {
        let root = parse("<a>\n <b> </b>\n</a>").unwrap();
        assert_eq!(root.text, "");
        assert_eq!(root.children.len(), 1);
        assert_eq!(root.children[0].text, " ");
    }

    #[test]
    fn refuses_what_is_not_well_formed() {
        for text in [
            "",
            "text",
            "<a>",
            "<a><b/>",
            "<a></b>",
            "<a>&unknown;</a>",
            "<a b='1' b='2'/>",
            "<a/><b/>",
            "<a/>text",
            "text<a/>",
            "<@a/>",
        ] {
            assert!(parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn names_of_other_namespaces_keep_their_prefix() {
        let root =
            parse("<g:a xmlns:g='u' xmlns:x='v'><g:b/><c/><x:b x:d='1' d='2'/></g:a>").unwrap();
        let names: Vec<_> = root.children.iter().map(|c| &*c.name).collect();
        assert_eq!(names, ["b", "c", "x:b"]);
        let names: Vec<_> = root.children[2].children.iter().map(|c| &*c.name).collect();
        assert_eq!(names, ["@x:d", "@d"]);
    }

    #[test]
    fn unknown_elements_do_not_drop_the_text_around_them() {
        assert_eq!(parse("<a>1<b/>2</a>").unwrap().content(), "12");
    }

    #[test]
    fn nesting_is_limited() {
        let deep = "<a>".repeat(1000) + &"</a>".repeat(1000);
        assert!(parse(&deep).is_err());
    }
}
