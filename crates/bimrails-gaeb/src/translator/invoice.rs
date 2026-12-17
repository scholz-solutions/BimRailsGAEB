//! Reads X89 and X89B invoices and the X86 contract they bill against from
//! the central model. It collects invoice amount observations and checks an
//! invoice against its contract.

use super::{
    Source,
    award::references,
    boq::{self, Entry, position_number, token, whole, yes},
};
use crate::Phase;
use crate::{
    At, Decimal, Diagnostic, Document, Profile,
    generated::central::{self, Element},
    invoice::{Line, Statement, unapproved},
    model::walk,
    rules::invoice::{Observation, Subtotal},
};

use bigdecimal::BigDecimal;
use std::collections::HashMap;

type Observations = Vec<(At, Observation)>;

fn amount(entry: Entry<'_>) -> Option<(At, Observation)> {
    let total = entry.total()?;
    let (base, rate, discount) = match entry {
        Entry::Item(x) => (
            x.bill_qty.as_ref()?,
            x.up.as_ref()?,
            x.discount_pcnt.as_ref(),
        ),
        Entry::Markup(x) => (
            x.it_markup.as_ref()?,
            x.markup.as_ref()?,
            x.discount_pcnt.as_ref(),
        ),
    };
    Some((
        At::child(entry.at(), "IT"),
        Observation::amount(entry.is_markup(), base, rate, discount, total),
    ))
}

fn body(section: Element<'_>) -> Option<&central::BoQBody> {
    match section {
        Element::BoQ(b) => b.boq_body.as_deref(),
        Element::BoQCtgy(c) => c.boq_body.as_deref(),
        _ => None,
    }
}

fn subtotal(
    section: Element<'_>,
    computed: &HashMap<usize, BigDecimal>,
    findings: &mut Observations,
) -> Option<BigDecimal> {
    let totals = boq::totals(section)?;
    let body = body(section)?;
    let amounts: Vec<_> = match &body.itemlist {
        Some(list) => list
            .items
            .iter()
            .filter_map(|row| match row {
                central::ItemlistMember::Item(x) => Some(x.it.as_ref().map(|v| v.value().clone())),
                central::ItemlistMember::MarkupItem(x) => {
                    Some(x.it.as_ref().map(|v| v.value().clone()))
                }
                _ => None,
            })
            .collect(),
        None => boq::categories(body)
            .map(|c| computed.get(&c.at.start()).cloned())
            .collect(),
    };
    reconciled(totals, amounts.into_iter(), findings)
}

// GAEB 3.2–3.4 §2.1.2: a lot group sums the net totals of its lots.
fn lot_group(
    group: &central::LotGrp,
    lots: &HashMap<&str, usize>,
    computed: &HashMap<usize, BigDecimal>,
    findings: &mut Observations,
) -> Option<BigDecimal> {
    let totals = group.totals.as_deref()?;
    let amounts = group.ref_lot_no.iter().map(|lot| {
        let id = token(lot.id_ref.as_deref()?);
        computed.get(lots.get(id)?).cloned()
    });
    reconciled(totals, amounts, findings)
}

fn reconciled(
    totals: &central::Totals,
    amounts: impl Iterator<Item = Option<BigDecimal>>,
    findings: &mut Observations,
) -> Option<BigDecimal> {
    let outcome = Subtotal::reconcile(
        amounts,
        totals.total.as_ref(),
        boq::adjustment(totals).ok()?.as_ref(),
        totals.tot_after_disc.as_ref(),
    )?;
    let at = |name, present: bool| {
        if present {
            At::child(totals.at, name)
        } else {
            At::of(totals.at)
        }
    };
    if outcome.total_error {
        findings.push((at("Total", totals.total.is_some()), Observation::Total));
    }
    if outcome.discount_error {
        findings.push((
            at("TotAfterDisc", totals.tot_after_disc.is_some()),
            Observation::Discount,
        ));
    }
    Some(outcome.net)
}

fn change(entry: Entry<'_>) -> (Option<&Decimal>, Option<&String>) {
    match entry {
        Entry::Item(x) => (x.co_no.as_ref(), x.co_status.as_ref()),
        Entry::Markup(x) => (x.co_no.as_ref(), x.co_status.as_ref()),
    }
}

fn supplement(entry: Entry<'_>) -> Option<crate::bill::SupplementNumber> {
    whole::<u16>(change(entry).0).and_then(crate::bill::SupplementNumber::new)
}

/// The family element of a document, such as Award or Invoice.
pub(super) fn family<'a>(root: &'a central::Root, name: &str) -> Option<Element<'a>> {
    let (root_name, element) = root.element();
    let mut found = None;
    walk(root_name, element, &mut |trail| {
        if let [_, (n, e)] = trail
            && *n == name
            && found.is_none()
        {
            found = Some(*e);
        }
    });
    found
}

