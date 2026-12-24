//! Where the values of the model are in the XML.

use std::borrow::Cow;

use super::tree::Element;
use crate::rules::{Cond, Cx, Holds, Member, Valued, value};

/// Where the values of a field, or of a variant of a choice, are.
pub(crate) struct Binding {
    pub(crate) member: &'static Member,
    /// Names of the elements down to the value. The last is a name, `@` and
    /// the name of an attribute, `.` for the element itself, or `*` for its
    /// children by the names of the variants; `#` at the end of a name is the
    /// number of the value.
    pub(crate) path: Valued<&'static [&'static str]>,
    /// White space around the text is kept.
    pub(crate) raw: bool,
    /// Whether the elements above the value are written without it too; a
    /// variant has no value if its text is empty.
    pub(crate) wrapper: bool,
    /// Where a text is written without elements.
    pub(crate) plain: Cond,
    /// The element of the variant may be left out: a text without an element
    /// is read as this one.
    pub(crate) bare: bool,
    /// [`Read::present`](super::read::Read::present) of the type of the value.
    pub(crate) present: fn(&Element, &Cx<'_>) -> bool,
    /// [`Bindings::bindings`] of the type of the value.
    pub(crate) variants: fn() -> &'static [Self],
}

/// The places of the parts of a type, for reading and writing.
pub(crate) trait Bindings {
    /// The fields of a struct or the variants of a choice.
    fn bindings() -> &'static [Binding] {
        &[]
    }
}

impl Bindings for String {}

/// The content of an empty element, e.g. a line break.
impl Bindings for () {}

impl<T: Bindings> Bindings for Box<T> {
    fn bindings() -> &'static [Binding] {
        T::bindings()
    }
}

/// The root element of a document.
pub(crate) trait Root: Bindings {
    const ELEMENT: &'static str;
    /// The namespace, with `{version}` and `{phase}` in place of their numbers.
    const NAMESPACE: Valued<&'static str>;
}

impl Binding {
    pub(crate) fn path(&self, cx: &Cx<'_>) -> &'static [&'static str] {
        value(self.path, cx).unwrap_or_default()
    }

    /// The path as in the XML, for errors; with the number of one of several
    /// values. Elements with numbered names are named after the first one.
    pub(crate) fn label(&self, cx: &Cx<'_>, number: Option<usize>) -> String {
        let path = self.path(cx).join("/");
        // The children have names of their own.
        if let Some(path) = path.strip_suffix(['.', '*']) {
            return path.trim_end_matches('/').to_owned();
        }
        match (path.strip_suffix('#'), number) {
            (Some(path), number) => format!("{path}{}", number.unwrap_or_default() + 1),
            (None, None) => path,
            // Each of several attributes is in an element of its own.
            (None, Some(number)) => match path.rsplit_once("/@") {
                Some((own, attribute)) => format!("{own}[{}]/@{attribute}", number + 1),
                None => format!("{path}[{}]", number + 1),
            },
        }
    }

    /// Whether each value is in an element of its own, even if it is an
    /// attribute.
    pub(crate) fn repeats(&self) -> bool {
        matches!(self.member.holds, Holds::Many | Holds::Variant)
    }

    /// Whether the element has the elements around the values.
    pub(crate) fn is_in(&self, element: &Element, cx: &Cx<'_>) -> bool {
        let wrappers = self
            .path(cx)
            .split_last()
            .map_or(&[][..], |(_, above)| above);
        !below(element, wrappers).is_empty()
    }

    /// The elements with the values in `element`, or with the one of this
    /// number of an array.
    pub(crate) fn find<'e>(
        &self,
        element: &'e Element,
        number: Option<usize>,
        cx: &Cx<'_>,
    ) -> Vec<&'e Element> {
        for (clause, path) in self.path.iter().filter(|(c, _)| c.can_hold(cx)) {
            let found = self.find_at(path, element, number, cx);
            // Where a value is may depend on what else is there; without
            // the right order it may be in the other place too.
            if !found.is_empty() || clause.present.is_empty() {
                return found;
            }
        }
        Vec::new()
    }

    fn find_at<'e>(
        &self,
        path: &[&'static str],
        element: &'e Element,
        number: Option<usize>,
        cx: &Cx<'_>,
    ) -> Vec<&'e Element> {
        let Some((last, wrappers)) = path.split_last() else {
            return Vec::new();
        };
        let mut found = below(element, wrappers);
        let inner = self.member.cx(cx);
        if *last == "." {
            found.retain(|e| (self.present)(e, &inner));
            return found;
        }
        let variants = (self.variants)();
        let matches = |child: &Element| match (last.strip_suffix('#'), number) {
            _ if *last == "*" => variant(variants, child, &inner).is_some(),
            (None, _) => child.name == *last,
            (Some(_), Some(number)) => child.name == numbered(last, number),
            (Some(start), None) => (child.name.strip_prefix(start))
                .is_some_and(|number| number.parse::<usize>().is_ok()),
        };
        let children = found.iter().flat_map(|e| &e.children);
        children.filter(|child| matches(child)).collect()
    }
}

/// The elements down these names.
fn below<'e>(element: &'e Element, names: &[&'static str]) -> Vec<&'e Element> {
    names.iter().fold(vec![element], |found, name| {
        let children = found.iter().flat_map(|e| e.elements());
        children.filter(|child| child.name == *name).collect()
    })
}

/// The name with the number of an array element, e.g. `UPComp1`.
pub(crate) fn numbered(name: &'static str, number: usize) -> Cow<'static, str> {
    match name.strip_suffix('#') {
        Some(name) => format!("{name}{}", number + 1).into(),
        None => name.into(),
    }
}

/// The variant of a choice that the element `child` is.
pub(crate) fn variant(variants: &[Binding], child: &Element, cx: &Cx<'_>) -> Option<usize> {
    if child.is_attribute() {
        return None;
    }
    variants.iter().position(|variant| {
        if child.name.is_empty() {
            variant.bare
        } else {
            (variant.path(cx).first()).is_some_and(|name| child.name == *name)
        }
    })
}

/// Splits the children of `element` into repeated groups of `bindings`. A new
/// group starts where an element comes before the previous one in the
/// struct, or repeats though it is single.
pub(crate) fn groups(bindings: &[Binding], element: &Element, cx: &Cx<'_>) -> Vec<Element> {
    let mut groups: Vec<Element> = Vec::new();
    let mut last = None;
    for child in element.elements() {
        let position = bindings.iter().position(|binding| match binding.path(cx) {
            ["*"] => variant((binding.variants)(), child, &binding.member.cx(cx)).is_some(),
            path => path.first().is_some_and(|name| child.name == *name),
        });
        let Some(at) = position else { continue };
        let is_single = bindings[at].member.holds != Holds::Many;
        if last.is_none_or(|last| at < last || (at == last && is_single)) {
            groups.push(Element::new(element.name.clone()));
        }
        last = Some(at);
        if let Some(group) = groups.last_mut() {
            group.children.push(child.clone());
        }
    }
    groups
}
