//! X86 to X89 or X89B invoices, from billed quantities or without positions.
use super::{Derivation, Strategy};
use crate::{
    Decimal, Diagnostic, Document, IssueData, invoice,
    rules::invoice::{BILL, IMAGE, Observation},
};
use bigdecimal::BigDecimal;
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, Default)]
enum Scope<'a> {
    #[default]
    Draft,
    Items(&'a BTreeMap<String, Decimal>),
    WithoutItems,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Inputs<'a> {
    details: Option<&'a Document>,
    scope: Scope<'a>,
}

impl crate::Translated<'_, crate::central::Award> {
    /// Derive X89 or X89B from X86. Supply billed quantities by contract ID.
    /// The optional target-phase document supplies invoice details without a `BoQ`.
    ///
    /// # Errors
    /// Rejects invalid quantities, ambiguous or excluded IDs and incompatible details.
    pub fn prepare_invoice(
        &self,
        phase: crate::Phase,
        data: &IssueData<'_>,
        quantities: &BTreeMap<String, Decimal>,
        details: Option<&Document>,
    ) -> Result<Derivation, crate::Error> {
        self.source
            .invoice_with(
                phase.as_str(),
                data,
                Inputs {
                    details,
                    scope: Scope::Items(quantities),
                },
            )
            .map_err(Into::into)
    }
}

impl crate::Translated<'_, crate::central::Award> {
    /// Issue an invoice without positions (GAEB 3.2 §8.4.3, 3.3/3.4 §8.1.3.2).
    /// The caller supplies the invoice details and amounts.
    ///
    /// # Errors
    /// Rejects incompatible details and X89B if the contract contains a bill.
    pub fn prepare_invoice_without_items(
        &self,
        phase: crate::Phase,
        data: &IssueData<'_>,
        details: Option<&Document>,
    ) -> Result<Derivation, crate::Error> {
        self.source
            .invoice_with(
                phase.as_str(),
                data,
                Inputs {
                    details,
                    scope: Scope::WithoutItems,
                },
            )
            .map_err(Into::into)
    }
}

impl Document {
    fn invoice_with(
        &self,
        phase: &str,
        data: &IssueData<'_>,
        billing: Inputs<'_>,
    ) -> Result<Derivation, Diagnostic> {
        let route = self.route(phase)?;
        if !matches!(route.strategy, Strategy::Invoice) {
            return Err(Diagnostic::unlocated(
                "phase.transition",
                "expected X86 to X89 or X89B",
            ));
        }
        self.project(route, data, super::Input::Invoice(billing))
    }
}

// --- On the central model ----------------------------------------------------

use super::derive::{self, Derive, Edit, Edits, plan, steps};
use super::estimate::entries;
use crate::generated::central as c;
use crate::model::{self as cm, Lost};
use std::collections::HashSet;

impl Document {
    // GAEB 3.2 §8.4, 3.3/3.4 §§8.1.3 and 8.2.2: the X89 or X89B of an X86.
    pub(super) fn invoice(
        &self,
        route: &'static super::Transition,
        data: &IssueData<'_>,
        input: Inputs<'_>,
    ) -> Result<Derivation, Diagnostic> {
        let mut derive = Derive::new(self, route, data)?;
        let version = self.identified()?.version;
        let rules = crate::rules::RuleContext::new(route.target, version);
        let source = self
            .central()
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?;
        let root_at = source.element().1.at();
        let award = source
            .gaeb()
            .and_then(|g| g.award.as_deref())
            .ok_or_else(|| {
                self.at(
                    crate::At::of(root_at),
                    "gaeb.missing",
                    "missing Award".into(),
                )
            })?;
        let template = details(input.details, route.target, version)?;
        let empty = BTreeMap::new();
        let mut drop_bill = false;
        let quantities = match input.scope {
            Scope::Draft => &empty,
            Scope::Items(values) => values,
            Scope::WithoutItems => {
                if let Some(bill) = &award.boq {
                    if BILL.rejects(rules, &Observation::Bill(true, false)) {
                        return Err(self.at(
                            crate::At::of(bill.at),
                            "phase.input",
                            format!("{} ({})", BILL.meta.message(), BILL.meta.source()),
                        ));
                    }
                    drop_bill = true;
                }
                &empty
            }
        };
        let mut edits = Edits::new();
        let mut skipped = HashSet::new();
        if !drop_bill && matches!(input.scope, Scope::Draft | Scope::Items(_)) {
            if award.boq.is_none() {
                if !quantities.is_empty() {
                    return Err(self.at(
                        crate::At::of(award.at),
                        "phase.input",
                        "no contract bill for these quantities".into(),
                    ));
                }
            } else {
                self.billing(source, quantities, &mut derive, &mut edits, &mut skipped)?;
            }
        }
        // GAEB 3.2 §8.3: images are not transmitted in invoice texts; the
        // exchange rule omits them, so they are no loss.
        let images = !drop_bill
            && !matches!(input.scope, Scope::WithoutItems)
            && IMAGE.rejects(rules, &Observation::Image);
        derive.transfer();
        derive.edit(edits);
        prune(&mut derive.model, images, &skipped);
        let c::Root::GAEB(gaeb) = &mut derive.model else {
            return Err(Diagnostic::unlocated("gaeb.identity", "no GAEB document"));
        };
        let Some(award) = gaeb.award.take() else {
            return Err(self.at(
                crate::At::of(root_at),
                "gaeb.missing",
                "missing Award".into(),
            ));
        };
        let mut invoice = into_invoice(*award, route.target, drop_bill, &mut derive.dropped);
        if let Some(template) = template {
            take_details(&mut invoice, template);
        }
        gaeb.invoice = Some(Box::new(invoice));
        derive.header(None, None)?;
        derive.finish()
    }

