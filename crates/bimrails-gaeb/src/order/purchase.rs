//! X96 purchase orders placed on an X94 quotation or an earlier X96 call order.
//! Implements GAEB 3.1 §§4.3, 7.1 and 3.2–3.4 §§3.3, 9.1.

use super::{
    Line, Mismatch,
    delivery::{self, Call},
    error,
};
use crate::Decimal;
use std::collections::{BTreeMap, HashSet};

/// Customer input for a purchase based on X94 or X96 (GAEB 3.1 §4.3, 3.2–3.4 §3.3).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Purchase {
    /// New purchase order number, `PartNo`.
    pub number: Option<String>,
    /// `CO`, `COfromOffer` or `CreateCOfromOffer`. An X96 call implies `COfromCO`.
    pub call_order: Option<String>,
    /// The items ordered and their quantities by source ID. Omission takes the
    /// available regular X94 items but leaves an X96 delivery open.
    pub quantities: Option<BTreeMap<String, Decimal>>,
}

#[derive(Default)]
pub(crate) struct Selection {
    pub omit: HashSet<usize>,
    pub open: Vec<Mismatch>,
}

impl Purchase {
    fn check_header(&self, call: Option<&Call>, selected: &mut Selection) -> Result<(), Mismatch> {
        if self.number.as_ref().is_some_and(|s| s.chars().count() > 15) {
            return Err(error(
                0,
                "phase.number",
                "PartNo exceeds 15 characters (GAEB tgOrderInfo)",
            ));
        }
        // GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderInfo/CallOrder. A call
        // against a previous call order requires that order as its source.
        if let Some(base) = call {
            if !base.eligible() {
                return Err(error(
                    base.offset,
                    "phase.transition",
                    "X96 is not a call order (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderInfo)",
                ));
            }
            if self
                .call_order
                .as_deref()
                .is_some_and(|kind| kind != delivery::DELIVERY)
            {
                return Err(error(
                    base.offset,
                    "phase.input",
                    "expected COfromCO (GAEB tgOrderInfo/CallOrder)",
                ));
            }
            if self.number.as_ref().is_none_or(|s| s.trim().is_empty()) {
                selected.open.push(error(
                    base.offset,
                    "phase.number",
                    "missing new delivery number (GAEB tgOrderInfo/PartNo)",
                ));
            }
            if base.provided_number().is_none() {
                selected.open.push(error(
                    base.offset,
                    "phase.reference",
                    "missing call order number (GAEB tgOrderInfo/RepOrder)",
                ));
            }
        } else if !matches!(
            self.call_order.as_deref(),
            None | Some("CO" | "COfromOffer" | "CreateCOfromOffer")
        ) {
            return Err(error(
                0,
                "phase.input",
                "invalid CallOrder from X94 (GAEB tgOrderInfo)",
            ));
        }
        Ok(())
    }

    pub(crate) fn select(
        &self,
        lines: &[Line],
        call: Option<&Call>,
    ) -> Result<Selection, Mismatch> {
        let mut selected = Selection::default();
        self.check_header(call, &mut selected)?;
        let mut seen = HashSet::new();
        for line in lines {
            let Some(id) = line
                .id
                .as_deref()
                .filter(|id| !id.is_empty() && seen.insert(*id))
            else {
                return Err(error(
                    line.offset,
                    "phase.id",
                    "missing or ambiguous OrderItem ID (GAEB tgOrderItem rule 1)",
                ));
            };
            self.select_line(id, line, &mut selected, call.is_some())?;
        }
        if self
            .quantities
            .as_ref()
            .is_some_and(|m| m.keys().any(|id| !seen.contains(id.as_str())))
        {
            return Err(error(
                0,
                "phase.id",
                "unknown OrderItem ID (GAEB tgOrderItem rule 1)",
            ));
        }
        if seen.len() == selected.omit.len() {
            selected.open.push(error(
                0,
                "phase.items",
                "no material selected (GAEB 3.1 §4.3, 3.2–3.4 §3.3, X96)",
            ));
        }
        Ok(selected)
    }

