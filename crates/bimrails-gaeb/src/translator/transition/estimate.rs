//! X81 to X82 cost estimates from supplied prices.
use super::{Derivation, Input, Node, Writer, contract::items};
use crate::{
    Diagnostic, EstimateData, IssueData,
    translator::{
        award::alternative,
        fields::{text, token},
    },
};
use std::collections::HashMap;

impl crate::Translated<'_, crate::Award> {
    /// Supply X82 estimates for this X81. Missing inputs remain open.
    ///
    /// # Errors
    /// Rejects ambiguous IDs, prices for the wrong item type and changed fixed quantities.
    pub fn prepare_estimate(
        &self,
        data: &IssueData<'_>,
        estimate: &EstimateData,
    ) -> Result<Derivation, crate::Error> {
        self.source
            .transfer(crate::transition::ESTIMATE, data, Input::Estimate(estimate))
    }
}

impl<'a> Writer<'a> {
    pub(super) fn estimate(
        &mut self,
        root: Node<'a, 'a>,
        data: &EstimateData,
    ) -> Result<(), Diagnostic> {
        let profile = self.source.identified()?;
        let mut bill = crate::Translated::<crate::Award>::try_from(self.source)?
            .data
            .clone();
        let diagnostic = |issue: crate::rules::Issue| self.source.diagnostic(issue);
        let (mut prices, open) = data.prepare(&mut bill).map_err(diagnostic)?;
        self.open.extend(open.into_iter().map(diagnostic));
        for ((n, row), amount) in items(root).zip(&bill.positions).zip(&prices.lines) {
            let Some(id) = row.item.id.as_ref() else {
                continue;
            };
            for (key, values) in [
                ("Qty", &data.quantities),
                ("UP", &data.prices),
                ("Markup", &data.markups),
            ] {
                if let Some(value) = values.get(id) {
                    self.replace(n, key, Some(value.lexical()));
                }
            }
            if row.markup.is_some() {
                self.amount(n, n, "ITMarkup", amount.basis.as_ref())?;
            }
            self.amount(n, n, "IT", amount.total.as_ref())?;
        }
        let ns = profile.namespace;
        let groups: Vec<_> = root
            .descendants()
            .filter(|n| n.has_tag_name((ns, "BoQCtgy")) || n.has_tag_name((ns, "BoQInfo")))
            .collect();
        let mut nets = HashMap::new();
        for group in groups.into_iter().rev() {
            // GAEB 3.1 §2.7.5.3, 3.2–3.4 §4.5.3 and tgBoQCtgy/NotApplBoQ.
            let include = !alternative(group, "ALNBSerNo")
                && text(group, "NotApplBoQ").as_deref() != Some("Yes");
            let net = self.totals_for_contract(group, group, include, &mut prices)?;
            if let Some(id) = group.attribute("ID") {
                nets.insert(token(id), net);
            }
        }
        // GAEB 3.2–3.4 §2.1.2: a lot group totals the estimated nets of its lots.
        self.lot_groups(root, &nets)
    }
}
