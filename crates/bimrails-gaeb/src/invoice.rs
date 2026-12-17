//! Invoice lines checked against their contract, and contract positions prepared for billing.
//! Implements GAEB 3.2 §§8.4.8–10 and 3.3/3.4 §§8.1.3.7–9, 8.2.2.7–9.

mod markup;

use crate::{
    Decimal, PositionNumber,
    award::{
        Award, Position,
        contract::{Prices, price},
    },
    bill::entry::{Entry, whole, yes},
    bill::{MarkupReference, Portion, SupplementNumber},
    rules::{Finding, Findings, Issue, LUMP_SUM, exceeds_lump_sum, generated},
};
use std::collections::{BTreeMap, HashMap, HashSet};

/// The positions of an invoice or a contract, by their numbers.
pub(crate) struct Statement<'a> {
    pub(crate) at: crate::At,
    /// Whether the document has a bill at all.
    pub(crate) bill: bool,
    pub(crate) lines: Vec<Line<'a>>,
}

/// A position of the bill, with its number and what the categories above
/// it say about it.
pub(crate) struct Line<'a> {
    pub entry: Entry<'a>,
    pub number: PositionNumber,
    /// Not applicable, itself or by a category above it.
    pub cancelled: bool,
    /// The positions a contract markup applies to.
    pub references: Vec<MarkupReference>,
}

impl Line<'_> {
    fn at(&self) -> crate::At {
        crate::At::of(self.entry.at())
    }

    // tgItem/CONo and COStatus.
    fn change(&self) -> (Option<&Decimal>, Option<&str>) {
        match self.entry {
            Entry::Item(x) => (x.co_no.as_ref(), x.co_status.as_deref()),
            Entry::Markup(x) => (x.co_no.as_ref(), x.co_status.as_deref()),
        }
    }

    pub(crate) fn supplement(&self) -> Option<SupplementNumber> {
        whole::<u16>(self.change().0).and_then(SupplementNumber::new)
    }

    pub(crate) fn unapproved(&self) -> bool {
        unapproved(self.supplement(), self.change().1)
    }

    fn active(&self) -> bool {
        !self.cancelled && !self.unapproved()
    }

    // GAEB 3.2 §4.6.16, 3.3/3.4 §4.6.17 and X89/B tgItem. Omitting
    // the price sequence omits its discount too. Use the same contract unit.
    fn contract_total(&self, original: &Self) -> Option<Finding> {
        let item = self.entry.item()?;
        let quantity = item.bill_qty.as_ref()?;
        if item.up.is_some() {
            return None;
        }
        let total = item.it.as_ref()?;
        let unit = item.qu.as_ref()?;
        let ordered = original.entry.item()?;
        let price = ordered.up.as_ref()?;
        if Some(unit) != ordered.qu.as_ref() {
            return ordered.qu.is_some().then_some((
                crate::At::child(item.at, "QU"),
                &generated::INVOICE_CONTRACT_UNIT,
            ));
        }
        let expected =
            crate::pricing::line_amounts(quantity, price, ordered.discount_pcnt.as_ref());
        (&expected.after_discount != total.number()).then_some((
            crate::At::child(item.at, "IT"),
            &generated::INVOICE_CONTRACT_AMOUNT,
        ))
    }
}

impl Statement<'_> {
    /// Report where an invoice departs from the contract it bills.
    pub(crate) fn compare(&self, invoice: &Self, out: &mut Findings) {
        if self.bill && !invoice.bill {
            out.report(invoice.at, &generated::INVOICE_BILL);
        }
        let mut index = HashMap::new();
        for line in &self.lines {
            index
                .entry(&line.number)
                .and_modify(|entry| *entry = None)
                .or_insert(Some(line));
        }
        let mut replies = HashMap::new();
        for line in &invoice.lines {
            let at = line.at();
            let Some(Some(original)) = index.get(&line.number) else {
                replies.insert(&line.number, None);
                out.report(at, &generated::INVOICE_POSITION);
                continue;
            };
            if replies.insert(&line.number, Some(line.entry)).is_some()
                || line.entry.is_markup() != original.entry.is_markup()
            {
                replies.insert(&line.number, None);
                out.report(at, &generated::INVOICE_POSITION);
            }
            if let Some((at, rule)) = line.contract_total(original) {
                out.report(at, rule);
            }
            if let (Some(contract), Some(billed)) = (original.entry.item(), line.entry.item())
                && yes(contract.lump_sum_item.as_ref())
                && let Some(value) = &billed.bill_qty
                && exceeds_lump_sum(value)
            {
                out.report(
                    crate::At::child(billed.at, "BillQty"),
                    &generated::INVOICE_LUMP_QUANTITY,
                );
            }
            if original.cancelled {
                out.report(at, &generated::INVOICE_CANCELLED);
            }
            if original.supplement() != line.supplement() || original.unapproved() {
                out.report(at, &generated::INVOICE_CHANGE);
            }
        }
        markup::check(self, invoice, &replies, out);
    }
}

