//! The rules of the `gaeb` annotations: where a version and phase have a place
//! for a value, and the conditions under which a rule holds.

use crate::Version;
use crate::xml::Element;

/// Where a value is read or written; conditions depend on it.
#[derive(Clone, Copy)]
pub(crate) struct Cx<'a> {
    pub(crate) version: Version,
    /// Code of the phase; empty when reading, where no rule applies.
    pub(crate) phase: &'a str,
    /// Name of the element the value belongs to.
    pub(crate) within: &'a str,
    /// Role of the element, from the annotation `role`.
    pub(crate) role: &'static str,
    /// Whether the version and phase have a place for the element.
    pub(crate) has_place: bool,
    /// Whether white space around a text is kept when reading.
    pub(crate) raw: bool,
}

impl<'a> Cx<'a> {
    /// The context of a whole document.
    pub(crate) fn new(version: Version, phase: &'a str) -> Self {
        Self {
            version,
            phase,
            within: "",
            role: "",
            has_place: true,
            raw: false,
        }
    }

    /// The context of the fields of the element `within`.
    pub(crate) fn at<'b>(&self, within: &'b str) -> Cx<'b>
    where
        'a: 'b,
    {
        Cx { within, ..*self }
    }
}

/// The alternatives of a condition; it holds if one of them does.
pub(crate) type Cond = &'static [Clause];

/// Tests that all have to hold; an empty list tests nothing.
pub(crate) struct Clause {
    /// Ranges of versions, both ends included.
    pub(crate) versions: &'static [(Version, Version)],
    pub(crate) phases: Names,
    pub(crate) within: Names,
    pub(crate) roles: Names,
    /// Child elements that are present.
    pub(crate) present: &'static [&'static str],
}

/// Names of which one has to match, and names of which none may match.
pub(crate) struct Names {
    pub(crate) any: &'static [&'static str],
    pub(crate) none: &'static [&'static str],
}

impl Names {
    pub(crate) const ANY: Self = Self {
        any: &[],
        none: &[],
    };

    fn hold(&self, name: &str) -> bool {
        (self.any.is_empty() || self.any.contains(&name)) && !self.none.contains(&name)
    }
}

impl Clause {
    pub(crate) const ALWAYS: Self = Self {
        versions: &[],
        phases: Names::ANY,
        within: Names::ANY,
        roles: Names::ANY,
        present: &[],
    };

    pub(crate) fn holds(&self, element: &Element, cx: &Cx<'_>) -> bool {
        let version = |(from, to): &(Version, Version)| (*from..=*to).contains(&cx.version);
        (self.versions.is_empty() || self.versions.iter().any(version))
            && self.phases.hold(cx.phase)
            && self.within.hold(cx.within)
            && self.roles.hold(cx.role)
            && (self.present.iter()).all(|name| element.elements().any(|c| c.name == *name))
    }
}

/// Whether the condition holds for `element`.
pub(crate) fn holds(cond: Cond, element: &Element, cx: &Cx<'_>) -> bool {
    cond.iter().any(|clause| clause.holds(element, cx))
}

/// Values with their conditions; the first that holds applies.
pub(crate) type Valued<T> = &'static [(Clause, T)];

/// The value that applies to `element`, if any.
pub(crate) fn value<T: Copy>(rule: Valued<T>, element: &Element, cx: &Cx<'_>) -> Option<T> {
    rule.iter()
        .find(|(clause, _)| clause.holds(element, cx))
        .map(|(_, value)| *value)
}

/// A value that the version or phase does not allow.
pub(crate) fn value_not_allowed(text: &str) -> String {
    format!("value {text:?} not allowed in this version or phase")
}

/// Where a field, or a variant of a choice, has a place.
pub(crate) struct Rules {
    /// Where the field exists.
    pub(crate) only: Cond,
    pub(crate) forbidden: Cond,
    pub(crate) values: Valued<&'static [&'static str]>,
    pub(crate) links: &'static [Link],
}

/// How a field depends on other fields of its struct.
pub(crate) struct Link {
    pub(crate) kind: LinkKind,
    pub(crate) when: Cond,
    pub(crate) others: &'static [usize],
}

#[derive(PartialEq, Eq)]
pub(crate) enum LinkKind {
    /// One of the others is present too.
    Requires,
    /// None of the others is present too.
    Excludes,
}

impl Rules {
    pub(crate) const NONE: Self = Self {
        only: &[Clause::ALWAYS],
        forbidden: &[],
        values: &[],
        links: &[],
    };

    /// Whether the version and phase have the field.
    pub(crate) fn has_place(&self, element: &Element, cx: &Cx<'_>) -> bool {
        holds(self.only, element, cx) && !holds(self.forbidden, element, cx)
    }

    /// Whether a text is one of the `values`, if there are any. Like all texts
    /// it keeps the white space around it.
    pub(crate) fn lists(&self, text: &str, element: &Element, cx: &Cx<'_>) -> bool {
        value(self.values, element, cx).is_none_or(|values| values.contains(&text))
    }
}
