//! X96 purchase orders placed on an X94 quotation or an earlier X96 call order.
//! Implements GAEB 3.1 §§4.3, 7.1 and 3.2–3.4 §§3.3, 9.1.

use super::{Mismatch, delivery, error, header, id};
use crate::{At, Decimal, generated::central as c};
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
    fn check_header(
        &self,
        call: Option<&c::Order>,
        selected: &mut Selection,
    ) -> Result<(), Mismatch> {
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
            let at = header(base);
            if !delivery::eligible(base) {
                return Err(error(
                    at,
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
                    at,
                    "phase.input",
                    "expected COfromCO (GAEB tgOrderInfo/CallOrder)",
                ));
            }
            if self.number.as_ref().is_none_or(|s| s.trim().is_empty()) {
                selected.open.push(error(
                    at,
                    "phase.number",
                    "missing new delivery number (GAEB tgOrderInfo/PartNo)",
                ));
            }
            if delivery::number(base).is_none() {
                selected.open.push(error(
                    at,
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

    /// Select the lines of `order`; `call` when the order is a call order
    /// that the purchase calls a delivery off.
    pub(crate) fn select(&self, order: &c::Order, call: bool) -> Result<Selection, Mismatch> {
        let lines = &order.order_item;
        let mut selected = Selection::default();
        self.check_header(call.then_some(order), &mut selected)?;
        let mut seen = HashSet::new();
        for line in lines {
            let Some(id) = id(line).filter(|id| !id.is_empty() && seen.insert(*id)) else {
                return Err(error(
                    At::of(line.at),
                    "phase.id",
                    "missing or ambiguous OrderItem ID (GAEB tgOrderItem rule 1)",
                ));
            };
            self.select_line(id, line, &mut selected, call)?;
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
        line: &c::OrderItem,
        selected: &mut Selection,
        call: bool,
    ) -> Result<(), Mismatch> {
        // GAEB tgOrderItem/ItemChara and DeliveryChara. Require explicit
        // selection of alternatives and provisional items to avoid double orders.
        let delivery = line.delivery_chara.as_deref();
        let offset = line.at.start();
        let at = At::of(line.at);
        let ordered = line.qty.as_ref().and_then(|q| q.value.as_ref());
        let unavailable = delivery == Some("no supply");
        if let Some(quantities) = &self.quantities {
            let Some(quantity) = quantities.get(id) else {
                selected.omit.insert(offset);
                return Ok(());
            };
            if unavailable {
                return Err(error(
                    at,
                    "phase.input",
                    "cannot order unavailable item (GAEB tgOrderItem/DeliveryChara)",
                ));
            }
            if !super::reply::valid_decimal(quantity, 13) {
                return Err(error(
                    at,
                    "phase.quantity",
                    "quantity outside GAEB tgDecimal_13_2",
                ));
            }
            if call && !delivery::permitted(quantity, ordered) {
                return Err(error(
                    at,
                    "phase.quantity",
                    "delivery requires a positive quantity within the order (GAEB 3.1 §7.1, 3.2–3.4 §9.1)",
                ));
            }
        } else if call
            || unavailable
            || delivery == Some("alternate")
            || matches!(line.item_chara.as_deref(), Some("alternate" | "provis"))
        {
            selected.omit.insert(offset);
        } else if ordered.is_none() {
            selected.open.push(error(
                at,
                "phase.quantity",
                "missing order quantity (GAEB tgOrderItem/Qty)",
            ));
        }
        Ok(())
    }
}

const ITEM: &str = "order must reference each available quotation item at most once (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderItem)";

/// Compare an X96 placed on the X94 quotation `source` (GAEB 3.1 §§4.3,
/// 7.1, 3.2–3.4 §§3.3, 9.1). The order keeps the quotation's header and item
/// terms and customer positions, orders only supplied items and gives a
/// positive quantity for each.
pub(crate) fn compare(source: &c::Order, reply: &c::Order) -> Vec<Mismatch> {
    let mut issues = Vec::new();
    let at = header(reply);
    // tgOrderInfo/CallOrder: COfromCO needs an X96 call order as source,
    // V only permits calls in an X93 or X97.
    if let Some((kind, at)) = delivery::kind(reply)
        && !matches!(kind, "CO" | "COfromOffer" | "CreateCOfromOffer")
    {
        issues.push(error(
            at,
            "order.call",
            "an order on a quotation is CO, COfromOffer or CreateCOfromOffer (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderInfo/CallOrder)",
        ));
    }
    delivery::compare_terms(
        &delivery::header_terms(source),
        &delivery::header_terms(reply),
        at,
        &mut issues,
    );
    if reply.order_item.is_empty() {
        issues.push(error(at, "order.item", ITEM));
    }
    let mut lines: std::collections::HashMap<_, _> = source
        .order_item
        .iter()
        .filter(|line| line.delivery_chara.as_deref() != Some("no supply"))
        .filter_map(|line| Some((id(line)?, line)))
        .collect();
    for line in &reply.order_item {
        let at = At::of(line.at);
        let Some(original) = id(line).and_then(|id| lines.remove(id)) else {
            issues.push(error(at, "order.item", ITEM));
            continue;
        };
        super::compare_customers(
            std::iter::once(original),
            std::iter::once(line),
            at,
            &mut issues,
        );
        let quantity = line
            .qty
            .as_ref()
            .and_then(|q| Some((q.value.as_ref()?, At::of(q.at))));
        if quantity.is_none_or(|(q, _)| {
            !super::reply::valid_decimal(q, 13) || !delivery::permitted(q, None)
        }) {
            issues.push(error(
                quantity.map_or(at, |q| q.1),
                "order.quantity",
                "invalid order quantity (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderItem/Qty)",
            ));
        }
        delivery::compare_terms(
            &delivery::item_terms(original),
            &delivery::item_terms(line),
            at,
            &mut issues,
        );
    }
    issues.sort_by_key(|e| e.offset);
    issues
}
