//! Reads GAEB XML into the model.

use super::binding::{Binding, Bindings, groups, variant};
use super::tree::{self, Element};
use crate::Error;
use crate::calc::{Amount, Computed, Number};
use crate::model::{Document, Phase, Version};
use crate::rules::Cx;

impl Document {
    /// Reads a GAEB XML document of any version.
    ///
    /// `data` is the content of a file, or its text. The encoding is that of the byte
    /// order mark, UTF-8 if that fits, or else the one named in the XML declaration.
    ///
    /// Only the version and the phase are required. Elements can be in any order, and
    /// unknown ones are ignored. If an element that may occur once is repeated, the
    /// first one counts.
    ///
    /// Errors in the XML are accepted if the content is still clear, e.g. control
    /// characters, which are dropped, or a `&` that is not escaped.
    ///
    /// Totals, VAT, the quantities of takeoffs and all other values that can be
    /// calculated are not taken from the file but calculated, as by
    /// [`calculate`](Self::calculate). Only the amounts of a bid (84) are taken from it.
    ///
    /// White space around texts is dropped, except in formatted text, images, style
    /// sheets and rows of quantity takeoffs.
    ///
    /// # Errors
    ///
    /// If the file is truncated, is not XML or is nested too deeply, its encoding is
    /// unknown or wrong, or the version or phase is missing or unknown.
    pub fn from_xml(data: impl AsRef<[u8]>) -> Result<Self, Error> {
        let root = tree::parse(data.as_ref())?;
        // They come first, because the location of other fields depends on them.
        let version: Version = first(&root, "version")?;
        let phase: Phase = first(&root, "phase")?;
        let mut document = Document::read(&root, &Cx::new(version, phase.code()))?;
        if let (Phase::Bid, Some(bill)) = (phase, &mut document.bill_of_quantities) {
            bill.answers_only = true;
        }
        document.calculate();
        Ok(document)
    }
}

/// Reads a field of the document from wherever any version or phase has it.
fn first<T: Read>(root: &Element, name: &str) -> Result<T, Error> {
    let mut bindings = Document::BINDINGS.iter();
    let binding = bindings.find(|binding| binding.member.name == name);
    let binding = binding.ok_or_else(|| Error::new(name, "missing"))?;
    let cx = Cx::new(Version::V3_4, "");
    match binding.find_anywhere(root, &cx).first() {
        Some(found) => T::read(found, &cx),
        None => T::read_field(binding, root, &cx),
    }
}

/// A type that can be read from an element or attribute. A choice of elements
/// is read from a child.
pub(crate) trait Read: Bindings + Sized {
    fn read(element: &Element, cx: &Cx<'_>) -> Result<Self, Error>;

    /// Whether the element has any content of this type.
    fn present(element: &Element, cx: &Cx<'_>) -> bool {
        let bindings = Self::BINDINGS;
        let is_found = |b: &Binding| !b.find(element, None, cx).is_empty();
        bindings.is_empty() || bindings.iter().any(is_found)
    }

    /// The value without the white space around it, if it is a text.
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
    let found = match binding.path(cx).last() {
        Some(name) if name.starts_with('@') => child.children.iter().find(|c| c.name == *name),
        _ => Some(child),
    };
    binding.read(found.unwrap_or(&Element::default()), &binding.member.cx(cx))
}

/// Reads a value that is spread over the texts of several elements. `values`
/// lists the known combinations of texts, separated by spaces. For an unknown
/// combination the first text decides.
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
        return Err(Error::new(names.join(" "), "missing"));
    };
    let exact = values.iter().find(|(own, _)| *own == texts.join(" "));
    let similar = |(own, _): &&(&str, T)| own.split(' ').next() == Some(first);
    let found = exact.or_else(|| values.iter().find(similar));
    let (_, value) =
        found.ok_or_else(|| Error::new(names[0], format!("unknown value {first:?}")))?;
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
                .map_err(|_| Error::new(binding.label(cx, None), "missing")),
        }
    }
}

impl<T: Read> ReadField for Option<T> {
    type Value = T;
    fn read_field(binding: &Binding, element: &Element, cx: &Cx<'_>) -> Result<Self, Error> {
        let found = binding.find(element, None, cx);
        let read = |e: &&Element| binding.read(e, &binding.member.cx(cx));
        found.first().map(read).transpose()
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
            let known = variant(T::BINDINGS, &text, &inner).is_some();
            return known.then(|| T::read(&text, &inner)).into_iter().collect();
        }
        if matches!(path, [.., "."]) {
            let groups = found.iter().flat_map(|e| groups(T::BINDINGS, e, &inner));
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

impl ReadField for bool {
    type Value = String;
    fn read_field(_: &Binding, _: &Element, _: &Cx<'_>) -> Result<Self, Error> {
        Ok(false)
    }
}

/// Only the amounts of a bid stay as they are read; `calculate` replaces all others.
/// So one that is not a number is no error.
impl<T: ReadField + Default> ReadField for Computed<T> {
    type Value = T::Value;
    fn read_field(binding: &Binding, element: &Element, cx: &Cx<'_>) -> Result<Self, Error> {
        let value = T::read_field(binding, element, cx);
        Ok(Self::new(value.unwrap_or_default()))
    }
}

impl Bindings for Amount {}

impl Read for Amount {
    fn read(element: &Element, _: &Cx<'_>) -> Result<Self, Error> {
        let amount = Number::parse(&element.text).and_then(Number::amount);
        amount.map_err(|_| Error::new("", format!("{:?} is no amount", element.text)))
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

/// An empty element, e.g. a line break.
impl Read for () {
    fn read(_: &Element, _: &Cx<'_>) -> Result<Self, Error> {
        Ok(())
    }
}
