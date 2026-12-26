//! Writes the model as GAEB XML.

use std::mem;

use super::binding::{Binding, below, elements, groups, numbered};
use super::tree::{self, Element};
use crate::Error;
use crate::calc::{Amount, Computed, Figure};
use crate::format::is_xml_char;
use crate::model::{Document, DocumentKind};
use crate::rules::{self, Cx, Holds, holds};

impl Document {
    /// Writes the document as GAEB XML in its version and kind.
    ///
    /// All quantities and amounts are calculated first, as by
    /// [`calculate`](Self::calculate).
    ///
    /// A document can be saved while it is still incomplete, and
    /// [`from_xml`](Self::from_xml) reads all of it again. [`notices`](Self::notices) says
    /// what is missing or wrong. Use [`convert`](Self::convert) to leave out what the
    /// version and kind do not allow. For a bid this happens here, because `convert`
    /// keeps such content.
    ///
    /// The output is Canonical XML 1.0: UTF-8 without an XML declaration, empty
    /// elements as start and end tag, and sorted attributes in double quotes.
    ///
    /// # Errors
    ///
    /// If XML cannot represent the content. This is the case for control characters,
    /// and for a repeated group that lacks its last field, because a reader would merge
    /// it with the next one.
    pub fn to_xml(&self) -> Result<String, Error> {
        let mut document = self.clone();
        document.calculate();
        let cx = Cx::new(document.version, document.phase());
        let mut root = Element::new(Document::ELEMENT);
        document
            .write(&mut root, &cx)
            .map_err(|error| error.within(Document::ELEMENT))?;
        let namespace = rules::value(Document::NAMESPACE, &cx).unwrap_or_default();
        let namespace = namespace
            .replace("{version}", document.version.number())
            .replace("{phase}", cx.phase.split('.').next().unwrap_or_default());
        Ok(tree::write(&root, &namespace))
    }
}

