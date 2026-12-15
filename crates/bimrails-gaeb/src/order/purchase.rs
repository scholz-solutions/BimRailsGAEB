use super::Mismatch;
use crate::Decimal;
use std::collections::{BTreeMap, HashSet};

/// Customer input for a purchase based on X94 (GAEB 3.1 §4.3, 3.2–3.4 §3.3).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Purchase {
    /// New purchase order number, `PartNo`.
    pub number: Option<String>,
    /// `CO`, `COfromOffer` or `CreateCOfromOffer`. Omit for a delivery order.
    pub call_order: Option<String>,
    /// The items ordered and their quantities by X94 ID. None takes the quoted
    /// quantities, excluding unavailable, provisional and alternative items.
    pub quantities: Option<BTreeMap<String, Decimal>>,
}

pub(crate) struct Line<'a> {
    pub offset: usize,
    pub id: Option<&'a str>,
    pub delivery: Option<String>,
    pub character: Option<String>,
    pub quantity: bool,
}

#[derive(Default)]
pub(crate) struct Selection {
    pub omit: HashSet<usize>,
    pub open: Vec<Mismatch>,
}

const fn error(offset: usize, code: &'static str, message: &'static str) -> Mismatch {
    Mismatch {
        offset,
        code,
        message,
    }
}

impl Purchase {
    fn check_header(&self) -> Result<(), Mismatch> {
        if self.number.as_ref().is_some_and(|s| s.chars().count() > 15) {
            return Err(error(
                0,
                "phase.number",
                "PartNo exceeds 15 characters (GAEB tgOrderInfo)",
            ));
        }
        // GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderInfo/CallOrder. A call
        // against a previous call order requires that order as its source.
        if !matches!(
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

    pub(crate) fn select<'a>(
        &self,
        lines: impl Iterator<Item = Line<'a>>,
    ) -> Result<Selection, Mismatch> {
        self.check_header()?;
        let mut selected = Selection::default();
        let mut seen = HashSet::new();
        for line in lines {
            let Some(id) = line.id.filter(|id| !id.is_empty() && seen.insert(*id)) else {
                return Err(error(
                    line.offset,
                    "phase.id",
                    "missing or ambiguous X94 OrderItem ID (GAEB tgOrderItem rule 1)",
                ));
            };
            self.select_line(id, &line, &mut selected)?;
        }
        if self
            .quantities
            .as_ref()
            .is_some_and(|m| m.keys().any(|id| !seen.contains(id.as_str())))
        {
            return Err(error(
                0,
                "phase.id",
                "unknown X94 OrderItem ID (GAEB tgOrderItem rule 1)",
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
        line: &Line<'_>,
        selected: &mut Selection,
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
        } else if unavailable
            || delivery == Some("alternate")
            || matches!(line.character.as_deref(), Some("alternate" | "provis"))
        {
            selected.omit.insert(line.offset);
        } else if !line.quantity {
            selected.open.push(error(
                line.offset,
                "phase.quantity",
                "missing order quantity (GAEB tgOrderItem/Qty)",
            ));
        }
        Ok(())
    }
}
