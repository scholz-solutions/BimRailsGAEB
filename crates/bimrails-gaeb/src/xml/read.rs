//! Reads GAEB XML into the model.

use super::binding::{Binding, Bindings, groups, variant};
use super::tree::{self, Element};
use crate::Error;
use crate::calc::{Amount, Compare, Computed, Figure, Number};
use crate::model::{Document, DocumentKind, Version};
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
    /// [`calculate`](Self::calculate). [`notices`](Self::notices) says where the file
    /// states something else. If an item has a total and a unit price but no
    /// quantity, as in most bids, its quantity is calculated from them.
    ///
    /// White space around texts is dropped, except in formatted text, images, style
    /// sheets and rows of quantity takeoffs.
    ///
    /// # Errors
    ///
    /// If the file is truncated, is not XML or is nested too deeply, its encoding is
    /// unknown or wrong, or the version or kind is missing or unknown.
    pub fn from_xml(data: impl AsRef<[u8]>) -> Result<Self, Error> {
        let root = tree::parse(data.as_ref())?;
        // They come first, because the location of other fields depends on them.
        let version: Version = first(&root, "version")?;
        let kind: DocumentKind = first(&root, "kind")?;
        let mut document = Document::read(&root, &Cx::new(version, kind.code()))?;
        document.derive_from_totals();
        document.calculate();
        document.compare_with_file();
        Ok(document)
    }
}

/// Reads a field of the document from wherever any version or kind has it.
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
        // Not `collect`, which would reserve space for four values. Most lists are texts
        // with a single part, so this would take much of the memory of a document.
        let mut values = Self::with_capacity(found.len());
        for element in found {
            values.push(binding.read(element, &inner)?);
        }
        Ok(values)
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

/// `calculate` replaces them, so one that is not a number is no error.
impl<T: ReadField + Compare> ReadField for Computed<T> {
    type Value = T::Value;
    fn read_field(binding: &Binding, element: &Element, cx: &Cx<'_>) -> Result<Self, Error> {
        let value = T::read_field(binding, element, cx);
        Ok(Self::stated(value.unwrap_or_default()))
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

impl Bindings for Figure {}

impl Read for Figure {
    fn read(element: &Element, _: &Cx<'_>) -> Result<Self, Error> {
        let text = element.text.trim_ascii();
        Ok(Self(Computed::stated(text.to_owned())))
    }
}

impl<T: Read> Read for Box<T> {
    fn read(element: &Element, cx: &Cx<'_>) -> Result<Self, Error> {
        T::read(element, cx).map(Self::new)
    }
}
