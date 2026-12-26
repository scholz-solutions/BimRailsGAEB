//! The rules in the `gaeb` annotations: which fields and values a version and
//! phase allow, and the conditions under which a rule applies.

use crate::Version;
use crate::format::Format;

/// What conditions are checked against: the place of a value in the document.
#[derive(Clone, Copy)]
pub(crate) struct Cx<'a> {
    pub(crate) version: Version,
    /// The version whose rules decide what the phase may contain. `Document::convert`
    /// sets it to 3.2 for documents of 3.1, which hardly distinguishes the
    /// phases.
    pub(crate) phases_of: Version,
    /// Code of the phase, e.g. `83`; empty while the phase is still unknown.
    pub(crate) phase: &'static str,
    /// Name of the field or variant that holds the value.
    pub(crate) within: &'static str,
    /// Role of the value, from the annotation `role`.
    pub(crate) role: &'static str,
    /// Whether the version and phase allow the value.
    pub(crate) has_place: bool,
    /// The fields of the struct that have a value.
    pub(crate) fields: &'a [Present<'a>],
}

/// The name of a field that has a value, and its text. Only `notices` gives the text, so
/// only `expected` can ask for it.
pub(crate) type Present<'a> = (&'static str, Option<&'a str>);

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

/// A condition. It holds if one of its clauses does.
pub(crate) type Cond = &'static [Clause];

/// Tests that must all pass. An empty list always passes.
pub(crate) struct Clause {
    /// Ranges of versions, including both ends.
    pub(crate) versions: &'static [(Version, Version)],
    pub(crate) phases: Names,
    pub(crate) within: Names,
    pub(crate) roles: Names,
    /// Fields of the same struct that must have a value, or this text.
    pub(crate) present: &'static [Present<'static>],
    /// Fields of the same struct that must not have a value.
    pub(crate) absent: &'static [&'static str],
}

/// A test of a name: it must be one of `any`, unless that is empty, and none of
/// `none`.
pub(crate) struct Names {
    pub(crate) any: &'static [&'static str],
    pub(crate) none: &'static [&'static str],
}

impl Names {
    pub(crate) const ANY: Self = Self {
        any: &[],
        none: &[],
    };

    /// `means` says whether the first name, which is from the test, stands for the
    /// second one.
    fn hold(&self, name: &str, means: fn(&str, &str) -> bool) -> bool {
        let is_in = |names: &[&str]| names.iter().any(|own| means(own, name));
        (self.any.is_empty() || is_in(self.any)) && !is_in(self.none)
    }
}

/// Whether `own` stands for the phase. The number of a phase stands for its
/// variants too, e.g. `51` for `51.1` and `84` for `84Z`, and `Z` for all phases of
/// a time contract.
fn means_phase(own: &str, phase: &str) -> bool {
    match own {
        "Z" => phase.contains('Z'),
        _ if own.ends_with(|c: char| c.is_ascii_digit()) => phase.starts_with(own),
        _ => phase == own,
    }
}

impl Clause {
    pub(crate) const ALWAYS: Self = Self {
        versions: &[],
        phases: Names::ANY,
        within: Names::ANY,
        roles: Names::ANY,
        present: &[],
        absent: &[],
    };

    pub(crate) fn holds(&self, cx: &Cx<'_>) -> bool {
        let has = |field| cx.fields.iter().find(|(name, _)| *name == field);
        let is_present = |(field, text): &Present<'_>| {
            has(*field).is_some_and(|(_, own)| text.is_none() || own == text)
        };
        self.can_hold(cx)
            && self.present.iter().all(is_present)
            && !self.absent.iter().any(|field| has(*field).is_some())
    }

    /// Like [`holds`](Self::holds), but takes for granted what the clause says about
    /// other fields.
    pub(crate) fn can_hold(&self, cx: &Cx<'_>) -> bool {
        let version = |(from, to): &(Version, Version)| (*from..=*to).contains(&cx.version);
        (self.versions.is_empty() || self.versions.iter().any(version))
            && self.phases.hold(cx.phase, means_phase)
            && self.within.hold(cx.within, str::eq)
            && self.roles.hold(cx.role, str::eq)
    }
}