    fn select_line(
        &self,
        id: &str,
        line: &Line,
        selected: &mut Selection,
        call: bool,
    ) -> Result<(), Mismatch> {
        // GAEB tgOrderItem/ItemChara and DeliveryChara. Require explicit
        // selection of alternatives and provisional items to avoid double orders.
        let delivery = line.delivery.as_deref();
        let unavailable = delivery == Some("no supply");
        if let Some(quantities) = &self.quantities {
            let Some(quantity) = quantities.get(id) else {
                selected.omit.insert(line.offset);
                return Ok(());
            };
            if unavailable {
                return Err(error(
                    line.offset,
                    "phase.input",
                    "cannot order unavailable item (GAEB tgOrderItem/DeliveryChara)",
                ));
            }
            if !super::reply::valid_decimal(quantity, 13) {
                return Err(error(
                    line.offset,
                    "phase.quantity",
                    "quantity outside GAEB tgDecimal_13_2",
                ));
            }
            if call && !delivery::permitted(quantity, line.quantity.as_ref().map(|q| &q.0)) {
                return Err(error(
                    line.offset,
                    "phase.quantity",
                    "delivery requires a positive quantity within the order (GAEB 3.1 §7.1, 3.2–3.4 §9.1)",
                ));
            }
        } else if call
            || unavailable
            || delivery == Some("alternate")
            || matches!(line.character.as_deref(), Some("alternate" | "provis"))
        {
            selected.omit.insert(line.offset);
        } else if line.quantity.is_none() {
            selected.open.push(error(
                line.offset,
                "phase.quantity",
                "missing order quantity (GAEB tgOrderItem/Qty)",
            ));
        }
        Ok(())
    }
}

const ITEM: &str = "order must reference each available quotation item at most once (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderItem)";

impl super::Order {
    /// Compare an X96 placed on this X94 quotation (GAEB 3.1 §§4.3, 7.1,
    /// 3.2–3.4 §§3.3, 9.1). The order keeps the quotation's header and item
    /// terms and customer positions, orders only supplied items and gives a
    /// positive quantity for each.
    pub(crate) fn compare_purchase(&self, reply: &Self) -> Vec<Mismatch> {
        let mut issues = Vec::new();
        // tgOrderInfo/CallOrder: COfromCO needs an X96 call order as source,
        // V only permits calls in an X93 or X97.
        if let Some((kind, at)) = &reply.header.kind
            && !matches!(kind.as_str(), "CO" | "COfromOffer" | "CreateCOfromOffer")
        {
            issues.push(error(
                *at,
                "order.call",
                "an order on a quotation is CO, COfromOffer or CreateCOfromOffer (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderInfo/CallOrder)",
            ));
        }
        delivery::compare_terms(&self.terms, &reply.terms, reply.header.offset, &mut issues);
        if reply.lines.is_empty() {
            issues.push(error(reply.header.offset, "order.item", ITEM));
        }
        let mut source: std::collections::HashMap<_, _> = self
            .lines
            .iter()
            .filter(|line| line.delivery.as_deref() != Some("no supply"))
            .filter_map(|line| Some((line.id.as_deref()?, line)))
            .collect();
        for line in &reply.lines {
            let at = line.offset;
            let Some(original) = line.id.as_deref().and_then(|id| source.remove(id)) else {
                issues.push(error(at, "order.item", ITEM));
                continue;
            };
            super::compare_customers(
                original.customers.iter(),
                line.customers.iter(),
                at,
                &mut issues,
            );
            if line.quantity.as_ref().is_none_or(|(q, _)| {
                !super::reply::valid_decimal(q, 13) || !delivery::permitted(q, None)
            }) {
                issues.push(error(
                    line.quantity.as_ref().map_or(at, |q| q.1),
                    "order.quantity",
                    "invalid order quantity (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderItem/Qty)",
                ));
            }
            delivery::compare_terms(&original.terms, &line.terms, at, &mut issues);
        }
        issues.sort_by_key(|e| e.offset);
        issues
    }
}
