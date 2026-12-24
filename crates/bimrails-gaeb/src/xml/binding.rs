//! Where the values of the model are located in the XML.

use std::borrow::Cow;

use super::tree::Element;
use crate::rules::{Cond, Cx, Holds, Member, Valued, value};

/// Where the values of a field, or of a variant of a choice, are located.
pub(crate) struct Binding {
    pub(crate) member: &'static Member,
    /// Names of the elements that lead to the value. The last one can also be:
    ///
    /// - `@` and the name of an attribute
    /// - `.` for the element itself
    /// - `*` for its children, named by the variants
    ///
    /// A `#` at the end of a name stands for the number of the value.
    pub(crate) path: Valued<&'static [&'static str]>,
    /// White space around the text is kept.
    pub(crate) raw: bool,
    /// The elements above the value are written even without a value. For a
    /// variant, an empty text counts as no value.
    pub(crate) wrapper: bool,
    /// Name of the element in front of which the value is written, if there is
    /// one.
    pub(crate) before: Valued<&'static str>,
    /// Where the text is written without elements inside it.
    pub(crate) plain: Cond,
    /// The element of the variant is optional: a text without an element is
    /// read as this variant.
    pub(crate) bare: bool,
    /// [`Read::present`](super::read::Read::present) of the type of the value.
    pub(crate) present: fn(&Element, &Cx<'_>) -> bool,
    /// [`Bindings::bindings`] of the type of the value.
    pub(crate) variants: fn() -> &'static [Self],
}

/// The locations of the parts of a type, for reading and writing.
pub(crate) trait Bindings {
    /// The fields of a struct or the variants of a choice.
    fn bindings() -> &'static [Binding] {
        &[]
    }
}

impl Bindings for String {}

/// An empty element, e.g. a line break.
impl Bindings for () {}

impl<T: Bindings> Bindings for Box<T> {
    fn bindings() -> &'static [Binding] {
        T::bindings()
    }
}

impl Binding {
    pub(crate) fn path(&self, cx: &Cx<'_>) -> &'static [&'static str] {
        value(self.path, cx).unwrap_or_default()
    }

    /// The path as in the XML, for error messages. `number` is the index of the
    /// value if there can be several. An element with a numbered name is named
    /// after the first one if `number` is missing.
    pub(crate) fn label(&self, cx: &Cx<'_>, number: Option<usize>) -> String {
        let path = self.path(cx).join("/");
        // The children add their own names.
        if let Some(path) = path.strip_suffix(['.', '*']) {
            return path.trim_end_matches('/').to_owned();
        }
        match (path.strip_suffix('#'), number) {
            (Some(path), number) => format!("{path}{}", number.unwrap_or_default() + 1),
            (None, None) => path,
            // Each attribute has an element of its own, which gets the number.
            (None, Some(number)) => match path.rsplit_once("/@") {
                Some((own, attribute)) => format!("{own}[{}]/@{attribute}", number + 1),
                None => format!("{path}[{}]", number + 1),
            },
        }
    }

    /// Whether the elements around the values exist.
    pub(crate) fn is_in(&self, element: &Element, cx: &Cx<'_>) -> bool {
        let wrappers = self
            .path(cx)
            .split_last()
            .map_or(&[][..], |(_, above)| above);
        !below(element, wrappers).is_empty()
    }

    /// The elements that hold the values in `element`, or only the one with
    /// this index in an array.
    pub(crate) fn find<'e>(
        &self,
        element: &'e Element,
        number: Option<usize>,
        cx: &Cx<'_>,
    ) -> Vec<&'e Element> {
        for (clause, path) in self.path.iter().filter(|(c, _)| c.can_hold(cx)) {
            let found = self.find_at(path, element, number, cx);
            // `can_hold` takes for granted that the fields in `present` have a
            // value. If nothing is found here, that may be wrong, so the next
            // place is tried.
            if !found.is_empty() || clause.present.is_empty() {
                return found;
            }
        }
        Vec::new()
    }

    /// The elements that hold the values in `element`, in the first place that
    /// has any, whatever its condition.
    pub(crate) fn find_anywhere<'e>(&self, element: &'e Element, cx: &Cx<'_>) -> Vec<&'e Element> {
        let mut found = (self.path.iter()).map(|(_, path)| self.find_at(path, element, None, cx));
        found.find(|found| !found.is_empty()).unwrap_or_default()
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

/// The elements reached by following `names` down from `element`.
fn below<'e>(element: &'e Element, names: &[&'static str]) -> Vec<&'e Element> {
    names.iter().fold(vec![element], |found, name| {
        let children = found.iter().flat_map(|e| e.elements());
        children.filter(|child| child.name == *name).collect()
    })
}

/// Replaces the `#` in the name of an array element by its number, e.g.
/// `UPComp1`.
pub(crate) fn numbered(name: &'static str, number: usize) -> Cow<'static, str> {
    match name.strip_suffix('#') {
        Some(name) => format!("{name}{}", number + 1).into(),
        None => name.into(),
    }
}

/// The index of the variant that the element `child` stands for.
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
/// group starts when an element belongs to an earlier field than the one before
/// it, or when a field with a single value repeats.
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
