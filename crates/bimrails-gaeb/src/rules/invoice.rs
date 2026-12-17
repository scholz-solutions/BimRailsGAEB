//! Rules on item amounts, totals, surcharges and positions of X89 and X89B invoices.
//! `check` judges the amounts an invoice states; `crate::invoice` compares an
//! invoice with its contract.
use super::{Findings, generated};
use crate::{
    At, Decimal, Profile,
    bill::{
        entry::{Entry, token, whole},
        section::{adjustment, categories, totals},
    },
    generated::central::{self, Element, ItemlistMember},
    invoice::unapproved,
    model::walk,
    pricing::{self, Adjustment},
};
use bigdecimal::BigDecimal;
use std::collections::HashMap;

struct Subtotal {
    net: BigDecimal,
    total_error: bool,
    discount_error: bool,
}

impl Subtotal {
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "Adding invoice parts preserves the largest decimal scale"
    )]
    fn reconcile(
        mut parts: impl Iterator<Item = Option<BigDecimal>>,
        declared: Option<&Decimal>,
        adjustment: Option<&Adjustment>,
        discounted: Option<&Decimal>,
    ) -> Option<Self> {
        // A section without billed amounts sums to zero (§2.1.2).
        let sum = parts.try_fold(BigDecimal::from(0), |sum, value| Some(sum + value?))?;
        let total_error = declared.is_some_and(|v| v.value() != &sum);
        // GAEB 3.2 §4.6.16, 3.3/3.4 §4.6.17 Nr. 5: only rounded amounts carry upwards.
        let net = adjustment.map_or_else(|| sum.clone(), |change| change.apply(&sum));
        let discount_error = matches!(
            adjustment,
            Some(Adjustment::Percent(_) | Adjustment::Amount(_))
        ) && discounted.is_none_or(|v| v.value() != &net);
        Some(Self {
            net,
            total_error,
            discount_error,
        })
    }
}

// Whether the amount a position states differs from its billed quantity or
// surcharge base at its rate.
fn amount_differs(entry: Entry<'_>) -> Option<bool> {
    let total = entry.total()?;
    let expected = match entry {
        Entry::Item(x) => {
            pricing::line_amounts(
                x.bill_qty.as_ref()?,
                x.up.as_ref()?,
                x.discount_pcnt.as_ref(),
            )
            .after_discount
            .0
        }
        Entry::Markup(x) => pricing::surcharge(
            x.it_markup.as_ref()?.value(),
            x.markup.as_ref()?,
            x.discount_pcnt.as_ref(),
        ),
    };
    Some(total.value() != &expected)
}

fn position(entry: Entry<'_>, out: &mut Findings) {
    let (number, status) = match entry {
        Entry::Item(x) => (x.co_no.as_ref(), x.co_status.as_deref()),
        Entry::Markup(x) => (x.co_no.as_ref(), x.co_status.as_deref()),
    };
    let supplement = whole::<u16>(number).and_then(crate::bill::SupplementNumber::new);
    if unapproved(supplement, status) {
        let at = if status.is_some() {
            At::child(entry.at(), "COStatus")
        } else {
            At::of(entry.at())
        };
        out.report(at, &generated::INVOICE_APPROVAL);
    }
    if amount_differs(entry) == Some(true) {
        out.report(At::child(entry.at(), "IT"), &generated::INVOICE_AMOUNT);
    }
    // GAEB 3.2 §8.3: images are not transmitted in invoice texts.
    let own = match entry {
        Entry::Item(x) => Element::Item(x),
        Entry::Markup(x) => Element::MarkupItem(x),
    };
    walk("Item", own, &mut |trail| {
        if let Some((_, Element::Image(image))) = trail.last() {
            out.report(At::of(image.at), &generated::INVOICE_IMAGE);
        }
    });
}

// The net amounts of the sections computed so far, by where each starts.
type Computed = HashMap<usize, BigDecimal>;

