//! XML boundary for X89 and X89B invoices and the X86 contract they bill against.
//! It collects invoice amount observations and checks an invoice against its contract.

use super::{
    Node,
    award::totals::{adjustment, number},
    fields::{child, position_number, required, supplement_number, text},
    positions,
};
use crate::{
    Decimal, Diagnostic, Document, Profile,
    invoice::{Line, Pricing, Quantity, Statement, Terms, unapproved},
    rules::invoice::{Observation, Subtotal},
};

use bigdecimal::BigDecimal;
use std::collections::HashMap;

fn amount(node: Node<'_, '_>) -> Option<(usize, Observation)> {
    let markup = node.tag_name().name() == "MarkupItem";
    let (base, rate) = if markup {
        ("ITMarkup", "Markup")
    } else {
        ("BillQty", "UP")
    };
    let number = |name| Decimal::parse(&text(node, name)?);
    let total = child(node, "IT")?;
    let discount = match child(node, "DiscountPcnt") {
        Some(_) => Some(number("DiscountPcnt")?),
        None => None,
    };
    Some((
        total.range().start,
        Observation::amount(
            markup,
            &number(base)?,
            &number(rate)?,
            discount.as_ref(),
            &number("IT")?,
        ),
    ))
}

fn subtotal(
    section: Node<'_, '_>,
    ns: &str,
    computed: &mut HashMap<usize, BigDecimal>,
    findings: &mut Vec<(usize, Observation)>,
) -> Option<BigDecimal> {
    let totals = child(child(section, "BoQInfo").unwrap_or(section), "Totals")?;
    let body = child(section, "BoQBody")?;
    let container = child(body, "Itemlist").unwrap_or(body);
    let amounts = container.children().filter_map(|row| {
        if row.has_tag_name((ns, "BoQCtgy")) {
            Some(computed.get(&row.range().start).cloned())
        } else if row.has_tag_name((ns, "Item")) || row.has_tag_name((ns, "MarkupItem")) {
            Some(number(row, "IT").ok().flatten().map(|v| v.value().clone()))
        } else {
            None
        }
    });
    reconciled(totals, amounts, findings)
}

// GAEB 3.2–3.4 §2.1.2: a lot group sums the net totals of its lots.
fn lot_group(
    group: Node<'_, '_>,
    ns: &str,
    lots: &HashMap<&str, usize>,
    computed: &HashMap<usize, BigDecimal>,
    findings: &mut Vec<(usize, Observation)>,
) -> Option<BigDecimal> {
    let totals = child(group, "Totals")?;
    let amounts = group
        .children()
        .filter(|n| n.has_tag_name((ns, "RefLotNo")))
        .map(|lot| {
            let id = super::fields::token(lot.attribute("IDRef")?);
            computed.get(lots.get(id)?).cloned()
        });
    reconciled(totals, amounts, findings)
}

fn reconciled(
    totals: Node<'_, '_>,
    amounts: impl Iterator<Item = Option<BigDecimal>>,
    findings: &mut Vec<(usize, Observation)>,
) -> Option<BigDecimal> {
    let outcome = Subtotal::reconcile(
        amounts,
        number(totals, "Total").ok()?.as_ref(),
        adjustment(totals).ok()?.as_ref(),
        number(totals, "TotAfterDisc").ok()?.as_ref(),
    )?;
    let at = |name| child(totals, name).unwrap_or(totals).range().start;
    if outcome.total_error {
        findings.push((at("Total"), Observation::Total));
    }
    if outcome.discount_error {
        findings.push((at("TotAfterDisc"), Observation::Discount));
    }
    Some(outcome.net)
}

pub(super) fn observe(root: Node<'_, '_>, profile: Profile) -> Vec<(usize, Observation)> {
    if profile.family != crate::Family::Invoice {
        return Vec::new();
    }
    let ns = profile.namespace;
    let mut findings: Vec<_> = positions(root, ns)
        .flat_map(|node| {
            let at = child(node, "COStatus").unwrap_or(node).range().start;
            let status = Observation::Status(unapproved(
                supplement_number(node),
                text(node, "COStatus").as_deref(),
            ));
            // GAEB 3.2 §8.3: images are not transmitted in invoice texts.
            let images = node
                .descendants()
                .filter(|n| n.has_tag_name((ns, "image")))
                .map(|n| (n.range().start, Observation::Image));
            std::iter::once((at, status))
                .chain(amount(node))
                .chain(images)
        })
        .collect();
    if let Some(bill) = child(root, "Invoice").and_then(|invoice| child(invoice, "BoQ")) {
        let mut computed = HashMap::new();
        let mut sums = vec![];
        let mut lots = HashMap::new();
        for section in bill
            .descendants()
            .rev()
            .filter(|n| n.has_tag_name((ns, "BoQCtgy")) || *n == bill)
        {
            if let Some(id) = section.attribute("ID") {
                lots.insert(super::fields::token(id), section.range().start);
            }
            if let Some(net) = subtotal(section, ns, &mut computed, &mut sums) {
                computed.insert(section.range().start, net);
            }
        }
        for group in bill.children().filter(|n| n.has_tag_name((ns, "LotGrp"))) {
            lot_group(group, ns, &lots, &computed, &mut sums);
        }
        sums.sort_by_key(|(at, _)| *at);
        findings.extend(sums);
    }
    findings
}

