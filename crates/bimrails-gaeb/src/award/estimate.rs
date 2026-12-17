//! Applies cost estimates to an X81 bill before it is written as an X82 cost estimate.
//! It rejects values for unrequested fields and reports missing prices as open issues.
use super::{
    Award, Issue, Position,
    contract::{Prices, price},
};
use crate::Decimal;
use std::collections::{BTreeMap, HashSet};

/// Cost estimates keyed by X81 item ID.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct EstimateData {
    /// Estimated unit prices.
    pub prices: BTreeMap<String, Decimal>,
    /// Quantities for items with a free quantity.
    pub quantities: BTreeMap<String, Decimal>,
    /// Percentages for surcharge items.
    pub markups: BTreeMap<String, Decimal>,
}

const SOURCE: &str = "GAEB 3.1 §4.3, 3.2–3.4 §§3.3, 5.1 and X82 tgItem/tgMarkupItem";

impl EstimateData {
    fn apply<'a>(
        &'a self,
        id: &str,
        position: &mut Position<'a>,
        open: &mut Vec<Issue>,
    ) -> Result<(), Issue> {
        let price = self.prices.get(id);
        let qty = self.quantities.get(id);
        let percent = self.markups.get(id);
        let at = position.offset();
        let facts = &mut position.terms;
        if price.is_some() && position.markup.is_some()
            || percent.is_some() && position.markup.is_none()
            || qty.is_some() && !facts.free_quantity()
        {
            return Err(Issue::new(
                at,
                "phase.input",
                "estimate does not match the requested field",
                SOURCE,
            ));
        }
        if qty.is_some() {
            facts.quantity = qty;
        }
        if price.is_some() {
            facts.unit_price = price;
        }
        if let Some(rate) = percent {
            position.percentage = Some(rate.clone());
        }
        if facts.cancelled {
            return Ok(());
        }
        if facts.free_quantity() && facts.quantity.is_none() {
            open.push(Issue::new(
                at,
                "phase.quantity",
                "missing free quantity",
                super::QUANTITY,
            ));
        }
        if position.markup.is_some() {
            if position.percentage.is_none() {
                open.push(Issue::new(
                    at,
                    "phase.markup",
                    "missing surcharge percentage",
                    SOURCE,
                ));
            }
        } else if facts.unit_price.is_none() {
            open.push(Issue::new(at, "phase.price", "missing unit price", SOURCE));
        }
        Ok(())
    }

    pub(crate) fn prepare<'a>(
        &'a self,
        bill: &mut Award<'a>,
    ) -> Result<(Prices, Vec<Issue>), Issue> {
        let mut open = Vec::new();
        let mut ids = HashSet::new();
        for position in &mut bill.positions {
            let id = position
                .entry
                .id()
                .filter(|id| !id.is_empty() && ids.insert(*id))
                .ok_or_else(|| {
                    Issue::new(
                        position.offset(),
                        "phase.id",
                        "missing or ambiguous item ID",
                        SOURCE,
                    )
                })?;
            self.apply(id, position, &mut open)?;
        }
        for id in self
            .prices
            .keys()
            .chain(self.quantities.keys())
            .chain(self.markups.keys())
        {
            if !ids.contains(id.as_str()) {
                return Err(Issue::new(
                    bill.offset,
                    "phase.id",
                    &format!("unknown item ID {id}"),
                    SOURCE,
                ));
            }
        }
        let prices = price(bill, bill);
        for (row, line) in bill.positions.iter().zip(&prices.lines) {
            if row.markup.is_some() && line.basis.is_none() {
                open.push(Issue::new(
                    row.offset(),
                    "phase.basis",
                    "unresolved surcharge base",
                    SOURCE,
                ));
            }
        }
        Ok((prices, open))
    }
}