    // The billed amounts of the items and the sums above them.
    fn billing<'m>(
        &self,
        source: &'m c::Root,
        quantities: &BTreeMap<String, Decimal>,
        derive: &mut Derive<'_>,
        edits: &mut Edits<'m>,
        skipped: &mut HashSet<Option<usize>>,
    ) -> Result<(), Diagnostic> {
        let unselected = unselected(source);
        let mut bill = self.award_model()?;
        for line in &mut bill.positions {
            if unselected.contains(&Some(line.item.offset)) {
                line.unit_only = true;
            }
        }
        let mut valuation =
            invoice::prepare(&mut bill, quantities).map_err(|i| self.diagnostic(i))?;
        derive
            .open
            .extend(self.report(std::mem::take(&mut valuation.open)));
        skipped.extend(self.price_lines(source, quantities, &bill, &valuation.prices, edits)?);
        let mut nets = HashMap::new();
        for section in derive::sections(source, self)?.into_iter().rev() {
            if unselected.contains(&section.at.offset()) {
                skipped.insert(section.at.offset());
                if let Some(id) = section.id {
                    nets.insert(id, Some(BigDecimal::from(0)));
                }
                continue;
            }
            let change = derive::adjustment(self, section.totals)?;
            let sums = valuation.prices.close(section.path, true, change.as_ref());
            if let Some(edit) = derive::totals(self, section.at, section.totals, sums.as_ref())? {
                plan(edits, section.at, edit);
            }
            if let Some(id) = section.id {
                nets.insert(id, sums.map(|(_, net)| net));
            }
        }
        derive::lot_groups(source, self, &nets, edits)
    }
}

impl Document {
    // The billed quantity and amounts of every item and markup item.
    fn price_lines<'m>(
        &self,
        source: &'m c::Root,
        quantities: &BTreeMap<String, Decimal>,
        bill: &crate::award::Award<'_>,
        prices: &crate::award::contract::Prices,
        edits: &mut Edits<'m>,
    ) -> Result<HashSet<Option<usize>>, Diagnostic> {
        let mut skipped = HashSet::new();
        let mut lines = Vec::new();
        let (name, element) = source.element();
        cm::walk(name, element, &mut |trail| {
            if let Some(&(_, element @ (c::Element::Item(_) | c::Element::MarkupItem(_)))) =
                trail.last()
            {
                lines.push(element);
            }
        });
        let entries = entries(source);
        let mut amounts = prices.lines.iter();
        for element in lines {
            let id = cm::attribute(element, "ID").unwrap_or_default();
            let at = element.at();
            if bill.omitted.contains(id) {
                skipped.insert(at.offset());
                continue;
            }
            let Some(amount) = amounts.next() else {
                return Err(self.at(
                    crate::At::of(at),
                    "phase.input",
                    "missing contract line".into(),
                ));
            };
            let Some(&entry) = at.offset().and_then(|o| entries.get(&o)) else {
                continue;
            };
            if matches!(entry, super::estimate::Entry::Item(_)) {
                let billed = quantities.get(id).map(|q| q.lexical().to_owned());
                plan(edits, at, Edit::Set("BillQty", billed));
            } else if let Some(edit) = derive::amount(
                self,
                at,
                "ITMarkup",
                entry.stated("ITMarkup"),
                amount.basis.as_ref(),
            )? {
                plan(edits, at, edit);
            }
            if let Some(edit) =
                derive::amount(self, at, "IT", entry.stated("IT"), amount.total.as_ref())?
            {
                plan(edits, at, edit);
            }
        }
        Ok(skipped)
    }
}

