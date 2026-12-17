//! Applies the business rules active for a `RuleContext` to the observations of one document.
//! `registry` lists every rule these checks apply.
use super::{
    BusinessRule, ITEM_RULES, ITEM_TOTAL, Issue, ObservedItem, PRICE_COMPONENTS, Rule, RuleContext,
    contents, costs, digits, invoice, numbering, order, structure, sustainability, takeoff, text,
};
use crate::At;

#[derive(Debug, Default)]
pub(crate) struct Observations {
    pub widths: Vec<(usize, digits::Width)>,
    pub costs: Vec<(At, costs::Observation)>,
    pub invoice: Vec<(At, invoice::Observation)>,
    pub order: Vec<(At, order::Observation)>,
    pub structure: Vec<(At, structure::Observation)>,
    pub sustainability: Vec<(At, sustainability::Observation)>,
    pub takeoffs: Vec<(At, takeoff::Observation)>,
    pub texts: Vec<(At, text::Observation)>,
    pub masks: Vec<numbering::Mask>,
}

struct Evaluation {
    context: RuleContext,
    issues: Vec<Issue>,
}

fn located<A: Copy + Into<At>, T>(entries: &[(A, T)]) -> impl Iterator<Item = (At, &T)> {
    entries.iter().map(|(at, value)| ((*at).into(), value))
}

impl Evaluation {
    fn new(context: RuleContext) -> Self {
        Self {
            context,
            issues: Vec::new(),
        }
    }

    fn active<T>(&self, rules: &'static [Rule<T>]) -> Vec<&'static Rule<T>> {
        rules.iter().filter(|r| r.applies(self.context)).collect()
    }

    fn apply<'a, T: 'static>(
        &mut self,
        rules: &'static [Rule<T>],
        entries: impl Iterator<Item = (At, &'a T)>,
    ) {
        let active = self.active(rules);
        if active.is_empty() {
            return;
        }
        for (offset, facts) in entries {
            violations(&active, offset, facts, &mut self.issues);
        }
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

    fn numbering(&mut self, masks: &[numbering::Mask]) {
        self.apply(
            numbering::MASK_RULES,
            masks.iter().map(|m| (m.offset.into(), m)),
        );
        self.apply(
            numbering::DEPTH_RULES,
            masks.iter().flat_map(|m| located(&m.depths)),
        );
        self.apply(
            numbering::CATEGORY_RULES,
            masks
                .iter()
                .flat_map(|m| &m.categories)
                .map(|c| (c.offset.into(), c)),
        );
        self.apply(
            numbering::POSITION_RULES,
            masks
                .iter()
                .flat_map(|m| &m.positions)
                .map(|p| (p.offset.into(), p)),
        );
    }
}

fn violations<T>(
    rules: &[&Rule<T>],
    offset: impl Into<At> + Copy,
    facts: &T,
    issues: &mut Vec<Issue>,
) {
    for rule in rules.iter().filter(|r| (r.violated)(facts)) {
        issues.push(Issue::new(
            offset,
            rule.meta.code,
            rule.meta.message,
            rule.meta.source,
        ));
    }
}

impl Observations {
    pub(crate) fn check<'a>(
        &self,
        context: RuleContext,
        positions: impl Iterator<Item = &'a ObservedItem> + Clone,
    ) -> Vec<Issue> {
        let mut run = Evaluation::new(context);
        run.items(positions);
        run.numbering(&self.masks);
        run.apply(costs::RULES, located(&self.costs));
        run.apply(invoice::RULES, located(&self.invoice));
        run.apply(order::RULES, located(&self.order));
        run.apply(structure::RULES, located(&self.structure));
        run.apply(text::RULES, located(&self.texts));
        run.apply(takeoff::RULES, located(&self.takeoffs));
        run.apply(sustainability::RULES, located(&self.sustainability));
        run.apply(digits::RULES, located(&self.widths));
        run.issues
    }

    // Rules an edit must not newly violate: OZ, element references and
    // GAEB 3.1 §5.4 Totals 2 for category taxes.
    pub(crate) fn check_edit(&self, context: RuleContext) -> Vec<Issue> {
        let mut run = Evaluation::new(context);
        run.numbering(&self.masks);
        run.apply(structure::RULES, located(&self.structure));
        run.issues.retain(|d| {
            d.code.starts_with("oz.")
                || d.code.starts_with("ref.")
                || d.code == "total.category-tax"
        });
        run.issues
    }

    pub(crate) fn check_totals(
        context: RuleContext,
        totals: &[(At, takeoff::Observation)],
    ) -> Vec<Issue> {
        let mut run = Evaluation::new(context);
        run.apply(takeoff::RULES, located(totals));
        run.issues
    }

    pub(crate) fn check_costs(
        &self,
        context: RuleContext,
        pair: &[(At, costs::Observation)],
    ) -> Vec<Issue> {
        let mut run = Evaluation::new(context);
        run.apply(costs::RULES, located(pair).chain(located(&self.costs)));
        run.issues
    }

    pub(crate) fn check_invoice(
        &self,
        context: RuleContext,
        pair: &[(At, invoice::Observation)],
    ) -> Vec<Issue> {
        let mut run = Evaluation::new(context);
        run.apply(invoice::RULES, located(pair).chain(located(&self.invoice)));
        run.issues
    }
}

// Every slice that Observations::check, check_costs and check_invoice apply.
// PRICE_COMPONENTS is part of ITEM_RULES and also applies to SubDescr prices.
pub(super) fn registry() -> Vec<BusinessRule> {
    fn all<T>(rules: &[Rule<T>]) -> impl Iterator<Item = BusinessRule> + '_ {
        rules.iter().map(Rule::describe)
    }
    all(ITEM_RULES)
        .chain(std::iter::once(ITEM_TOTAL.describe()))
        .chain(all(contents::RULES))
        .chain(all(contents::CHANGE_RULES))
        .chain(all(numbering::MASK_RULES))
        .chain(all(numbering::DEPTH_RULES))
        .chain(all(numbering::CATEGORY_RULES))
        .chain(all(numbering::POSITION_RULES))
        .chain(all(costs::RULES))
        .chain(all(invoice::RULES))
        .chain(all(order::RULES))
        .chain(all(structure::RULES))
        .chain(all(text::RULES))
        .chain(all(takeoff::RULES))
        .chain(all(sustainability::RULES))
        .chain(all(digits::RULES))
        .collect()
}
