//! Where the values of the model are located in the XML.

use std::borrow::Cow;

use super::tree::Element;
use crate::rules::{Cx, Holds, Member, Valued, value};

/// Where the values of a field, or of a variant of a choice, are located.
#[expect(clippy::struct_excessive_bools, reason = "flags of the annotations")]
pub(crate) struct Binding {
    pub(crate) member: &'static Member,
    /// Names of the elements that lead to the value. The last one can also be:
    ///
    /// - `@` and the name of an attribute
    /// - `.` for the element itself
    /// - `*` for its children, named by the variants, and what is in children that
    ///   only group others, e.g. `MastAgrItems`
    ///
    /// A `#` at the end of a name stands for the number of the value.
    pub(crate) path: Valued<&'static [&'static str]>,
    /// White space around the text is kept.
    pub(crate) raw: bool,
    /// The elements above the value are written even without a value. For a
    /// variant, an empty text counts as no value.
    pub(crate) wrapper: bool,
    /// Another field writes the text, and this one is only read from it.
    pub(crate) shared: bool,
    /// Name of the element in front of which the value is written, if there is
    /// one.
    pub(crate) before: Valued<&'static str>,
    /// The element of the variant is optional: a text without an element is
    /// read as this variant.
    pub(crate) bare: bool,
    /// [`Bindings::BINDINGS`] of the type of the value. A function, because a value
    /// can contain others of its own type.
    pub(crate) variants: fn() -> &'static [Self],
}

/// The locations of the parts of a type, for reading and writing.
pub(crate) trait Bindings {
    /// The fields of a struct or the variants of a choice.
    const BINDINGS: &'static [Binding] = &[];
}

impl Bindings for String {}

impl<T: Bindings> Bindings for Box<T> {
    const BINDINGS: &'static [Binding] = T::BINDINGS;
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
        let mut is_in = false;
        if let Some((_, wrappers)) = self.path(cx).split_last() {
            below(element, wrappers, &mut |_| is_in = true);
        }
        is_in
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
        let mut found = Vec::new();
        below(element, wrappers, &mut |holder| {
            // Evaluated only where it is needed, because that takes time.
            let inner = || self.member.cx(cx);
            let children = holder.children.iter();
            match (*last, last.strip_suffix('#'), number) {
                (".", ..) => {
                    let (bindings, inner) = ((self.variants)(), inner());
                    let is_found = |b: &Self| !b.find(holder, None, &inner).is_empty();
                    if bindings.is_empty() || bindings.iter().any(is_found) {
                        found.push(holder);
                    }
                }
                ("*", ..) => {
                    let (variants, inner) = ((self.variants)(), inner());
                    let is_known = |e: &&Element| variant(variants, e, &inner).is_some();
                    for child in children {
                        if is_known(&child) {
                            found.push(child);
                        } else if is_group(variants, child, &inner) {
                            found.extend(child.elements().filter(is_known));
                        }
                    }
                }
                (_, Some(start), None) => found.extend(children.filter(|e| {
                    let number = e.name.strip_prefix(start);
                    number.is_some_and(|number| number.parse::<usize>().is_ok())
                })),
                (name, ..) => {
                    let name = numbered(name, number.unwrap_or_default());
                    found.extend(children.filter(|e| e.name == name));
                }
            }
        });
        found
    }
}

/// The elements of a path, without an attribute at its end.
pub(crate) fn elements(path: &'static [&'static str]) -> &'static [&'static str] {
    match path {
        [elements @ .., last] if last.starts_with('@') => elements,
        _ => path,
    }
}

/// Calls `each` for the elements reached by following `names` down from `element`.
pub(crate) fn below<'e>(element: &'e Element, names: &[&str], each: &mut dyn FnMut(&'e Element)) {
    match names {
        [] => each(element),
        [name, names @ ..] => (element.elements())
            .filter(|child| child.name == *name)
            .for_each(|child| below(child, names, each)),
    }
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
            (elements(variant.path(cx)).last()).is_some_and(|name| child.name == *name)
        }
    })
}

/// Whether the element `child` only groups elements that stand for variants.
fn is_group(variants: &[Binding], child: &Element, cx: &Cx<'_>) -> bool {
    let mut paths = variants.iter().map(|variant| elements(variant.path(cx)));
    paths.any(|path| matches!(path, [group, _] if child.name == *group))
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
