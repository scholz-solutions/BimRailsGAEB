//! Import: reads GAEB XML into the model.

use super::binding::{Binding, Bindings, groups, variant};
use super::tree::{self, Element};
use crate::Error;
use crate::calc::Computed;
use crate::model::{Document, Version};
use crate::rules::{Cx, Holds};

/// Reads a GAEB XML document of any version. Nothing but the version and the
/// phase is required; limits and element order do not matter. Unknown elements
/// are ignored, and of an element that may occur once the first counts.
///
/// Totals, VAT and all other amounts that can be calculated are not read:
/// [`Document::calculate`] does it here.
///
/// White space around texts is dropped, except in formatted text, images,
/// style sheets and rows of quantity takeoffs.
///
/// # Errors
///
/// If the text is not well-formed XML or nested too deeply, or the version or
/// phase is missing or unknown.
pub fn read_str(text: &str) -> Result<Document, Error> {
    let root = tree::parse(text)?;
    let version = version(&root)?;
    let mut document = Document::read(&root, &Cx::new(version, ""))?;
    document.calculate();
    Ok(document)
}

/// The version of a document, read before all else: where the other fields are
/// depends on it. It is in the same place in all versions.
fn version(root: &Element) -> Result<Version, Error> {
    let mut bindings = Document::bindings().iter();
    let binding = bindings.find(|binding| binding.member.name == "version");
    let binding = binding.ok_or_else(|| Error::Missing("version".to_owned()))?;
    Version::read_field(binding, root, &Cx::new(Version::V3_4, ""))
}

/// A type read from an element or attribute, or from a child if it is a
/// choice of elements.
pub(crate) trait Read: Bindings + Sized {
    fn read(element: &Element, cx: &Cx<'_>) -> Result<Self, Error>;

    /// Whether the type has any content in the element.
    fn present(element: &Element, cx: &Cx<'_>) -> bool {
        let bindings = Self::bindings();
        let mut read = bindings
            .iter()
            .filter(|b| b.member.holds != Holds::Computed);
        bindings.is_empty() || read.any(|b| !b.find(element, None, cx).is_empty())
    }

    /// The value without white space around it, if it is a text.
    fn trimmed(self) -> Self {
        self
    }
}

impl Binding {
    fn read<T: Read>(&self, element: &Element, cx: &Cx<'_>) -> Result<T, Error> {
        let value = T::read(element, cx)?;
        Ok(if self.raw { value } else { value.trimmed() })
    }
}

/// Reads the value of the variant `binding` from its element `child`.
pub(crate) fn read_variant<T: Read>(
    binding: &Binding,
    child: &Element,
    cx: &Cx<'_>,
) -> Result<T, Error> {
    let mut found = Some(child);
    for name in binding.path(cx).iter().skip(1) {
        found = found.and_then(|e| e.children.iter().find(|c| c.name == *name));
    }
    binding.read(found.unwrap_or(&Element::default()), &binding.member.cx(cx))
}

/// Reads a value that is written as the texts of several elements, from a list
/// of these texts, separated by spaces, and their values. If not all of them are
/// known, the first text decides.
pub(crate) fn read_texts<T: Copy>(
    element: &Element,
    names: &[&str],
    values: &[(&str, T)],
) -> Result<T, Error> {
    let text = |name: &&str| {
        let found = element.elements().find(|e| e.name == *name);
        found.map_or("", |e| e.text.trim_ascii())
    };
    let texts: Vec<_> = names.iter().map(text).collect();
    let Some(first) = texts.first().filter(|text| !text.is_empty()) else {
        return Err(Error::Missing(names.concat()));
    };
    let exact = values.iter().find(|(own, _)| *own == texts.join(" "));
    let similar = |(own, _): &&(&str, T)| own.split(' ').next() == Some(first);
    let found = exact.or_else(|| values.iter().find(similar));
    let (_, value) = found.ok_or_else(|| Error::InvalidValue((*first).to_owned()))?;
    Ok(*value)
}

/// The type of a field: one value or a container of values.
pub(crate) trait ReadField: Sized {
    type Value: Read;
    fn read_field(binding: &Binding, element: &Element, cx: &Cx<'_>) -> Result<Self, Error>;
}

impl<T: Read> ReadField for T {
    type Value = T;
    fn read_field(binding: &Binding, element: &Element, cx: &Cx<'_>) -> Result<Self, Error> {
        let inner = binding.member.cx(cx);
        match binding.find(element, None, cx).first() {
            Some(found) => binding.read(found, &inner),
            None => T::read(&Element::default(), &inner)
                .map_err(|_| Error::Missing(binding.label(cx, None))),
        }
    }
}

impl<T: Read> ReadField for Option<T> {
    type Value = T;
    fn read_field(binding: &Binding, element: &Element, cx: &Cx<'_>) -> Result<Self, Error> {
        let found = binding.find(element, None, cx);
        let inner = binding.member.cx(cx);
        found.first().map(|e| binding.read(e, &inner)).transpose()
    }
}

impl<T: Read> ReadField for Vec<T> {
    type Value = T;
    fn read_field(binding: &Binding, element: &Element, cx: &Cx<'_>) -> Result<Self, Error> {
        let inner = binding.member.cx(cx);
        let found = binding.find(element, None, cx);
        let path = binding.path(cx);
        if path == ["*"] && found.is_empty() && !element.text.trim_ascii().is_empty() {
            let text = Element {
                text: element.text.trim_ascii().to_owned(),
                ..Element::default()
            };
            let known = variant(T::bindings(), &text, &inner).is_some();
            return known.then(|| T::read(&text, &inner)).into_iter().collect();
        }
        if matches!(path, [.., "."]) {
            let groups = found.iter().flat_map(|e| groups(T::bindings(), e, &inner));
            return groups.map(|group| binding.read(&group, &inner)).collect();
        }
        found.iter().map(|e| binding.read(e, &inner)).collect()
    }
}

impl<T: Read, const N: usize> ReadField for [Option<T>; N] {
    type Value = T;
    fn read_field(binding: &Binding, element: &Element, cx: &Cx<'_>) -> Result<Self, Error> {
        let inner = binding.member.cx(cx);
        let mut out = [const { None }; N];
        for (number, value) in out.iter_mut().enumerate() {
            let found = binding.find(element, Some(number), cx);
            *value = found.first().map(|e| binding.read(e, &inner)).transpose()?;
        }
        Ok(out)
    }
}

/// It follows from the other fields, so it is not read.
impl<T: Default> ReadField for Computed<T> {
    type Value = ();
    fn read_field(_: &Binding, _: &Element, _: &Cx<'_>) -> Result<Self, Error> {
        Ok(Self::default())
    }
}

impl Read for String {
    fn read(element: &Element, _: &Cx<'_>) -> Result<Self, Error> {
        Ok(element.text.clone())
    }

    fn trimmed(self) -> Self {
        self.trim_ascii().to_owned()
    }
}

impl<T: Read> Read for Box<T> {
    fn read(element: &Element, cx: &Cx<'_>) -> Result<Self, Error> {
        T::read(element, cx).map(Self::new)
    }

    fn trimmed(self) -> Self {
        Self::new((*self).trimmed())
    }
}

/// The content of an empty element, e.g. a line break.
impl Read for () {
    fn read(_: &Element, _: &Cx<'_>) -> Result<Self, Error> {
        Ok(())
    }
}
