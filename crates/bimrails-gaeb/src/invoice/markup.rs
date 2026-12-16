//! Checks of billed markups against the surcharge base of the billed contract items.
//! A `SubQty` covers its share of the billed amount (GAEB 3.2 §8.4.10, 3.3/3.4 §§8.1.3.9, 8.2.2.9).

use super::{Line, Observation, PositionNumber, Pricing, Statement};
use crate::{
    Decimal,
    award::totals::share_of,
    bill::{MarkupReference, Portion},
    pricing::{Basis, surcharge},
};
use bigdecimal::BigDecimal;
use std::collections::HashMap;

type Replies<'a> = HashMap<&'a PositionNumber, Option<&'a Pricing>>;
// The billed amount and the contract quantity of each ordered item.
type Amounts<'a> = HashMap<&'a str, (&'a BigDecimal, Option<&'a Decimal>)>;

fn active(line: &Line) -> bool {
    !line.cancelled && !line.unapproved
}

fn billed<'a>(line: &Line, replies: &Replies<'a>, zero: &'a BigDecimal) -> Option<&'a BigDecimal> {
    if !active(line) {
        return Some(zero);
    }
    match replies.get(&line.number) {
        Some(Some(Pricing::BilledItem(Some(it)))) => Some(it.value()),
        None => Some(zero),
        _ => None,
    }
}

// GAEB 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3 MarkupItem 3. A contract SubQty
// covers its share of the position, billed proportionally (3.2 §8.4.10,
// 3.3/3.4 §§8.1.3.9, 8.2.2.9).
fn listed(references: &[MarkupReference], amounts: &Amounts<'_>) -> Option<BigDecimal> {
    references
        .iter()
        .map(|reference| {
            let &(amount, quantity) = amounts.get(reference.id.as_str())?;
            match &reference.portion {
                None => Some(amount.clone()),
                Some(Portion::Quantity(sub) | Portion::Share { sub, .. }) => {
                    share_of(amount, sub, quantity?)
                }
            }
        })
        .sum()
}

fn compare(
    line: &Line,
    basis: &mut Basis,
    references: &Amounts<'_>,
    replies: &Replies<'_>,
    at: usize,
) -> Option<(usize, Observation)> {
    let Pricing::OrderedMarkup {
        kind,
        rate,
        discount,
        references: items,
    } = &line.pricing
    else {
        return None;
    };
    let list = listed(items, references);
    let base = basis.surcharge_base(kind, list.as_ref())?;
    if !active(line) || base == 0 {
        return None;
    }
    match replies.get(&line.number) {
        Some(Some(Pricing::BilledMarkup {
            basis: Some((offset, stated)),
            ..
        })) if stated.value() != base => Some((*offset, Observation::MarkupBase)),
        None if surcharge(base, rate.as_ref()?, discount.as_ref()) != 0 => {
            Some((at, Observation::MarkupMissing))
        }
        _ => None,
    }
}

pub(super) fn check(
    contract: &Statement,
    invoice: &Statement,
    replies: &Replies<'_>,
    issues: &mut Vec<(usize, Observation)>,
) {
    if !invoice.bill || !contract.lines.iter().any(|line| line.pricing.is_markup()) {
        return;
    }
    let zero = BigDecimal::default();
    let amounts: Amounts<'_> = contract
        .lines
        .iter()
        .filter_map(|line| {
            if let Pricing::OrderedItem {
                id: Some(id),
                quantity,
                ..
            } = &line.pricing
            {
                Some((
                    id.as_str(),
                    (billed(line, replies, &zero)?, quantity.as_ref()),
                ))
            } else {
                None
            }
        })
        .collect();
    let mut groups = HashMap::new();
    for line in &contract.lines {
        let basis: &mut Basis = groups.entry(&line.number.categories).or_default();
        if let Pricing::OrderedItem { marked, .. } = &line.pricing {
            basis.include(*marked, billed(line, replies, &zero));
        } else {
            issues.extend(compare(line, basis, &amounts, replies, invoice.offset));
        }
    }
}