const SOURCE: &str = "GAEB 3.2 §§8.4.8–10, 3.3/3.4 §§8.1.3.7–9, 8.2.2.7–9 and X89/B tgItem/BillQty";

// GAEB 3.2 §8.4.9, 3.3/3.4 §§8.1.3.8, 8.2.2.8.
pub(crate) fn unapproved(number: Option<SupplementNumber>, status: Option<&str>) -> bool {
    number.is_some() && status != Some("Approved")
}

fn excluded(line: &Position) -> bool {
    let facts = &line.item.facts;
    let status = &facts.content;
    line.unit_only
        || facts.status.cancelled
        || unapproved(status.supplement, status.change_status.as_deref())
}

// GAEB 3.2 §8.4.10, 3.3/3.4 §§8.1.3.9, 8.2.2.9: markups are billed
// proportionally, so a contract SubQty covers its share of the billed amount.
fn proportional(bill: &mut Award) {
    let ordered: HashMap<String, Option<Decimal>> = bill
        .positions
        .iter()
        .filter_map(|p| Some((p.item.id.clone()?, p.item.facts.quantity.clone())))
        .collect();
    for reference in bill.positions.iter_mut().flat_map(|p| &mut p.references) {
        if let Some(Portion::Quantity(sub)) = &reference.portion {
            reference.portion = Some(Portion::Share {
                sub: sub.clone(),
                contract: ordered.get(&reference.id).cloned().flatten(),
            });
        }
    }
}

pub(crate) struct Billing {
    pub prices: Prices,
    pub open: Vec<Issue>,
}

pub(crate) fn prepare(
    bill: &mut Award,
    quantities: &BTreeMap<String, Decimal>,
) -> Result<Billing, Issue> {
    let mut ids = HashSet::new();
    let mut open = Vec::new();
    let mut supplied = 0usize;
    proportional(bill);
    for line in &mut bill.positions {
        let at = line.item.offset;
        let id = line
            .item
            .id
            .as_ref()
            .filter(|id| ids.insert((*id).clone()))
            .ok_or_else(|| {
                Issue::new(
                    at,
                    "phase.input",
                    "missing or duplicate contract ID",
                    SOURCE,
                )
            })?;
        if excluded(line) {
            bill.omitted.insert(id.clone());
            continue;
        }
        if line.markup.is_some() {
            continue;
        }
        let qty = quantities.get(id);
        if let Some(q) = qty {
            if !q.fits(11, 3) {
                return Err(Issue::new(at, "phase.quantity", "invalid BillQty", SOURCE));
            }
            if line.item.facts.lump_sum.declared && exceeds_lump_sum(q) {
                return Err(Issue::new(
                    at,
                    "phase.quantity",
                    "BillQty exceeds one for a contract lump sum",
                    LUMP_SUM,
                ));
            }
            supplied = supplied.saturating_add(1);
        } else {
            open.push(Issue::new(at, "phase.quantity", "missing BillQty", SOURCE));
        }
        let facts = &mut line.item.facts;
        facts.quantity = qty.cloned();
        // An implicit contract quantity of one is not an invoice quantity.
        facts.lump_sum.declared = false;
    }
    if supplied != quantities.len() {
        return Err(Issue::new(
            bill.offset,
            "phase.input",
            "quantity for unknown or excluded position",
            SOURCE,
        ));
    }
    bill.positions.retain(|p| {
        p.item
            .id
            .as_ref()
            .is_some_and(|id| !bill.omitted.contains(id))
    });
    Ok(Billing {
        prices: price(bill, bill),
        open,
    })
}
