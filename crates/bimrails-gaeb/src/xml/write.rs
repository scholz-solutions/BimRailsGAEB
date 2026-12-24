//! Export: writes the model as GAEB XML.

use super::binding::{Binding, groups, numbered};
use super::tree::{self, Element, is_xml_char};
use crate::Error;
use crate::calc::{Amount, Computed};
use crate::model::Document;
use crate::rules::{Cx, Holds, holds, value};

/// Writes a document as GAEB XML in its version and phase, following
/// Canonical XML 1.0.
///
/// The library does not validate: it writes what is in the document, also if
/// something is still missing. So work can be saved at any time, and
/// [`read_str`](crate::read_str) reads all of it again.
/// [`Convert`](crate::Convert) leaves out what the version and phase have no
/// place for.
///
/// All amounts are calculated anew, as [`Document::calculate`] does.
///
/// The output has no XML declaration and is UTF-8. Empty elements are
/// written as start and end tag. The namespace declaration comes first, and
/// the other attributes follow sorted, in double quotes. `&`, `<`, `>` and
/// carriage returns are escaped in text, and `&`, `<`, `"`, tabs and line
/// breaks in attributes.
///
/// # Errors
///
/// [`Error::Invalid`] if content would get lost, because XML has no way to say
/// it: a control character, or a part of a repeated group without its last
/// field.
pub fn write_string(document: &Document) -> Result<String, Error> {
    let mut document = document.clone();
    document.calculate();
    let cx = Cx::new(document.version, document.phase.code());
    let mut root = Element::new(Document::ELEMENT);
    document
        .write(&mut root, &cx)
        .map_err(|error| error.within(Document::ELEMENT))?;
    let namespace = value(Document::NAMESPACE, &cx).unwrap_or_default();
    let namespace = namespace
        .replace("{version}", document.version.number())
        .replace("{phase}", cx.phase);
    Ok(tree::write(&root, &namespace))
}

impl Error {
    /// Puts the element `name` in front of the path of an [`Error::Invalid`].
    fn within(self, name: &str) -> Self {
        match self {
            Self::Invalid { path, reason } => Self::Invalid {
                path: if path.is_empty() {
                    name.to_owned()
                } else if name.is_empty() || name == "." {
                    path
                } else {
                    format!("{name}/{path}")
                },
                reason,
            },
            other => other,
        }
    }
}

/// A type written into an element; a choice adds its child to it.
pub(crate) trait Write {
    fn write(&self, element: &mut Element, cx: &Cx<'_>) -> Result<(), Error>;
}

/// The values of a field to write.
pub(crate) trait WriteField {
    /// The values with their numbers.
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
    let present: Vec<_> = present.map(|(binding, _)| binding.member.name).collect();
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
        let name = binding.path(cx).first();
        let number = name.map_or(0, |n| element.elements().filter(|c| c.name == *n).count());
        error.within(&binding.label(cx, Some(number)))
    })
}

/// Writes a value as the texts of several elements: `text` has them all,
/// separated by spaces.
pub(crate) fn write_texts(element: &mut Element, names: &[&'static str], text: &str) {
    for (name, text) in names.iter().zip(text.split(' ')) {
        element.children.push(Element {
            text: text.to_owned(),
            ..Element::new(*name)
        });
    }
}

/// Writes the values of a member into `element`. Errors
/// of a variant are without its name, which only [`write_variant`] can number.
fn write_member(
    binding: &Binding,
    values: &[(usize, &dyn Write)],
    element: &mut Element,
    cx: &Cx<'_>,
) -> Result<(), Error> {
    let member = binding.member;
    if member.holds == Holds::Computed && !member.cx(cx).has_place {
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
            return Err(named(Error::invalid("", reason), None));
        }
    }
    Ok(())
}

/// Writes one value of a member; errors are without its name.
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
    // Each of several attributes needs an element of its own.
    if matches!(binding.member.holds, Holds::Many | Holds::Variant)
        && last.starts_with('@')
        && let Some((own, above)) = wrappers.split_last()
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
    if holds(binding.plain, cx) {
        make_plain(&mut child);
    }
    element.descend(wrappers).children.push(child);
    Ok(())
}

/// Removes the last ones of these elements, one in the other, if they are empty.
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

/// Turns an element whose children may be left out into its text. Children with
/// attributes stay, or the formatting would be lost.
fn make_plain(element: &mut Element) {
    let plain = |c: &Element| c.bare && c.children.is_empty();
    if element.children.iter().all(plain) {
        element.text = element.children.drain(..).map(|c| c.text).collect();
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

impl<T: Write> Write for Box<T> {
    fn write(&self, element: &mut Element, cx: &Cx<'_>) -> Result<(), Error> {
        (**self).write(element, cx)
    }
}

/// The content of an empty element, e.g. a line break.
impl Write for () {
    fn write(&self, _: &mut Element, _: &Cx<'_>) -> Result<(), Error> {
        Ok(())
    }
}

/// Writes the text; some control characters cannot be written in XML at all.
pub(crate) fn write_text(element: &mut Element, text: &str) -> Result<(), Error> {
    if let Some(c) = text.chars().find(|c| !is_xml_char(*c)) {
        return Err(Error::invalid(
            "",
            format!("character {c:?} not allowed in XML"),
        ));
    }
    text.clone_into(&mut element.text);
    Ok(())
}
