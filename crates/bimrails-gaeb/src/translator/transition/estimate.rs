//! X81 to X82 cost estimates from supplied prices.
use super::{Derivation, Input, Transition, derive};
use crate::{Diagnostic, Document, EstimateData, IssueData};
use std::collections::HashMap;

impl crate::Translated<'_, crate::central::Award> {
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

impl Document {
    // GAEB 3.1 §4.3, 3.2–3.4 §§3.3, 5.1: the X82 estimate of an X81.
    pub(super) fn estimate(
        &self,
        route: &'static Transition,
        data: &IssueData<'_>,
        estimate: &EstimateData,
    ) -> Result<Derivation, Diagnostic> {
        let mut derive = derive::Derive::new(self, route, data)?;
        derive.keep_key()?;
        let mut bill = self.award_model()?;
        let diagnostic = |issue: crate::rules::Issue| self.diagnostic(issue);
        let (mut prices, open) = estimate.prepare(&mut bill).map_err(diagnostic)?;
        derive.open.extend(self.report(open));
        let source = self
            .central()
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?;
        let entries = entries(source);
        let mut edits = derive::Edits::new();
        for (row, amount) in bill.positions.iter().zip(&prices.lines) {
            let at = crate::model::Origin(Some(row.item.offset));
            let Some(&entry) = entries.get(&row.item.offset) else {
                return Err(self.at(
                    crate::At::from(row.item.offset),
                    "gaeb.identity",
                    "position missing in the central model".into(),
                ));
            };
            for (key, values) in [
                ("Qty", &estimate.quantities),
                ("UP", &estimate.prices),
                ("Markup", &estimate.markups),
            ] {
                // A position without ID takes no input; its totals are still stated.
                if let Some(value) = row.item.id.as_ref().and_then(|id| values.get(id)) {
                    derive::plan(
                        &mut edits,
                        at,
                        derive::Edit::Set(key, Some(value.lexical().to_owned())),
                    );
                }
            }
            if row.markup.is_some()
                && let Some(edit) = derive::amount(
                    self,
                    at,
                    "ITMarkup",
                    entry.stated("ITMarkup"),
                    amount.basis.as_ref(),
                )?
            {
                derive::plan(&mut edits, at, edit);
            }
            if let Some(edit) =
                derive::amount(self, at, "IT", entry.stated("IT"), amount.total.as_ref())?
            {
                derive::plan(&mut edits, at, edit);
            }
        }
        let mut nets = HashMap::new();
        for section in derive::sections(source, self)?.into_iter().rev() {
            // GAEB 3.1 §2.7.5.3, 3.2–3.4 §4.5.3 and tgBoQCtgy/NotApplBoQ.
            let include = !derive::alternative(section.element, "ALNBSerNo")
                && crate::model::text(section.element, "NotApplBoQ") != Some("Yes");
            let change = derive::adjustment(self, section.totals)?;
            let sums = prices.close(section.path, include, change.as_ref());
            if let Some(edit) = derive::totals(self, section.at, section.totals, sums.as_ref())? {
                derive::plan(&mut edits, section.at, edit);
            }
            if let Some(id) = section.id {
                nets.insert(id, sums.map(|(_, net)| net));
            }
        }
        derive::lot_groups(source, self, &nets, &mut edits)?;
        derive.transfer();
        derive.edit(edits);
        derive.header(None, None)?;
        derive.award_phase()?;
        derive.finish()
    }
}

/// An item or markup item read from the source.
#[derive(Clone, Copy)]
pub(super) enum Entry<'m> {
    Item(&'m crate::central::Item),
    Markup(&'m crate::central::MarkupItem),
}

impl<'m> Entry<'m> {
    pub(super) fn stated(self, key: &str) -> Option<&'m crate::Decimal> {
        match (self, key) {
            (Self::Item(x), "IT") => x.it.as_ref(),
            (Self::Markup(x), "IT") => x.it.as_ref(),
            (Self::Markup(x), "ITMarkup") => x.it_markup.as_ref(),
            _ => None,
        }
    }
}

// The items and markup items of a model by their source offset.
pub(super) fn entries(root: &crate::central::Root) -> HashMap<usize, Entry<'_>> {
    let mut out = HashMap::new();
    let (name, element) = root.element();
    crate::model::walk(name, element, &mut |trail| {
        let entry = match trail.last() {
            Some(&(_, crate::central::Element::Item(x))) => Entry::Item(x),
            Some(&(_, crate::central::Element::MarkupItem(x))) => Entry::Markup(x),
            _ => return,
        };
        let at = match entry {
            Entry::Item(x) => x.at,
            Entry::Markup(x) => x.at,
        };
        if let Some(offset) = at.offset() {
            out.insert(offset, entry);
        }
    });
    out
}
