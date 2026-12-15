use super::{
    BusinessRule, ITEM_RULES, ITEM_TOTAL, Issue, ObservedItem, PRICE_COMPONENTS, Rule, RuleContext,
    contents, costs, digits, invoice, numbering, order, structure, sustainability, takeoff, text,
};

#[derive(Debug, Default)]
pub(crate) struct Observations {
    pub widths: Vec<(usize, digits::Width)>,
    pub costs: Vec<(usize, costs::Observation)>,
    pub invoice: Vec<(usize, invoice::Observation)>,
    pub order: Vec<(usize, order::Observation)>,
    pub structure: Vec<(usize, structure::Observation)>,
    pub sustainability: Vec<(usize, sustainability::Observation)>,
    pub takeoffs: Vec<(usize, takeoff::Observation)>,
    pub texts: Vec<(usize, text::Observation)>,
    pub masks: Vec<numbering::Mask>,
}

struct Evaluation {
    context: RuleContext,
    issues: Vec<Issue>,
}

fn located<T>(entries: &[(usize, T)]) -> impl Iterator<Item = (usize, &T)> {
    entries.iter().map(|(offset, value)| (*offset, value))
}

impl Evaluation {
    fn new(context: RuleContext) -> Self {
        Self {
            context,
            issues: Vec::new(),
        }
    }

    fn apply<'a, T: 'static>(
        &mut self,
        rules: &'static [Rule<T>],
        entries: impl Iterator<Item = (usize, &'a T)>,
    ) {
        let active: Vec<_> = rules.iter().filter(|r| r.applies(self.context)).collect();
        if active.is_empty() {
            return;
        }
        for (offset, facts) in entries {
            for rule in active.iter().filter(|r| (r.violated)(facts)) {
                self.issues
                    .push(Issue::new(offset, rule.code, rule.message, rule.source));
            }
        }
    }

    fn items<'a>(&mut self, positions: impl Iterator<Item = &'a ObservedItem> + Clone) {
        let context = self.context;
        let items = positions.clone().filter(|i| !i.is_markup);
        self.apply(ITEM_RULES, items.clone().map(|i| (i.offset, &i.facts)));
        self.apply(
            &[ITEM_TOTAL],
            items
                .clone()
                .filter_map(|i| Some((i.total.as_ref()?.offset, i))),
        );
        self.apply(
            &[PRICE_COMPONENTS],
            items.clone().flat_map(|i| located(&i.sub_prices)),
        );
        self.apply(
            contents::RULES,
            items
                .filter(|i| i.facts.full_required(context))
                .map(|i| (i.offset, &i.facts.content)),
        );
        self.apply(
            contents::CHANGE_RULES,
            positions.map(|i| (i.offset, &i.facts.content)),
        );
    }

    fn numbering(&mut self, masks: &[numbering::Mask]) {
        self.apply(numbering::MASK_RULES, masks.iter().map(|m| (m.offset, m)));
        self.apply(
            numbering::DEPTH_RULES,
            masks.iter().flat_map(|m| located(&m.depths)),
        );
        self.apply(
            numbering::CATEGORY_RULES,
            masks
                .iter()
                .flat_map(|m| &m.categories)
                .map(|c| (c.offset, c)),
        );
        self.apply(
            numbering::POSITION_RULES,
            masks
                .iter()
                .flat_map(|m| &m.positions)
                .map(|p| (p.offset, p)),
        );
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
        totals: &[(usize, takeoff::Observation)],
    ) -> Vec<Issue> {
        let mut run = Evaluation::new(context);
        run.apply(takeoff::RULES, located(totals));
        run.issues
    }

    pub(crate) fn check_costs(
        &self,
        context: RuleContext,
        pair: &[(usize, costs::Observation)],
    ) -> Vec<Issue> {
        let mut run = Evaluation::new(context);
        run.apply(costs::RULES, located(pair).chain(located(&self.costs)));
        run.issues
    }

    pub(crate) fn check_invoice(
        &self,
        context: RuleContext,
        pair: &[(usize, invoice::Observation)],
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
