use super::{Derivation, Inputs, Node, Writer, contract::items};
use crate::{
    Diagnostic, Document, EstimateData, IssueData,
    translator::award::{alternative, project, text},
};

impl Document {
    /// Supply X82 estimates for this X81. Missing inputs remain open.
    ///
    /// # Errors
    /// Rejects ambiguous IDs, prices for the wrong item type and changed fixed quantities.
    pub fn prepare_estimate(
        &self,
        data: &IssueData<'_>,
        estimate: &EstimateData,
    ) -> Result<Derivation, Diagnostic> {
        self.transfer(
            crate::transition::ESTIMATE,
            data,
            Inputs {
                estimate: Some(estimate),
                ..Inputs::default()
            },
        )
    }
}

impl<'a> Writer<'a> {
    pub(super) fn estimate(
        &mut self,
        root: Node<'a, 'a>,
        data: &EstimateData,
    ) -> Result<(), Diagnostic> {
        let profile = self.source.identified()?;
        let mut bill = project(root, profile)?;
        let diagnostic =
            |issue: crate::award::Issue| self.source.at(issue.offset, issue.code, issue.message);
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
                self.amount(n, n, "ITMarkup", amount.basis.as_ref());
            }
            self.amount(n, n, "IT", amount.total.as_ref());
        }
        let ns = profile.namespace;
        let groups: Vec<_> = root
            .descendants()
            .filter(|n| n.has_tag_name((ns, "BoQCtgy")) || n.has_tag_name((ns, "BoQInfo")))
            .collect();
        for group in groups.into_iter().rev() {
            // GAEB 3.1 §2.7.5.3, 3.2–3.4 §4.5.3 and tgBoQCtgy/NotApplBoQ.
            let include = !alternative(group, "ALNBSerNo")
                && text(group, "NotApplBoQ").as_deref() != Some("Yes");
            self.totals_for_contract(group, group, include, &mut prices)?;
        }
        Ok(())
    }
}