/// A type that can be written into an element. A choice adds a child element.
pub(crate) trait Write {
    fn write(&self, element: &mut Element, cx: &Cx<'_>) -> Result<(), Error>;
}

/// The values of a field to write.
pub(crate) trait WriteField {
    /// The values with their indices.
    fn values(&self) -> Vec<(usize, &dyn Write)>;
}

impl<T: Write> WriteField for T {
    fn values(&self) -> Vec<(usize, &dyn Write)> {
        vec![(0, self)]
    }
}

impl<T: Write> WriteField for Option<T> {
    fn values(&self) -> Vec<(usize, &dyn Write)> {
        self.iter().map(|x| (0, x as &dyn Write)).collect()
    }
}

impl<T: Write> WriteField for Vec<T> {
    fn values(&self) -> Vec<(usize, &dyn Write)> {
        let values = self.iter().enumerate();
        values.map(|(i, x)| (i, x as &dyn Write)).collect()
    }
}

impl<T: Write, const N: usize> WriteField for [Option<T>; N] {
    fn values(&self) -> Vec<(usize, &dyn Write)> {
        let values = self.iter().enumerate();
        values
            .filter_map(|(i, x)| Some((i, x.as_ref()? as &dyn Write)))
            .collect()
    }
}

impl<T: WriteField> WriteField for Computed<T> {
    fn values(&self) -> Vec<(usize, &dyn Write)> {
        (**self).values()
    }
}

/// Writes the fields of a struct into `element`.
pub(crate) fn write_struct(
    bindings: &[Binding],
    fields: &[&dyn WriteField],
    element: &mut Element,
    cx: &Cx<'_>,
) -> Result<(), Error> {
    let values: Vec<_> = fields.iter().map(|field| field.values()).collect();
    let members = || bindings.iter().zip(&values);
    let present = members().filter(|(_, values)| !values.is_empty());
    let present: Vec<_> = present
        .map(|(binding, _)| (binding.member.name, None))
        .collect();
    let cx = &Cx {
        fields: &present,
        ..*cx
    };
    members().try_for_each(|(binding, values)| write_member(binding, values, element, cx))
}

/// Writes the value of a variant as a new child of `element`.
pub(crate) fn write_variant(
    binding: &Binding,
    value: &dyn Write,
    element: &mut Element,
    cx: &Cx<'_>,
) -> Result<(), Error> {
    let before = element.children.len();
    write_member(binding, &[(0, value)], element, cx).map_err(|error| {
        element.children.truncate(before);
        let mut number = 0;
        below(element, elements(binding.path(cx)), &mut |_| number += 1);
        error.within(&binding.label(cx, Some(number)))
    })
}

/// Writes a value that is spread over the texts of several elements. `text`
/// contains them separated by spaces.
pub(crate) fn write_texts(element: &mut Element, names: &[&'static str], text: &str) {
    for (name, text) in names.iter().zip(text.split(' ')) {
        element.children.push(Element {
            text: text.to_owned(),
            ..Element::new(*name)
        });
    }
}

/// Writes the values of a member into `element`. Errors of a variant do not
/// contain its name, because only [`write_variant`] knows its number.
fn write_member(
    binding: &Binding,
    values: &[(usize, &dyn Write)],
    element: &mut Element,
    cx: &Cx<'_>,
) -> Result<(), Error> {
    let member = binding.member;
    if binding.shared {
        return Ok(());
    }
    // The amounts of a bid depend on content that has no place in its file, so `convert`
    // keeps it.
    let is_bid = cx.phase == DocumentKind::Bid.code();
    if (is_bid || member.holds == Holds::Computed) && !member.cx(cx).has_place {
        return Ok(());
    }
    let named = |error: Error, number| match member.holds {
        Holds::Variant => error,
        _ => error.within(&binding.label(cx, number)),
    };
    if binding.wrapper
        && member.holds != Holds::Variant
        && holds(member.only, cx)
        && let [above @ .., _] = binding.path(cx)
    {
        element.descend(above);
    }
    for (number, value) in values {
        write_value(binding, *number, *value, element, cx).map_err(|error| {
            let number = (member.holds == Holds::Many).then_some(*number);
            named(error, number)
        })?;
    }
    if !values.is_empty()
        && let (Holds::Many, [above @ .., "."]) = (member.holds, binding.path(cx))
    {
        let bindings = (binding.variants)();
        let found = groups(bindings, element.descend(above), &member.cx(cx)).len();
        if found != values.len() {
            let reason = "a group without its last field would continue in the next one";
            return Err(named(Error::new("", reason), None));
        }
    }
    Ok(())
}

/// Writes one value of a member. Errors do not contain the name of the member.
fn write_value(
    binding: &Binding,
    number: usize,
    value: &dyn Write,
    element: &mut Element,
    cx: &Cx<'_>,
) -> Result<(), Error> {
    let inner = binding.member.cx(cx);
    let Some((last, wrappers)) = binding.path(cx).split_last() else {
        return Ok(());
    };
    // An attribute that the element already has needs another element.
    if last.starts_with('@')
        && let Some((own, above)) = wrappers.split_last()
        && (element.descend(wrappers).children.iter()).any(|it| it.name == *last)
    {
        element.descend(above).children.push(Element::new(*own));
    }
    if matches!(*last, "." | "*") {
        value.write(element.descend(wrappers), &inner)?;
        if !binding.wrapper {
            prune(element, wrappers);
        }
        return Ok(());
    }
    let mut child = Element::new(numbered(last, number));
    child.bare = binding.bare;
    value.write(&mut child, &inner)?;
    let is_variant = binding.member.holds == Holds::Variant;
    if binding.wrapper && is_variant && child.text.is_empty() {
        return Ok(());
    }
    if holds(binding.member.plain, cx) {
        make_plain(&mut child);
    }
    let parent = element.descend(wrappers);
    let next = rules::value(binding.before, cx);
    let at = next.and_then(|name| parent.children.iter().position(|c| c.name == name));
    parent
        .children
        .insert(at.unwrap_or(parent.children.len()), child);
    Ok(())
}

/// Removes the last child if it has the first of these names and is empty,
/// after doing the same inside it with the remaining names.
fn prune(element: &mut Element, names: &[&'static str]) {
    let Some((name, below)) = names.split_first() else {
        return;
    };
    if let Some(last) = element.children.last_mut().filter(|c| c.name == *name) {
        prune(last, below);
        if last.children.is_empty() && last.text.is_empty() {
            element.children.pop();
        }
    }
}

/// Replaces the only child of an element by its text, if nothing gets lost. A
/// child with attributes stays, because they are its formatting.
fn make_plain(element: &mut Element) {
    // An empty text and outer white space would be lost when reading.
    if let [child] = &mut element.children[..]
        && child.bare
        && child.children.is_empty()
        && !child.text.is_empty()
        && child.text.trim_ascii() == child.text
    {
        element.text = mem::take(&mut child.text);
        element.children.clear();
    }
}

impl Write for String {
    fn write(&self, element: &mut Element, _: &Cx<'_>) -> Result<(), Error> {
        write_text(element, self)
    }
}

impl Write for Amount {
    fn write(&self, element: &mut Element, _: &Cx<'_>) -> Result<(), Error> {
        write_text(element, &self.to_string())
    }
}

impl Write for Figure {
    fn write(&self, element: &mut Element, _: &Cx<'_>) -> Result<(), Error> {
        write_text(element, self)
    }
}

impl<T: Write> Write for Box<T> {
    fn write(&self, element: &mut Element, cx: &Cx<'_>) -> Result<(), Error> {
        (**self).write(element, cx)
    }
}

/// An empty element, e.g. a line break.
impl Write for () {
    fn write(&self, _: &mut Element, _: &Cx<'_>) -> Result<(), Error> {
        Ok(())
    }
}

/// Writes a text. Fails for control characters, which XML cannot represent.
pub(crate) fn write_text(element: &mut Element, text: &str) -> Result<(), Error> {
    if let Some(c) = text.chars().find(|c| !is_xml_char(*c)) {
        return Err(Error::new(
            "",
            format!("character {c:?} not allowed in XML"),
        ));
    }
    text.clone_into(&mut element.text);
    Ok(())
}
