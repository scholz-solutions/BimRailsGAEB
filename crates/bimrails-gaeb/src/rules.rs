//! Business rules of the Fachdokumentation, checked on the central model.
//!
//! Every rule is one row of `rules/rules.tsv`, which `build.rs` turns into a
//! constant of [`generated`], and it is judged in exactly one place of the
//! module of its group. A group has a function `check` that walks the
//! central model once when a document is checked and writes what it finds
//! into [`Findings`]; nothing of the walk is kept. A rule takes one of two
//! forms:
//!
//! - Where several rules judge the same subject, each is a row of a table
//!   of [`Rule<T>`], and the walk hands every subject to the table with
//!   [`Findings::check`]. `T` is a type of the central model or a view that
//!   borrows from it, such as an item with the item it refers to.
//! - Where a finding belongs to one rule and the walk itself knows it, such
//!   as a key that occurs twice or a sum that differs, the walk reports the
//!   rule with [`Findings::report`].
//!
//! Both leave out a rule that does not apply to the version and phase of
//! the document. A new rule is a new row of `rules.tsv` and a new row of a
//! table or a new report; no other rule changes.
//!
//! The pair checks such as `Award::check_bid` compare two documents in the
//! modules of their family.
pub(super) mod costs;
pub(super) mod digits;
mod evaluation;
pub(crate) use evaluation::{Subject, check, check_edit};
pub(super) mod invoice;
pub(super) mod items;
pub(super) mod numbering;
pub(super) mod order;
pub(super) mod structure;
pub(super) mod sustainability;
pub(super) mod takeoff;
pub(super) mod text;
use crate::{At, Version};
pub(super) use generated::ORDINARY_BILLS;

#[derive(Clone, Debug)]
pub(crate) struct Issue {
    pub code: &'static str,
    pub offset: crate::At,
    pub message: String,
    pub source: &'static str,
    pub severity: crate::Severity,
}

impl Issue {
    pub(crate) fn new(
        offset: impl Into<crate::At>,
        code: &'static str,
        detail: &str,
        source: &'static str,
    ) -> Self {
        Self {
            offset: offset.into(),
            code,
            message: detail.into(),
            source,
            severity: crate::Severity::Error,
        }
    }

    // A violation of a registered rule found in a comparison; `detail` names
    // what differs.
    pub(crate) fn found(offset: impl Into<crate::At>, rule: &BusinessRule, detail: &str) -> Self {
        Self {
            severity: rule.severity,
            ..Self::new(offset, rule.code, detail, rule.source)
        }
    }

    // A violation of a registered rule, with the severity of its source.
    pub(crate) fn of(offset: impl Into<crate::At>, rule: &BusinessRule) -> Self {
        Self {
            severity: rule.severity,
            ..Self::new(offset, rule.code, rule.message, rule.source)
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct RuleContext {
    pub phase: crate::Phase,
    version: Version,
}

impl RuleContext {
    pub(crate) const fn new(phase: crate::Phase, version: Version) -> Self {
        Self { phase, version }
    }
}

/// A registered business rule: identifier, GAEB or BVBS reference and scope.
///
/// [`Document::check_rules`](crate::Document::check_rules) reports a
/// violation with [`code`](Self::code) and [`source`](Self::source). Pair
/// checks such as `Award::check_bid` apply further rules that are listed here
/// too. Several entries may share a code when the scope or the reference
/// differs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BusinessRule {
    code: &'static str,
    source: &'static str,
    message: &'static str,
    severity: crate::Severity,
    versions: &'static [Version],
    phases: &'static [crate::Phase],
}

impl BusinessRule {
    /// Whether the rule covers the version and phase of a document.
    pub(crate) fn applies(&self, context: RuleContext) -> bool {
        self.phases.contains(&context.phase) && self.versions.contains(&context.version)
    }

    /// Diagnostic code reported for a violation.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        self.code
    }

    /// GAEB or BVBS reference (Fundstelle) of the rule.
    #[must_use]
    pub const fn source(&self) -> &'static str {
        self.source
    }

    /// Description of a violation.
    #[must_use]
    pub const fn message(&self) -> &'static str {
        self.message
    }

    /// Error for a mandatory rule, hint for a recommendation, as the
    /// reference states it.
    #[must_use]
    pub const fn severity(&self) -> crate::Severity {
        self.severity
    }

    /// DA XML versions the rule applies to.
    #[must_use]
    pub const fn versions(&self) -> &'static [Version] {
        self.versions
    }

    /// Exchange phases the rule applies to.
    pub fn phases(&self) -> impl ExactSizeIterator<Item = crate::Phase> + use<> {
        self.phases.iter().copied()
    }
}

/// Returns every registered business rule.
#[must_use]
pub fn business_rules() -> Vec<BusinessRule> {
    evaluation::registry()
}

/// Rule metadata generated by `build.rs` from `rules/rules.tsv` and `rules/phases.tsv`.
pub(crate) mod generated {
    include!(concat!(env!("OUT_DIR"), "/rules.rs"));
}

pub(crate) struct Rule<T> {
    pub meta: &'static BusinessRule,
    violated: fn(&T) -> bool,
}

impl<T> Rule<T> {
    pub(super) fn applies(&self, profile: RuleContext) -> bool {
        self.meta.applies(profile)
    }

    pub(crate) fn rejects(&self, profile: RuleContext, facts: &T) -> bool {
        self.applies(profile) && (self.violated)(facts)
    }
}

/// A violation a comparison of two documents found: where, and of which rule.
pub(crate) type Finding = (At, &'static BusinessRule);

/// The violations found in one document, in the order they are found.
pub(crate) struct Findings {
    context: RuleContext,
    issues: Vec<Issue>,
}

impl Findings {
    pub(crate) const fn new(context: RuleContext) -> Self {
        Self {
            context,
            issues: Vec::new(),
        }
    }

    /// Note a violation of `rule`, unless the rule does not apply to the document.
    pub(crate) fn report(&mut self, at: impl Into<At>, rule: &BusinessRule) {
        if rule.applies(self.context) {
            self.issues.push(Issue::of(at, rule));
        }
    }

    /// Note every rule of a table that applies to the document and that `subject` violates.
    pub(crate) fn check<T>(&mut self, rules: &[Rule<T>], at: impl Into<At> + Copy, subject: &T) {
        for rule in rules.iter().filter(|r| r.rejects(self.context, subject)) {
            self.issues.push(Issue::of(at, rule.meta));
        }
    }

    /// The number of violations so far, to name a range of them later.
    pub(crate) const fn len(&self) -> usize {
        self.issues.len()
    }

    /// Put the violations found since `start` in document order. Those of
    /// one place keep the order they were found in.
    pub(crate) fn sort_from(&mut self, start: usize) {
        if let Some(found) = self.issues.get_mut(start..) {
            found.sort_by_key(|issue| issue.offset);
        }
    }

    /// An empty collection for the same document, to add with [`Self::append`]
    /// once its place in the order is reached.
    pub(crate) const fn fresh(&self) -> Self {
        Self::new(self.context)
    }

    pub(crate) fn append(&mut self, mut later: Self) {
        self.issues.append(&mut later.issues);
    }

    pub(crate) fn into_issues(self) -> Vec<Issue> {
        self.issues
    }
}
