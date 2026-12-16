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
    fn apply(&self, id: &str, position: &mut Position, open: &mut Vec<Issue>) -> Result<(), Issue> {
        let facts = &mut position.item.facts;
        let price = self.prices.get(id);
        let qty = self.quantities.get(id);
        let percent = self.markups.get(id);
        let at = position.item.offset;
        if price.is_some() && position.markup.is_some()
            || percent.is_some() && position.markup.is_none()
            || qty.is_some() && !facts.free_quantity
        {
            return Err(Issue::new(
                at,
                "phase.input",
                "estimate does not match the requested field",
                SOURCE,
            ));
        }
        if let Some(q) = qty {
            facts.quantity = Some(q.clone());
        }
        if let Some(up) = price {
            facts.unit_price = Some(up.clone());
        }
        if let Some(rate) = percent {
            position.percentage = Some(rate.clone());
        }
        if facts.status.cancelled {
            return Ok(());
        }
        if facts.free_quantity && facts.quantity.is_none() {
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

    pub(crate) fn prepare(&self, bill: &mut Award) -> Result<(Prices, Vec<Issue>), Issue> {
        let mut open = Vec::new();
        let mut ids = HashSet::new();
        for position in &mut bill.positions {
            let id = position
                .item
                .id
                .clone()
                .filter(|id| !id.is_empty() && ids.insert(id.clone()))
                .ok_or_else(|| {
                    Issue::new(
                        position.item.offset,
                        "phase.id",
                        "missing or ambiguous item ID",
                        SOURCE,
                    )
                })?;
            self.apply(&id, position, &mut open)?;
        }
        for id in self
            .prices
            .keys()
            .chain(self.quantities.keys())
            .chain(self.markups.keys())
        {
            if !ids.contains(id) {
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
                    row.item.offset,
                    "phase.basis",
                    "unresolved surcharge base",
                    SOURCE,
                ));
            }
        }
        Ok((prices, open))
    }
}