// Without the skipped elements, and without images where the target has none.
fn prune(model: &mut c::Root, images: bool, skipped: &HashSet<Option<usize>>) {
    let (name, element) = model.element_mut();
    cm::walk_mut(name, element, &mut |_, element| {
        element.reborrow().retain(&mut |tag, child| {
            !(images && tag == "image")
                && child.is_none_or(|e| {
                    e.at().offset().is_none() || !skipped.contains(&e.at().offset())
                })
        });
    });
}

// Items and categories in or below an unselected category.
fn unselected(source: &c::Root) -> HashSet<Option<usize>> {
    let mut unselected = HashSet::new();
    let mut stack: Vec<bool> = Vec::new();
    let (name, element) = source.element();
    cm::walk(name, element, &mut |trail| {
        let Some(&(_, element)) = trail.last() else {
            return;
        };
        stack.truncate(trail.len().saturating_sub(1));
        let mine =
            matches!(element, c::Element::BoQCtgy(_)) && derive::unselected_category(element);
        let here = stack.last().copied().unwrap_or_default() || mine;
        stack.push(here);
        if here {
            unselected.insert(element.at().offset());
        }
    });
    unselected
}

// The invoice details of the target profile, without a bill.
fn details<'d>(
    details: Option<&'d Document>,
    target: &str,
    version: crate::Version,
) -> Result<Option<&'d c::Invoice>, Diagnostic> {
    let Some(details) = details else {
        return Ok(None);
    };
    let profile = details.identified()?;
    if profile.phase.as_str() != target || profile.version != version {
        return Err(Diagnostic::unlocated(
            "phase.input",
            "expected invoice details in the target profile",
        ));
    }
    let invoice = details
        .central()
        .and_then(|r| r.gaeb())
        .and_then(|g| g.invoice.as_deref())
        .ok_or_else(|| details.at(crate::At::from(0), "gaeb.missing", "missing Invoice".into()))?;
    if let Some(bill) = &invoice.boq {
        return Err(details.at(
            crate::At::of(bill.at),
            "phase.input",
            "invoice details must omit BoQ".into(),
        ));
    }
    Ok(Some(invoice))
}

// X89 tgInvoice takes the award's parties and bill; the rest is lost.
fn into_invoice(
    award: c::Award,
    target: &str,
    drop_bill: bool,
    dropped: &mut Vec<Lost>,
) -> c::Invoice {
    let mut lost = steps(c::Element::Award(&award));
    // The element as written does not carry over to the invoice.
    if award.kept.is_some() {
        lost.push(("", String::new()));
    }
    for (name, below) in lost {
        if !matches!(
            name,
            "DP" | "OWN" | "Requester" | "CTR" | "AddText" | "BoQ" | "CnstSite" | "NotifSite"
        ) {
            dropped.push(Lost {
                path: String::new(),
                within: Some((award.at, below)),
                reason: "the target XSD has no such element here".to_owned(),
            });
        }
    }
    c::Invoice {
        dp: Some(target.to_owned()),
        own: award.own,
        requester: award.requester,
        ctr: award.ctr,
        add_text: award.add_text,
        boq: if drop_bill { None } else { award.boq },
        items: award
            .items
            .into_iter()
            .map(|m| match m {
                c::AwardMember::CnstSite(x) => c::InvoiceMember::CnstSite(x),
                c::AwardMember::NotifSite(x) => c::InvoiceMember::NotifSite(x),
            })
            .collect(),
        at: award.at,
        ..Default::default()
    }
}

// The invoice details that the caller supplies replace those of the award.
fn take_details(invoice: &mut c::Invoice, template: &c::Invoice) {
    let from = c::Element::Invoice(template);
    let mut names = Vec::new();
    from.values(&mut |name, _| names.push(name));
    from.children(&mut |name, _| names.push(name));
    names.dedup();
    for name in names {
        if !matches!(name, "DP" | "BoQ") {
            c::ElementMut::Invoice(invoice).copy(from, name);
        }
    }
}
