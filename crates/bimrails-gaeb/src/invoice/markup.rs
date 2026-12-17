//! Checks of billed markups against the surcharge base of the billed contract items.
//! A `SubQty` covers its share of the billed amount (GAEB 3.2 §8.4.10, 3.3/3.4 §§8.1.3.9, 8.2.2.9).

use super::{Finding, Findings, Line, PositionNumber, Statement, generated};
use crate::{
    Decimal,
    award::totals::share_of,
    bill::entry::{Entry, markup, yes},
    bill::{MarkupReference, Portion},
    pricing::{Basis, surcharge},
};
use bigdecimal::BigDecimal;
use std::collections::HashMap;

type Replies<'a> = HashMap<&'a PositionNumber, Option<Entry<'a>>>;
// The billed amount and the contract quantity of each ordered item.
type Amounts<'a> = HashMap<&'a str, (&'a BigDecimal, Option<&'a Decimal>)>;

fn billed<'a>(
    line: &Line<'_>,
    replies: &Replies<'a>,
    zero: &'a BigDecimal,
) -> Option<&'a BigDecimal> {
    if !line.active() {
        return Some(zero);
    }
    match replies.get(&line.number) {
        Some(Some(Entry::Item(x))) => x.it.as_ref().map(Decimal::value),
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
    line: &Line<'_>,
    basis: &mut Basis,
    references: &Amounts<'_>,
    replies: &Replies<'_>,
    at: crate::At,
) -> Option<Finding> {
    let Entry::Markup(ordered) = line.entry else {
        return None;
    };
    let list = listed(&line.references, references);
    let kind = markup(ordered.markup_type.as_deref());
    let base = basis.surcharge_base(&kind, list.as_ref())?;
    if !line.active() || base == 0 {
        return None;
    }
    match replies.get(&line.number) {
        Some(Some(Entry::Markup(billed))) => {
            let stated = billed.it_markup.as_ref()?;
            (stated.value() != base).then_some((
                crate::At::child(billed.at, "ITMarkup"),
                &generated::INVOICE_MARKUP_BASE,
            ))
        }
        None if surcharge(
            base,
            ordered.markup.as_ref()?,
            ordered.discount_pcnt.as_ref(),
        ) != 0 =>
        {
            Some((at, &generated::INVOICE_MARKUP_MISSING))
        }
        _ => None,
    }
}

pub(super) fn check(
    contract: &Statement<'_>,
    invoice: &Statement<'_>,
    replies: &Replies<'_>,
    out: &mut Findings,
) {
    if !invoice.bill || !contract.lines.iter().any(|line| line.entry.is_markup()) {
        return;
    }
    let zero = BigDecimal::default();
    let amounts: Amounts<'_> = contract
        .lines
        .iter()
        .filter_map(|line| {
            let item = line.entry.item()?;
            Some((
                item.id.as_deref()?,
                (billed(line, replies, &zero)?, item.qty.as_ref()),
            ))
        })
        .collect();
    let mut groups = HashMap::new();
    for line in &contract.lines {
        let basis: &mut Basis = groups.entry(&line.number.categories).or_default();
        if let Entry::Item(item) = line.entry {
            basis.include(yes(item.markup_it.as_ref()), billed(line, replies, &zero));
        } else if let Some((at, rule)) = compare(line, basis, &amounts, replies, invoice.at) {
            out.report(at, rule);
        }
    }
}
