//! Item-by-item comparison of amounts in two bills or cost element catalogues.
//! Items match by complete OZ, including all category levels and the
//! index (GAEB 3.2 §10.2, 3.3–3.4 §10.3.2).

use crate::{
    Decimal, PositionNumber,
    bill::entry::yes,
    generated::central,
    pricing::{Measure, PriceTerms},
};
use bigdecimal::{BigDecimal, Zero};
use std::collections::{HashMap, HashSet};

/// Compared amounts for one complete OZ or cost element identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Reconciliation {
    /// Category path, item and optional index, or the parts of an element identifier.
    pub number: PositionNumber,
    /// Amount in the first bill. Missing or unpriced items have no amount.
    pub left: Option<crate::Number>,
    /// Amount in the second bill.
    pub right: Option<crate::Number>,
    /// Second amount minus first, if both are known.
    pub difference: Option<crate::Number>,
}

#[derive(Clone, Debug)]
pub(crate) struct Bill {
    pub name: Option<String>,
    pub currency: Option<String>,
    pub items: Vec<(PositionNumber, Option<BigDecimal>, usize)>,
}

pub(crate) enum Fault {
    Currency,
    DuplicateLeft(usize),
    DuplicateRight(usize),
}

/// What an item states to be priced once an `AddItem` has replaced the
/// fields it supplies (Lib5x tgBoQItemRef/AddItem).
pub(crate) fn amended<'a>(item: &'a central::Item, extra: &'a central::Item) -> PriceTerms<'a> {
    let (old, new) = (item.terms(), extra.terms());
    let flag = |field: fn(&central::Item) -> &Option<String>| {
        yes(field(extra).as_ref().or(field(item).as_ref()))
    };
    let mut components = old.components;
    for (slot, value) in components.iter_mut().zip(new.components) {
        if value.is_some() {
            *slot = value;
        }
    }
    PriceTerms {
        quantity: new.quantity.or(old.quantity),
        billed: new.billed.or(old.billed),
        unit_price: new.unit_price.or(old.unit_price),
        components,
        discount: new.discount.or(old.discount),
        measure: Measure::of(flag(|i| &i.qty_tbd), flag(|i| &i.lump_sum_item)),
        not_offered: flag(|i| &i.not_offered),
        cancelled: flag(|i| &i.not_appl),
    }
}

// Lib5x tgBoQItemRef/AddItem replaces only supplied fields. A changed
// price basis invalidates the original IT when it cannot be recalculated.
pub(crate) fn accepts_total(item: &PriceTerms<'_>, inherited: Option<&PriceTerms<'_>>) -> bool {
    if item.not_offered {
        return false;
    }
    let Some(base) = inherited else {
        return true;
    };
    base.implicit_one() == item.implicit_one()
        && base.free_quantity() == item.free_quantity()
        && [
            (base.quantity, item.quantity),
            (base.unit_price, item.unit_price),
            (base.discount, item.discount),
        ]
        .iter()
        .all(|(a, b)| a.map(Decimal::value) == b.map(Decimal::value))
}

impl Bill {
    // GAEB 3.2 §10.2, 3.3–3.4 §10.3.2 and §4.2.1. IDs are local to the
    // file; all category levels and the optional index belong to the OZ.
    #[expect(
        clippy::arithmetic_side_effects,
        clippy::indexing_slicing,
        reason = "Row indices come from this append-only table and quantity differences use arbitrary precision"
    )]
    pub(crate) fn reconcile(self, other: Self) -> Result<Vec<Reconciliation>, Fault> {
        if matches!((&self.currency, &other.currency), (Some(a), Some(b)) if a != b) {
            return Err(Fault::Currency);
        }
        let mut rows = Vec::with_capacity(self.items.len());
        let mut offsets = HashMap::new();
        for (number, left, at) in self.items {
            if offsets.insert(number.clone(), rows.len()).is_some() {
                return Err(Fault::DuplicateLeft(at));
            }
            rows.push(Reconciliation {
                number,
                left: left.map(crate::Number),
                right: None,
                difference: None,
            });
        }
        let mut visited = HashSet::new();
        for (number, right, at) in other.items {
            if !visited.insert(number.clone()) {
                return Err(Fault::DuplicateRight(at));
            }
            if let Some(&i) = offsets.get(&number) {
                let row = &mut rows[i];
                row.difference = right
                    .as_ref()
                    .zip(row.left.as_ref())
                    .map(|(b, a)| crate::Number(b - &a.0));
                row.right = right.map(crate::Number);
            } else {
                rows.push(Reconciliation {
                    number,
                    left: None,
                    right: right.map(crate::Number),
                    difference: None,
                });
            }
        }
        Ok(rows)
    }
}

// GAEB 3.3–3.4 §§10.1–2, Lib5x tgCostElement. A catalogue price range
// does not identify the actual unit price. Markup has no specified basis.
pub(crate) fn element_total(
    element: &crate::generated::central::CostElement,
) -> Option<BigDecimal> {
    if let (Some(qty), Some(up)) = (&element.qty, &element.up)
        && element.markup.as_ref().is_none_or(|m| m.value().is_zero())
    {
        return Some(crate::line_amounts(qty, up, None).after_discount.0);
    }
    element.it.as_ref().map(|a| a.value().clone())
}

// GAEB 3.3–3.4 §§10.1–2. The dotted form is the recommended spelling
// across levels. EleNo already contains the complete identifier.
pub(crate) fn full_number(key: &str) -> Option<PositionNumber> {
    let mut parts = key.split('.');
    let item = parts.next_back()?;
    if item.trim().is_empty() || parts.clone().any(|p| p.trim().is_empty()) {
        return None;
    }
    Some(PositionNumber {
        categories: parts.map(str::to_owned).collect(),
        item: item.into(),
        index: None,
    })
}

// Lib5x tgProjectBoQItemRef has only a single text field for the complete
// number. Keep the actual index of a matching LV item for the result.
pub(crate) struct Project<'a> {
    name: Option<&'a str>,
    numbers: HashMap<String, Option<&'a PositionNumber>>,
}

impl<'a> Project<'a> {
    pub(crate) fn new(bill: &'a Bill) -> Self {
        let mut numbers = HashMap::new();
        for (number, _, _) in &bill.items {
            let key = number
                .categories
                .iter()
                .chain([&number.item])
                .chain(number.index.iter())
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(".");
            numbers
                .entry(key)
                .and_modify(|v| *v = None)
                .or_insert(Some(number));
        }
        Self {
            name: bill.name.as_deref(),
            numbers,
        }
    }

    pub(crate) fn resolve(&self, name: &str, key: &str) -> Option<PositionNumber> {
        if name.trim().is_empty() || Some(name) != self.name {
            return None;
        }
        match self.numbers.get(key) {
            Some(number) => number.cloned(),
            None => full_number(key),
        }
    }
}
