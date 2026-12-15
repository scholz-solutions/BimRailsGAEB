use super::{
    Derivation, Edition, Node, Strategy, Writer,
    contract::{Change, items},
    member, parse,
};
use crate::{
    Decimal, Diagnostic, Document, IssueData, invoice,
    translator::{
        award::{project, required, unselected},
        error,
    },
};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Default)]
pub(super) struct Inputs<'a> {
    details: Option<&'a Document>,
    quantities: Option<&'a BTreeMap<String, Decimal>>,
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
            return Err(details.at(
                0,
                "phase.input",
                "expected invoice details in the target profile".into(),
            ));
        }
        let xml = parse(details.as_bytes())?;
        let invoice = required(xml.root_element(), "Invoice")?;
        if let Some(bill) = member(invoice, "BoQ") {
            return Err(error(bill, "phase.input", "invoice details must omit BoQ"));
        }
        Ok(Some(xml))
    }
}

impl Document {
    /// Derive X89 or X89B from X86. Supply billed quantities by contract ID.
    /// The optional target-phase document supplies invoice details without a `BoQ`.
    ///
    /// # Errors
    /// Rejects invalid quantities, ambiguous or excluded IDs and incompatible details.
    pub fn prepare_invoice(
        &self,
        phase: &str,
        data: &IssueData<'_>,
        quantities: &BTreeMap<String, Decimal>,
        details: Option<&Self>,
    ) -> Result<Derivation, Diagnostic> {
        let route = self.route(phase)?;
        if !matches!(route.strategy, Strategy::Invoice) {
            return Err(self.at(0, "phase.transition", "expected X86 to X89 or X89B".into()));
        }
        self.project(
            route,
            data,
            super::Inputs {
                billing: Inputs {
                    details,
                    quantities: Some(quantities),
                },
                ..super::Inputs::default()
            },
        )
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
        let quantities = input.quantities.unwrap_or(&empty);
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
        let mut bill = project(root, profile)?;
        for (node, line) in items(root).zip(&mut bill.positions) {
            if unselected(node) {
                line.unit_only = true;
            }
        }
        let diagnostic =
            |issue: crate::award::Issue| self.source.at(issue.offset, issue.code, issue.message);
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
                self.amount(n, n, "ITMarkup", amount.basis.as_ref());
            }
            self.amount(n, n, "IT", amount.total.as_ref());
        }
        let ns = profile.namespace;
        for group in root
            .descendants()
            .rev()
            .filter(|n| n.has_tag_name((ns, "BoQCtgy")) || n.has_tag_name((ns, "BoQInfo")))
        {
            if unselected(group) {
                self.skipped.insert(group);
                continue;
            }
            self.totals_for_contract(group, group, true, &mut valuation.prices)?;
        }
        Ok(())
    }
}
