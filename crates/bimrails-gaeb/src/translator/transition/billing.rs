//! X86 to X89 or X89B invoices, from billed quantities or without positions.
use super::{
    Derivation, Edition, Node, Strategy, Writer,
    contract::{Change, items},
    member, parse,
};
use crate::{
    Decimal, Diagnostic, Document, IssueData, invoice,
    rules::invoice::{BILL, IMAGE, Observation},
    translator::{
        award::{totals::adjustment, unselected},
        error,
        fields::{required, token},
    },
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

impl<'a> Inputs<'a> {
    pub(super) fn template(
        self,
        target: Edition,
    ) -> Result<Option<roxmltree::Document<'a>>, Diagnostic> {
        let Some(details) = self.details else {
            return Ok(None);
        };
        let profile = details.identified()?;
        if profile != target.profile {
            return Err(Diagnostic::unlocated(
                "phase.input",
                "expected invoice details in the target profile",
            ));
        }
        let xml = parse(details)?;
        let invoice = required(xml.root_element(), "Invoice")?;
        if let Some(bill) = member(invoice, "BoQ") {
            return Err(error(bill, "phase.input", "invoice details must omit BoQ"));
        }
        Ok(Some(xml))
    }
}

impl crate::Translated<'_, crate::Award> {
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

impl crate::Translated<'_, crate::Award> {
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

impl<'a> Writer<'a> {
    pub(super) fn invoice(
        &mut self,
        root: Node<'a, 'a>,
        input: Inputs<'_>,
        template: Option<Node<'a, 'a>>,
    ) -> Result<(), Diagnostic> {
        let award = required(root, "Award")?;
        self.changes
            .entry(root)
            .or_default()
            .insert("Invoice", Change::Copy(vec![award]));
        self.changes.entry(award).or_default();
        if let (Some(data), Some(target)) = (template, self.target.root.child("Invoice")) {
            let invoice = required(data, "Invoice")?;
            for (key, _) in target.elements() {
                if !matches!(key, "DP" | "BoQ") {
                    self.copy(award, invoice, key);
                }
            }
        }
        let empty = BTreeMap::new();
        let quantities = match input.scope {
            Scope::Draft => &empty,
            Scope::Items(values) => values,
            Scope::WithoutItems => {
                if let Some(bill) = member(award, "BoQ") {
                    if BILL.rejects(self.target.profile.rules(), &Observation::Bill(true, false)) {
                        return Err(error(
                            bill,
                            "phase.input",
                            &format!("{} ({})", BILL.meta.message(), BILL.meta.source()),
                        ));
                    }
                    self.skipped.insert(bill);
                }
                return Ok(());
            }
        };
        // GAEB 3.2 §8.3: images are not transmitted in invoice texts; the
        // exchange rule omits them, so they are no loss.
        if IMAGE.rejects(self.target.profile.rules(), &Observation::Image) {
            let ns = award.tag_name().namespace();
            self.skipped.extend(
                award
                    .descendants()
                    .filter(|n| n.tag_name().name() == "image" && n.tag_name().namespace() == ns),
            );
        }
        if member(award, "BoQ").is_none() {
            if !quantities.is_empty() {
                return Err(error(
                    award,
                    "phase.input",
                    "no contract bill for these quantities",
                ));
            }
            return Ok(());
        }
        self.billing_lines(root, quantities)
    }

    fn billing_lines(
        &mut self,
        root: Node<'a, 'a>,
        quantities: &BTreeMap<String, Decimal>,
    ) -> Result<(), Diagnostic> {
        let profile = self.source.identified()?;
        let mut bill = crate::Translated::<crate::Award>::try_from(self.source)?
            .data
            .clone();
        for (node, line) in items(root).zip(&mut bill.positions) {
            if unselected(node) {
                line.unit_only = true;
            }
        }
        let diagnostic = |issue: crate::rules::Issue| self.source.diagnostic(issue);
        let mut valuation = invoice::prepare(&mut bill, quantities).map_err(diagnostic)?;
        self.open.extend(valuation.open.into_iter().map(diagnostic));
        let mut amounts = valuation.prices.lines.iter();
        for n in items(root) {
            let id = n.attribute("ID").unwrap_or_default();
            if bill.omitted.contains(id) {
                self.skipped.insert(n);
                continue;
            }
            let Some(amount) = amounts.next() else {
                return Err(error(n, "phase.input", "missing contract line"));
            };
            if n.has_tag_name((profile.namespace, "Item")) {
                self.replace(n, "BillQty", quantities.get(id).map(Decimal::lexical));
            } else {
                self.amount(n, n, "ITMarkup", amount.basis.as_ref())?;
            }
            self.amount(n, n, "IT", amount.total.as_ref())?;
        }
        let ns = profile.namespace;
        let mut nets = HashMap::new();
        for group in root
            .descendants()
            .rev()
            .filter(|n| n.has_tag_name((ns, "BoQCtgy")) || n.has_tag_name((ns, "BoQInfo")))
        {
            let id = group.attribute("ID").map(token);
            if unselected(group) {
                self.skipped.insert(group);
                nets.extend(id.map(|id| (id, Some(BigDecimal::from(0)))));
                continue;
            }
            let net = self.totals_for_contract(group, group, true, &mut valuation.prices)?;
            nets.extend(id.map(|id| (id, net)));
        }
        self.lot_groups(root, &nets)
    }

    // GAEB 3.2–3.4 §2.1.2: sums add the amounts below them, so a lot group
    // totals the net totals of the lots it refers to.
    pub(super) fn lot_groups(
        &mut self,
        root: Node<'a, 'a>,
        nets: &HashMap<&str, Option<BigDecimal>>,
    ) -> Result<(), Diagnostic> {
        let ns = root.tag_name().namespace().unwrap_or_default();
        for group in root
            .descendants()
            .filter(|n| n.has_tag_name((ns, "LotGrp")))
        {
            let total: Option<BigDecimal> = group
                .children()
                .filter(|n| n.has_tag_name((ns, "RefLotNo")))
                .map(|lot| {
                    lot.attribute("IDRef")
                        .and_then(|id| nets.get(token(id)).cloned().flatten())
                })
                .sum();
            let change = member(group, "Totals")
                .map(adjustment)
                .transpose()?
                .flatten();
            let sums = total.map(|total| {
                let net = change
                    .as_ref()
                    .map_or_else(|| total.clone(), |change| change.apply(&total));
                (total, net)
            });
            self.write_totals(group, group, sums.as_ref())?;
        }
        Ok(())
    }
}
