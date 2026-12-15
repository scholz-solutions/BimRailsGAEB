mod markup;

use crate::{
    Decimal, PositionNumber,
    award::{
        Award, Issue, Position,
        contract::{Prices, price},
    },
    bill::{Markup, MarkupReference},
    rules::{LUMP_SUM, exceeds_lump_sum, invoice::Observation},
};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug)]
pub(crate) struct Statement {
    pub offset: usize,
    pub bill: bool,
    pub lines: Vec<Line>,
}

#[derive(Debug)]
pub(crate) struct Line {
    pub offset: usize,
    pub number: PositionNumber,
    pub change: Option<u16>,
    pub approved: bool,
    pub cancelled: bool,
    pub pricing: Pricing,
    pub quantity: Option<Quantity>,
    pub terms: Option<Terms>,
}

#[derive(Debug)]
pub(crate) enum Pricing {
    OrderedItem {
        id: Option<String>,
        marked: bool,
    },
    OrderedMarkup {
        kind: Markup,
        rate: Option<Decimal>,
        discount: Option<Decimal>,
        references: Vec<MarkupReference>,
    },
    BilledItem(Option<Decimal>),
    BilledMarkup(Option<(usize, Decimal)>),
}

impl Pricing {
    fn is_markup(&self) -> bool {
        matches!(self, Self::OrderedMarkup { .. } | Self::BilledMarkup(_))
    }
}

#[derive(Debug)]
pub(crate) enum Quantity {
    LumpSum,
    Billed { at: usize, value: Decimal },
}

#[derive(Debug)]
pub(crate) enum Terms {
    Contract {
        price: Decimal,
        discount: Option<Decimal>,
        unit: String,
    },
    Unpriced {
        total: Decimal,
        unit: String,
        unit_at: usize,
        at: usize,
    },
}

// GAEB tgCONo reserves 0 and 999 for the main and entire contract.
pub(crate) fn supplement(change: Option<u16>) -> Option<u16> {
    change.filter(|n| (1..999).contains(n))
}

impl Line {
    // GAEB 3.2 §4.6.16, 3.3/3.4 §4.6.17 and X89/B tgItem. Omitting
    // the price sequence omits its discount too. Use the same contract unit.
    fn contract_total(&self, original: &Self) -> Option<(usize, Observation)> {
        let Quantity::Billed {
            value: quantity, ..
        } = self.quantity.as_ref()?
        else {
            return None;
        };
        let Terms::Unpriced {
            total,
            unit,
            unit_at,
            at,
        } = self.terms.as_ref()?
        else {
            return None;
        };
        let Terms::Contract {
            price,
            discount,
            unit: ordered,
        } = original.terms.as_ref()?
        else {
            return None;
        };
        if unit != ordered {
            return Some((*unit_at, Observation::ContractUnit));
        }
        let expected = crate::pricing::line_amounts(quantity, price, discount.as_ref());
        (&expected.after_discount != total.value()).then_some((*at, Observation::ContractAmount))
    }

    fn supplement(&self) -> Option<u16> {
        supplement(self.change)
    }
}

impl Statement {
    pub fn compare(&self, invoice: &Self) -> Vec<(usize, Observation)> {
        let mut findings = vec![(invoice.offset, Observation::Bill(self.bill, invoice.bill))];
        let mut index = HashMap::new();
        for line in &self.lines {
            index
                .entry(&line.number)
                .and_modify(|entry| *entry = None)
                .or_insert(Some(line));
        }
        let mut replies = HashMap::new();
        for line in &invoice.lines {
            let at = line.offset;
            let Some(Some(original)) = index.get(&line.number) else {
                replies.insert(&line.number, None);
                findings.push((at, Observation::Unknown));
                continue;
            };
            if replies.insert(&line.number, Some(&line.pricing)).is_some()
                || line.pricing.is_markup() != original.pricing.is_markup()
            {
                replies.insert(&line.number, None);
                findings.push((at, Observation::Unknown));
            }
            findings.extend(line.contract_total(original));
            if let (Some(Quantity::LumpSum), Some(Quantity::Billed { at, value })) =
                (&original.quantity, &line.quantity)
                && exceeds_lump_sum(value)
            {
                findings.push((*at, Observation::LumpQuantity));
            }
            if original.cancelled {
                findings.push((at, Observation::Cancelled));
            }
            if original.supplement() != line.supplement()
                || original.supplement().is_some() && !original.approved
            {
                findings.push((at, Observation::Change));
            }
        }
        markup::check(self, invoice, &replies, &mut findings);
        findings
    }
}

const SOURCE: &str = "GAEB 3.2 §§8.4.8–10, 3.3/3.4 §§8.1.3.7–9, 8.2.2.7–9 and X89/B tgItem/BillQty";

fn excluded(line: &Position) -> bool {
    let facts = &line.item.facts;
    let status = &facts.content;
    line.unit_only
        || facts.status.cancelled
        || supplement(status.change_number).is_some()
            && status.change_status.as_deref() != Some("Approved")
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
    let mut supplied = 0;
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
            supplied += 1;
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
