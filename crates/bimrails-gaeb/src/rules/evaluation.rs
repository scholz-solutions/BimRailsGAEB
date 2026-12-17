//! Applies the business rules to one document, one group after the other.
//! `registry` lists every rule these checks apply.
use super::{
    BusinessRule, Findings, Issue, costs,
    digits::{self, Width},
    invoice, items, numbering, order, structure, sustainability, takeoff, text,
};
use crate::{Profile, generated::central, measurement::QtyDeterm};

/// A document and what its central model does not say, for [`check`].
pub(crate) struct Subject<'a> {
    pub root: Option<&'a central::Root>,
    pub profile: Profile,
    /// Whether the calculations of the family can read the bill, so that
    /// the totals of its items are compared with their prices.
    pub totals: bool,
    /// The digits of the numbers, as the file wrote them.
    pub widths: &'a [(usize, Width)],
    /// The takeoffs embedded in the bill, where their totals are checked.
    pub takeoffs: Option<&'a QtyDeterm>,
}

/// Every violation in one document, one group of rules after the other.
pub(crate) fn check(subject: &Subject<'_>) -> Vec<Issue> {
    let profile = subject.profile;
    let mut run = Findings::new(profile.rules());
    if let Some(root) = subject.root {
        items::check(root, profile, subject.totals, &mut run);
        numbering::check(root, profile, &mut run);
        costs::check(root, profile, &mut run);
        invoice::check(root, profile, &mut run);
        order::check(root, profile, &mut run);
        structure::check(root, profile, &mut run);
        text::check(root, profile, &mut run);
        takeoff::check(root, profile, &mut run);
        sustainability::check(root, profile, &mut run);
    }
    for (offset, width) in subject.widths {
        run.check(digits::RULES, *offset, width);
    }
    if let Some(takeoffs) = subject.takeoffs {
        takeoff::totals(takeoffs, &mut run);
    }
    run.into_issues()
}

/// The violations an edit must not add: of the rules on the OZ and on
/// references, and of GAEB 3.1 §5.4 Totals 2 for category taxes.
pub(crate) fn check_edit(root: &central::Root, profile: Profile) -> Vec<Issue> {
    let mut run = Findings::new(profile.rules());
    numbering::check(root, profile, &mut run);
    structure::check(root, profile, &mut run);
    let mut issues = run.into_issues();
    issues.retain(|d| {
        d.code.starts_with("oz.") || d.code.starts_with("ref.") || d.code == "total.category-tax"
    });
    issues
}

// Every row of the rule table, whether a single document or a pair check
// applies it.
pub(super) fn registry() -> Vec<BusinessRule> {
    super::generated::ALL.iter().map(|rule| **rule).collect()
}