pub(super) fn observe(root: &central::Root, profile: Profile) -> Observations {
    if profile.family != crate::Family::Invoice {
        return Vec::new();
    }
    let (name, element) = root.element();
    let mut findings: Observations = Vec::new();
    for (_, entry) in boq::entries(name, element) {
        let (_, status) = change(entry);
        let at = if status.is_some() {
            At::child(entry.at(), "COStatus")
        } else {
            At::of(entry.at())
        };
        findings.push((
            at,
            Observation::Status(unapproved(supplement(entry), status.map(String::as_str))),
        ));
        findings.extend(amount(entry));
        // GAEB 3.2 §8.3: images are not transmitted in invoice texts.
        let own = match entry {
            Entry::Item(x) => Element::Item(x),
            Entry::Markup(x) => Element::MarkupItem(x),
        };
        walk("Item", own, &mut |trail| {
            if let Some((_, Element::Image(image))) = trail.last() {
                findings.push((At::of(image.at), Observation::Image));
            }
        });
    }
    let bill = root
        .gaeb()
        .and_then(|g| g.invoice.as_deref())
        .and_then(|i| i.boq.as_deref());
    if let Some(bill) = bill {
        let mut sections = Vec::new();
        walk("BoQ", Element::BoQ(bill), &mut |trail| {
            if let Some(&(_, e @ (Element::BoQ(_) | Element::BoQCtgy(_)))) = trail.last() {
                sections.push(e);
            }
        });
        let mut computed = HashMap::new();
        let mut sums = vec![];
        let mut lots = HashMap::new();
        for section in sections.into_iter().rev() {
            if let Some(id) = boq::id(section) {
                lots.insert(token(id), section.at().start());
            }
            if let Some(net) = subtotal(section, &computed, &mut sums) {
                computed.insert(section.at().start(), net);
            }
        }
        for group in &bill.lot_grp {
            lot_group(group, &lots, &computed, &mut sums);
        }
        sums.sort_by_key(|(at, _)| *at);
        findings.extend(sums);
    }
    findings
}

/// The positions of an X86 contract or an X89/X89B invoice.
pub(super) fn project<'a>(
    root: &'a central::Root,
    profile: Profile,
    src: Source<'_>,
) -> Result<Statement<'a>, Diagnostic> {
    let name = profile.family.as_str();
    let family = family(root, name).ok_or_else(|| {
        let (_, element) = root.element();
        src.error(
            At::of(element.at()),
            "gaeb.missing",
            &format!("missing {name}"),
        )
    })?;
    let contract = profile.phase == Phase::X86;
    let mut lines = vec![];
    for (trail, entry) in boq::entries("family", family) {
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

impl crate::Translated<'_, crate::central::Award> {
    /// Check billed amounts, position numbers, cancellations and approvals against this X86.
    /// A line without UP uses the matching contract unit price and discount for its `BillQty`.
    ///
    /// # Errors
    /// Requires X86 and X89 or X89B with identifiable position numbers.
    pub fn check_invoice(&self, reply: &Document) -> Result<Vec<Diagnostic>, crate::Error> {
        let source = self.source.identified()?;
        let target = reply.identified()?;
        if source.phase != Phase::X86 || !matches!(target.phase, Phase::X89 | Phase::X89B) {
            return Err(Diagnostic::unlocated("gaeb.phase", "expected X86 and X89 or X89B").into());
        }
        let findings = self
            .source
            .invoice_model()?
            .compare(&reply.invoice_model()?);
        let issues = reply
            .content
            .observations
            .check_invoice(target.rules(), &findings);
        Ok(Document::with_header(
            reply.report(issues),
            reply,
            &[self.source],
        ))
    }
}

impl<'a> crate::Translated<'a, central::Invoice> {
    /// Billed quantities and amounts including markups, in bill order.
    #[must_use]
    pub fn lines(&self) -> Vec<crate::Line<'a>> {
        let src = self.source.source();
        boq::entries("Invoice", Element::Invoice(self.data))
            .into_iter()
            .map(|(trail, entry)| crate::Line {
                id: entry.id(),
                number: position_number(&trail, entry, src).ok(),
                quantity: entry.item().and_then(|x| x.bill_qty.as_ref()),
                unit_price: entry.item().and_then(|x| x.up.as_ref()),
                total: match entry {
                    Entry::Item(x) => x.it.as_ref(),
                    Entry::Markup(x) => x.it.as_ref(),
                },
                source: crate::Span(At::of(entry.at())),
            })
            .collect()
    }
}
