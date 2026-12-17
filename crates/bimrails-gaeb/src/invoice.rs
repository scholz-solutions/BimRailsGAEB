//! Invoice lines checked against their contract, and contract positions prepared for billing.
//! Implements GAEB 3.2 §§8.4.8–10 and 3.3/3.4 §§8.1.3.7–9, 8.2.2.7–9.

mod markup;

use crate::{
    At, Decimal, Diagnostic, Phase, PositionNumber, Profile,
    award::{
        Award, Position,
        contract::{Prices, price},
        read::references,
    },
    bill::entry::{self, Entry, position_number, yes},
    bill::{MarkupReference, Portion, SupplementNumber},
    generated::central::{self, Element},
    locations::Source,
    pricing::Measure,
    rules::{
        Finding, Findings, Issue, generated,
        items::{LUMP_SUM, exceeds_lump_sum},
    },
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

    pub(crate) fn supplement(&self) -> Option<SupplementNumber> {
        self.entry.supplement()
    }

    pub(crate) fn unapproved(&self) -> bool {
        unapproved(self.entry)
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

/// The positions of an X86 contract or an X89/X89B invoice.
pub(crate) fn read<'a>(
    root: &'a central::Root,
    profile: Profile,
    src: Source<'_>,
) -> Result<Statement<'a>, Diagnostic> {
    let family = root.family(profile.family).ok_or_else(|| {
        let (_, element) = root.element();
        src.error(
            At::of(element.at()),
            "gaeb.missing",
            &format!("missing {}", profile.family.as_str()),
        )
    })?;
    let contract = profile.phase == Phase::X86;
    let mut lines = vec![];
    for (trail, entry) in entry::entries("family", family) {
        let cancelled = match entry {
            Entry::Item(x) => yes(x.not_appl.as_ref()),
            Entry::Markup(x) => yes(x.not_appl.as_ref()),
        } || trail
            .iter()
            .any(|(_, e)| matches!(e, Element::BoQCtgy(c) if yes(c.not_appl_boq.as_ref())));
        lines.push(Line {
            number: position_number(&trail, entry, src)?,
            cancelled,
            references: match entry {
                Entry::Markup(x) if contract => references(x, src)?,
                _ => Vec::new(),
            },
            entry,
        });
    }
    let has_bill = match family {
        Element::Award(a) => a.boq.is_some(),
        Element::Invoice(i) => i.boq.is_some(),
        _ => false,
    };
    Ok(Statement {
        at: At::of(family.at()),
        bill: has_bill,
        lines,
    })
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
pub(crate) fn unapproved(entry: Entry<'_>) -> bool {
    entry.supplement().is_some() && entry.change().1 != Some("Approved")
}

fn excluded(line: &Position) -> bool {
    line.unit_only || line.terms.cancelled || unapproved(line.entry)
}

// GAEB 3.2 §8.4.10, 3.3/3.4 §§8.1.3.9, 8.2.2.9: markups are billed
// proportionally, so a contract SubQty covers its share of the billed amount.
fn proportional(bill: &mut Award) {
    let ordered: HashMap<&str, Option<&Decimal>> = bill
        .positions
        .iter()
        .filter_map(|p| Some((p.entry.id()?, p.terms.quantity)))
        .collect();
    for reference in bill.positions.iter_mut().flat_map(|p| &mut p.references) {
        if let Some(Portion::Quantity(sub)) = &reference.portion {
            reference.portion = Some(Portion::Share {
                sub: sub.clone(),
                contract: ordered
                    .get(reference.id.as_str())
                    .copied()
                    .flatten()
                    .cloned(),
            });
        }
    }
}

pub(crate) struct Billing {
    pub prices: Prices,
    pub open: Vec<Issue>,
}

pub(crate) fn prepare<'a>(
    bill: &mut Award<'a>,
    quantities: &'a BTreeMap<String, Decimal>,
) -> Result<Billing, Issue> {
    let mut ids = HashSet::new();
    let mut open = Vec::new();
    let mut supplied = 0usize;
    proportional(bill);
    for line in &mut bill.positions {
        let at = line.offset();
        let id = line
            .entry
            .id()
            .filter(|id| ids.insert(*id))
            .ok_or_else(|| {
                Issue::new(
                    at,
                    "phase.input",
                    "missing or duplicate contract ID",
                    SOURCE,
                )
            })?;
        if excluded(line) {
            bill.omitted.insert(id.to_owned());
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
            let lump_sum = line
                .entry
                .item()
                .is_some_and(|i| yes(i.lump_sum_item.as_ref()));
            if lump_sum && exceeds_lump_sum(q) {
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
        line.terms.quantity = qty;
        // An implicit contract quantity of one is not an invoice quantity.
        if line.terms.measure == Measure::LumpSum {
            line.terms.measure = Measure::Stated;
        }
    }
    if supplied != quantities.len() {
        return Err(Issue::new(
            bill.offset,
            "phase.input",
            "quantity for unknown or excluded position",
            SOURCE,
        ));
    }
    bill.positions
        .retain(|p| p.entry.id().is_some_and(|id| !bill.omitted.contains(id)));
    Ok(Billing {
        prices: price(bill, bill),
        open,
    })
}