pub(crate) fn holds(cond: Cond, cx: &Cx<'_>) -> bool {
    cond.iter().any(|clause| clause.holds(cx))
}

/// Values with conditions. The first one whose condition holds applies.
pub(crate) type Valued<T> = &'static [(Clause, T)];

/// The value that applies, if any.
pub(crate) fn value<T: Copy>(rule: Valued<T>, cx: &Cx<'_>) -> Option<T> {
    let mut rule = rule.iter();
    rule.find(|(clause, _)| clause.holds(cx)).map(|(_, v)| *v)
}

/// What the annotations say about a field, or about a variant of a choice.
pub(crate) struct Member {
    pub(crate) name: &'static str,
    /// The value has no element of its own. Its fields keep the `within` and
    /// `role` of the struct that holds it.
    pub(crate) inline: Valued<bool>,
    pub(crate) role: Valued<&'static str>,
    pub(crate) holds: Holds,
    /// Where the field exists.
    pub(crate) only: Cond,
    pub(crate) forbidden: Cond,
    pub(crate) values: Valued<&'static [&'static str]>,
    /// How the text has to look.
    pub(crate) format: Valued<Format>,
    /// Where a file is invalid without the field, or without the text of the variant.
    pub(crate) required: Cond,
    /// Where the bidder has to give the value, although the file is valid without it.
    pub(crate) expected: Cond,
    /// Where the text has no formatting, so that it has no elements in the file.
    pub(crate) plain: Cond,
    /// Whether no two values in a bill of quantities may be the same.
    pub(crate) unique: bool,
    /// How many values are allowed; without a value, any number.
    pub(crate) most: Valued<usize>,
    /// Where the struct makes no sense without the field.
    pub(crate) essential: Cond,
    pub(crate) links: &'static [Link],
}

/// How many values a member holds, or that it is calculated.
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
    /// The context for the values of this field or variant. Inline values and
    /// variants inherit the role; all others start without one.
    pub(crate) fn cx(&self, cx: &Cx<'_>) -> Cx<'static> {
        let is_inline = self.is_inline(cx);
        let inherits = is_inline || self.holds == Holds::Variant;
        let inherited = if inherits { cx.role } else { "" };
        Cx {
            version: cx.version,
            phases_of: cx.phases_of,
            phase: cx.phase,
            within: if is_inline { cx.within } else { self.name },
            role: value(self.role, cx).unwrap_or(inherited),
            has_place: cx.has_place && self.has_place(cx),
            fields: &[],
        }
    }

    /// Whether the value is an identifier, which references can name.
    pub(crate) fn is_id(&self) -> bool {
        matches!(self.format, [(_, Format::Id)])
    }

    /// Whether the value names an identifier.
    pub(crate) fn is_reference(&self) -> bool {
        matches!(self.format, [(_, Format::Reference)])
    }

    pub(crate) fn is_inline(&self, cx: &Cx<'_>) -> bool {
        value(self.inline, cx).unwrap_or_default()
    }

    /// Whether the version and phase allow the field.
    fn has_place(&self, cx: &Cx<'_>) -> bool {
        let phases = &Cx {
            version: cx.phases_of,
            ..*cx
        };
        holds(self.only, cx) && !holds(self.forbidden, cx) && !holds(self.forbidden, phases)
    }

    /// Whether the field accepts the text: if the annotation lists `values`, it
    /// must be one of them, including any white space around it.
    pub(crate) fn lists(&self, text: &str, cx: &Cx<'_>) -> bool {
        value(self.values, cx).is_none_or(|values| values.contains(&text))
    }
}

/// A dependency on other fields of the same struct.
pub(crate) struct Link {
    pub(crate) kind: LinkKind,
    pub(crate) when: Cond,
    pub(crate) others: &'static [usize],
}

pub(crate) enum LinkKind {
    /// At least one of the others must be present.
    Requires,
    /// None of the others may be present.
    Excludes,
}
