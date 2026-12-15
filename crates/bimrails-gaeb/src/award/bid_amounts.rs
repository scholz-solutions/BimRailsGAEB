use super::{Award, Issue, Offer, add, totals::Adjustment};
use crate::Decimal;
use bigdecimal::BigDecimal;

const SOURCE: &str = "GAEB 3.1 §§2.1.2, 2.8.2.3, 3.2 §4.6.16, 3.3/3.4 §4.6.17 (3–7), tgTotals";

#[derive(Debug)]
pub(crate) struct Section {
    pub first: usize,
    pub parent: Option<usize>,
    pub active: bool,
    pub total: Option<(usize, Decimal)>,
    pub after: Option<(usize, Decimal)>,
    pub net: Option<(usize, Decimal)>,
    pub adjustment: Option<Adjustment>,
}

impl Section {
    fn check(&self, amount: &BigDecimal, errors: &mut Vec<Issue>) -> BigDecimal {
        let net = self
            .adjustment
            .as_ref()
            .map_or_else(|| amount.clone(), |change| change.apply(amount));
        for (declared, actual) in [
            (&self.total, amount),
            (&self.after, &net),
            (&self.net, &net),
        ] {
            if let Some((at, value)) = declared
                && value.value() != actual
            {
                errors.push(Issue::new(
                    *at,
                    "bid.total",
                    "declared sum differs from rounded bid contributions",
                    SOURCE,
                ));
            }
        }
        net
    }
}

pub(crate) struct Check {
    pub issues: Vec<Issue>,
    sums: Vec<Option<BigDecimal>>,
    section: usize,
}

impl Check {
    pub(super) fn new(bid: &Award) -> Self {
        Self {
            issues: Vec::new(),
            sums: vec![Some(BigDecimal::from(0)); bid.sections.len()],
            section: 0,
        }
    }

    // X84 tgBoQBody selects subcategories or an item list. Every line therefore
    // belongs to the last section that started at or before its position.
    pub(super) fn add(&mut self, bid: &Award, index: usize, offer: &Offer) {
        while bid
            .sections
            .get(self.section + 1)
            .is_some_and(|s| s.first <= index)
        {
            self.section += 1;
        }
        add(&mut self.sums[self.section], offer.contribution.as_ref());
    }

    pub(crate) fn merge(&mut self, other: Self) {
        self.issues.extend(other.issues);
        for (sum, part) in self.sums.iter_mut().zip(other.sums) {
            add(sum, part.as_ref());
        }
    }

    pub(super) fn finish(mut self, request: &Award, bid: &Award) -> Vec<Issue> {
        if request.categories == bid.categories {
            for (i, (source, reply)) in request.sections.iter().zip(&bid.sections).enumerate().rev()
            {
                if !source.active {
                    continue;
                }
                let net = self.sums[i]
                    .as_ref()
                    .map(|total| reply.check(total, &mut self.issues));
                if let Some(parent) = source.parent {
                    add(&mut self.sums[parent], net.as_ref());
                }
            }
        }
        self.issues
    }
}