fn quantity(node: Node<'_, '_>, contract: bool) -> Option<Quantity> {
    if contract {
        return (text(node, "LumpSumItem").as_deref() == Some("Yes")).then_some(Quantity::LumpSum);
    }
    let billed = child(node, "BillQty")?;
    Some(Quantity::Billed {
        at: billed.range().start,
        value: Decimal::parse(&super::scalar(billed)?)?,
    })
}

fn terms(node: Node<'_, '_>, contract: bool) -> Option<Terms> {
    let number = |name| Decimal::parse(&text(node, name)?);
    let unit = text(node, "QU")?;
    if contract {
        let discount = match child(node, "DiscountPcnt") {
            Some(_) => Some(number("DiscountPcnt")?),
            None => None,
        };
        Some(Terms::Contract {
            price: number("UP")?,
            discount,
            unit,
        })
    } else if child(node, "UP").is_none() {
        Some(Terms::Unpriced {
            unit_at: child(node, "QU")?.range().start,
            total: number("IT")?,
            unit,
            at: child(node, "IT")?.range().start,
        })
    } else {
        None
    }
}

fn pricing(node: Node<'_, '_>, ns: &str, contract: bool) -> Result<Pricing, Diagnostic> {
    let number = |name| Decimal::parse(&text(node, name)?);
    let is_markup = node.has_tag_name((ns, "MarkupItem"));
    Ok(match (contract, is_markup) {
        (true, false) => Pricing::OrderedItem {
            id: node.attribute("ID").map(str::to_owned),
            marked: text(node, "MarkupIt").as_deref() == Some("Yes"),
            quantity: number("Qty"),
        },
        (true, true) => Pricing::OrderedMarkup {
            kind: super::award::markup(node),
            rate: number("Markup"),
            discount: number("DiscountPcnt"),
            references: super::award::totals::references(node, ns)?,
        },
        (false, false) => Pricing::BilledItem(number("IT")),
        (false, true) => Pricing::BilledMarkup {
            basis: child(node, "ITMarkup")
                .and_then(|n| Some((n.range().start, number("ITMarkup")?))),
            total: number("IT"),
        },
    })
}

pub(super) fn project(root: Node<'_, '_>, profile: Profile) -> Result<Statement, Diagnostic> {
    let family = required(root, profile.family.as_str())?;
    let ns = profile.namespace;
    let contract = profile.phase == "86";
    let mut lines = vec![];
    for node in positions(family, ns) {
        let cancelled = text(node, "NotAppl").as_deref() == Some("Yes")
            || node.ancestors().any(|a| {
                a.has_tag_name((ns, "BoQCtgy")) && text(a, "NotApplBoQ").as_deref() == Some("Yes")
            });
        let supplement = supplement_number(node);
        lines.push(Line {
            id: node.attribute("ID").map(str::to_owned),
            price: text(node, "UP").as_deref().and_then(Decimal::parse),
            offset: node.range().start,
            number: position_number(node, ns)?,
            supplement,
            unapproved: unapproved(supplement, text(node, "COStatus").as_deref()),
            cancelled,
            quantity: quantity(node, contract),
            terms: terms(node, contract),
            pricing: pricing(node, ns, contract)?,
        });
    }
    Ok(Statement {
        offset: family.range().start,
        bill: child(family, "BoQ").is_some(),
        lines,
    })
}

impl crate::Translated<'_, crate::Award> {
    /// Check billed amounts, position numbers, cancellations and approvals against this X86.
    /// A line without UP uses the matching contract unit price and discount for its `BillQty`.
    ///
    /// # Errors
    /// Requires X86 and X89 or X89B with identifiable position numbers.
    pub fn check_invoice(&self, reply: &Document) -> Result<Vec<Diagnostic>, crate::Error> {
        let source = self.source.identified()?;
        let target = reply.identified()?;
        if source.phase != "86" || !matches!(target.phase.as_str(), "89" | "89B") {
            return Err(Diagnostic::unlocated("gaeb.phase", "expected X86 and X89 or X89B").into());
        }
        let findings = self.source.invoice_model()?.compare(reply.invoice_model()?);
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
