//! The rules of the `gaeb` annotations: where a version and phase have a place
//! for a value of the model, and the conditions under which a rule holds.

use crate::Version;

/// Where a value of the model is; conditions depend on it.
#[derive(Clone, Copy)]
pub(crate) struct Cx<'a> {
    pub(crate) version: Version,
    /// The version that says what belongs to a phase.
    pub(crate) phases_of: Version,
    /// Code of the phase; empty while it is not known.
    pub(crate) phase: &'static str,
    /// Name of the field or variant the value belongs to.
    pub(crate) within: &'static str,
    /// Role of the value, from the annotation `role`.
    pub(crate) role: &'static str,
    /// Whether the version and phase have a place for the value.
    pub(crate) has_place: bool,
    /// The fields of the struct that have a value.
    pub(crate) fields: &'a [&'static str],
}

impl Cx<'_> {
    /// The context of a whole document.
    pub(crate) fn new(version: Version, phase: &'static str) -> Self {
        Self {
            version,
            phases_of: version,
            phase,
            within: "",
            role: "",
            has_place: true,
            fields: &[],
        }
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
    /// Fields of the same struct that have a value.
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

    pub(crate) fn holds(&self, cx: &Cx<'_>) -> bool {
        self.can_hold(cx) && self.present.iter().all(|field| cx.fields.contains(field))
    }

    /// Whether the clause holds if the fields it needs have a value.
    pub(crate) fn can_hold(&self, cx: &Cx<'_>) -> bool {
        let version = |(from, to): &(Version, Version)| (*from..=*to).contains(&cx.version);
        (self.versions.is_empty() || self.versions.iter().any(version))
            && self.phases.hold(cx.phase)
            && self.within.hold(cx.within)
            && self.roles.hold(cx.role)
    }
}

/// Whether the condition holds.
pub(crate) fn holds(cond: Cond, cx: &Cx<'_>) -> bool {
    cond.iter().any(|clause| clause.holds(cx))
}

/// Values with their conditions; the first that holds applies.
pub(crate) type Valued<T> = &'static [(Clause, T)];

/// The value that applies, if any.
pub(crate) fn value<T: Copy>(rule: Valued<T>, cx: &Cx<'_>) -> Option<T> {
    let mut rule = rule.iter();
    rule.find(|(clause, _)| clause.holds(cx)).map(|(_, v)| *v)
}

/// What the model says about a field, or about a variant of a choice.
pub(crate) struct Member {
    pub(crate) name: &'static str,
    /// The value is a part of what the field belongs to: conditions see its
    /// fields as if they were there.
    pub(crate) inline: bool,
    pub(crate) role: Valued<&'static str>,
    pub(crate) holds: Holds,
    pub(crate) rules: Rules,
}

/// What a member stands for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Holds {
    /// A field that always has a value.
    Always,
    /// A field with at most one value.
    One,
    /// A field with several values.
    Many,
    /// A variant of a choice.
    Variant,
    /// A field that is calculated.
    Computed,
}

impl Member {
    /// The context of the values of this field or variant. The role stays
    /// within parts and variants; other values lose it.
    pub(crate) fn cx(&self, cx: &Cx<'_>) -> Cx<'static> {
        let inherits = self.inline || self.holds == Holds::Variant;
        let inherited = if inherits { cx.role } else { "" };
        Cx {
            version: cx.version,
            phases_of: cx.phases_of,
            phase: cx.phase,
            within: if self.inline { cx.within } else { self.name },
            role: value(self.role, cx).unwrap_or(inherited),
            has_place: cx.has_place && self.rules.has_place(cx),
            fields: &[],
        }
    }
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
    /// Whether the version and phase have the field.
    fn has_place(&self, cx: &Cx<'_>) -> bool {
        let phases = &Cx {
            version: cx.phases_of,
            ..*cx
        };
        holds(self.only, cx) && !holds(self.forbidden, cx) && !holds(self.forbidden, phases)
    }

    /// Whether a text is one of the `values`, if there are any. Like all texts
    /// it keeps the white space around it.
    pub(crate) fn lists(&self, text: &str, cx: &Cx<'_>) -> bool {
        value(self.values, cx).is_none_or(|values| values.contains(&text))
    }
}