fn subtotal(section: Element<'_>, computed: &Computed, out: &mut Findings) -> Option<BigDecimal> {
    let stated = totals(section)?;
    let body = match section {
        Element::BoQ(b) => b.boq_body.as_deref(),
        Element::BoQCtgy(c) => c.boq_body.as_deref(),
        _ => None,
    }?;
    let amounts: Vec<_> = match &body.itemlist {
        Some(list) => list
            .items
            .iter()
            .filter_map(|row| match row {
                ItemlistMember::Item(x) => Some(x.it.as_ref().map(|v| v.value().clone())),
                ItemlistMember::MarkupItem(x) => Some(x.it.as_ref().map(|v| v.value().clone())),
                _ => None,
            })
            .collect(),
        None => categories(body)
            .map(|c| computed.get(&c.at.start()).cloned())
            .collect(),
    };
    reconciled(stated, amounts.into_iter(), out)
}

// GAEB 3.2–3.4 §2.1.2: a lot group sums the net totals of its lots.
fn lot_group(
    group: &central::LotGrp,
    lots: &HashMap<&str, usize>,
    computed: &Computed,
    out: &mut Findings,
) -> Option<BigDecimal> {
    let stated = group.totals.as_deref()?;
    let amounts = group.ref_lot_no.iter().map(|lot| {
        let id = token(lot.id_ref.as_deref()?);
        computed.get(lots.get(id)?).cloned()
    });
    reconciled(stated, amounts, out)
}

fn reconciled(
    stated: &central::Totals,
    amounts: impl Iterator<Item = Option<BigDecimal>>,
    out: &mut Findings,
) -> Option<BigDecimal> {
    let outcome = Subtotal::reconcile(
        amounts,
        stated.total.as_ref(),
        adjustment(stated).ok()?.as_ref(),
        stated.tot_after_disc.as_ref(),
    )?;
    let at = |name, present: bool| {
        if present {
            At::child(stated.at, name)
        } else {
            At::of(stated.at)
        }
    };
    if outcome.total_error {
        out.report(
            at("Total", stated.total.is_some()),
            &generated::INVOICE_TOTAL,
        );
    }
    if outcome.discount_error {
        out.report(
            at("TotAfterDisc", stated.tot_after_disc.is_some()),
            &generated::INVOICE_DISCOUNT,
        );
    }
    Some(outcome.net)
}

// The totals of the bill, its categories and its lot groups, innermost first
// to compute, in document order to report.
fn sums(bill: &central::BoQ, out: &mut Findings) {
    let mut sections = Vec::new();
    walk("BoQ", Element::BoQ(bill), &mut |trail| {
        if let Some(&(_, e @ (Element::BoQ(_) | Element::BoQCtgy(_)))) = trail.last() {
            sections.push(e);
        }
    });
    let start = out.len();
    let mut computed = Computed::new();
    let mut lots = HashMap::new();
    for section in sections.into_iter().rev() {
        let id = match section {
            Element::BoQ(b) => b.id.as_deref(),
            Element::BoQCtgy(c) => c.id.as_deref(),
            _ => None,
        };
        if let Some(id) = id {
            lots.insert(token(id), section.at().start());
        }
        if let Some(net) = subtotal(section, &computed, out) {
            computed.insert(section.at().start(), net);
        }
    }
    for group in &bill.lot_grp {
        lot_group(group, &lots, &computed, out);
    }
    out.sort_from(start);
}

pub(crate) fn check(root: &central::Root, profile: Profile, out: &mut Findings) {
    if profile.family != crate::Family::Invoice {
        return;
    }
    let (name, element) = root.element();
    walk(name, element, &mut |trail| {
        if let Some(entry) = Entry::of(trail) {
            position(entry, out);
        }
    });
    let bill = root
        .gaeb()
        .and_then(|g| g.invoice.as_deref())
        .and_then(|i| i.boq.as_deref());
    if let Some(bill) = bill {
        sums(bill, out);
    }
}
