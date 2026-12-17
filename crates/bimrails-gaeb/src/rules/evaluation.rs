//! Applies the business rules to one document: the rules on single positions
//! to what the translator read from each, every other group to the central
//! model. `registry` lists every rule these checks apply.
use super::{
    BusinessRule, Findings, ITEM_RULES, ITEM_TOTAL, Issue, ObservedItem, PRICE_COMPONENTS, Rule,
    contents, costs,
    digits::{self, Width},
    invoice, numbering, order, structure, sustainability, takeoff, text,
};
use crate::{At, Profile, generated::central, measurement::QtyDeterm};

impl Findings {
    fn active<T>(&self, rules: &'static [Rule<T>]) -> Vec<&'static Rule<T>> {
        rules.iter().filter(|r| r.applies(self.context)).collect()
    }

    // One pass over the positions: a bill of a hundred thousand items does
    // not fit in the CPU cache, and each further pass would read it again.
    // Issues keep the order of one pass per rule group.
    fn items<'a>(&mut self, positions: impl Iterator<Item = &'a ObservedItem>) {
        let context = self.context;
        let item_rules = self.active(ITEM_RULES);
        let total_rules = self.active(std::slice::from_ref(&ITEM_TOTAL));
        let price_rules = self.active(std::slice::from_ref(&PRICE_COMPONENTS));
        let full_rules = self.active(contents::RULES);
        let change_rules = self.active(contents::CHANGE_RULES);
        let mut found: [Vec<Issue>; 5] = Default::default();
        let [items, totals, prices, full, changes] = &mut found;
        for position in positions {
            let facts = &position.facts;
            violations(&change_rules, position.offset, &facts.content, changes);
            if position.is_markup {
                continue;
            }
            violations(&item_rules, position.offset, facts, items);
            if let Some(stated) = &position.total {
                violations(&total_rules, stated.offset, position, totals);
            }
            for (offset, sub) in &position.sub_prices {
                violations(&price_rules, *offset, sub, prices);
            }
            if facts.full_required(context) {
                violations(&full_rules, position.offset, &facts.content, full);
            }
        }
        self.issues.extend(found.into_iter().flatten());
    }
}

fn violations<T>(
    rules: &[&Rule<T>],
    offset: impl Into<At> + Copy,
    facts: &T,
    issues: &mut Vec<Issue>,
) {
    for rule in rules.iter().filter(|r| (r.violated)(facts)) {
        issues.push(Issue::of(offset, rule.meta));
    }
}

/// What a document states apart from its positions, for [`check`].
pub(crate) struct Subject<'a> {
    pub root: Option<&'a central::Root>,
    pub profile: Profile,
    /// The digits of the numbers, as the file wrote them.
    pub widths: &'a [(usize, Width)],
    /// The takeoffs embedded in the bill, where their totals are checked.
    pub takeoffs: Option<&'a QtyDeterm>,
}

/// Every violation in one document, one group of rules after the other.
pub(crate) fn check<'a>(
    subject: &Subject<'_>,
    positions: impl Iterator<Item = &'a ObservedItem>,
) -> Vec<Issue> {
    let profile = subject.profile;
    let mut run = Findings::new(profile.rules());
    run.items(positions);
    if let Some(root) = subject.root {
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
