//! Lists the cost approaches of X50, X51, X52 and X80 and checks an X52
//! calculation against its bill. The rules are in `crate::rules::costs`.

use crate::{
    CostApproach, Diagnostic, Document, Phase,
    bill::section::bills,
    cost::approaches,
    rules::{
        self, Findings,
        costs::{Bill, PHASES},
    },
};

impl<T: crate::CostSource> crate::Translated<'_, T> {
    /// Check X52 cost types, cost approaches and bidder additions against this bill.
    /// Diagnostics refer to the calculation.
    ///
    /// # Errors
    /// Requires a single identifiable bill on each side and an X52 as the second document.
    pub fn check_calculation(
        &self,
        calculation: &Document,
    ) -> Result<Vec<Diagnostic>, crate::Error> {
        let source = self.source.identified()?;
        let target = calculation.identified()?;
        if target.phase != Phase::X52 {
            return Err(Diagnostic::unlocated("gaeb.phase", "expected X52").into());
        }
        let missing = || Diagnostic::unlocated("gaeb.identity", "no central model");
        let left = self.source.central().ok_or_else(missing)?;
        let right = calculation.central().ok_or_else(missing)?;
        let mut found = Findings::new(target.rules());
        Bill::read(left, source, self.source.source())?.compare(
            &Bill::read(right, target, calculation.source())?,
            &mut found,
        );
        rules::costs::check(right, target, &mut found);
        Ok(Document::with_header(
            calculation.report(found.into_issues()),
            calculation,
            &[self.source],
        ))
    }

    /// Resolve cost entries in document order for X50, X51, X52 or X80.
    ///
    /// # Errors
    /// Returns a diagnostic for an incompatible phase, missing identifiers,
    /// unresolved units or malformed numeric operands.
    pub fn cost_approaches(&self) -> Result<Vec<CostApproach>, crate::Error> {
        let profile = self.source.identified()?;
        if !PHASES.contains(&profile.phase) {
            return Err(
                Diagnostic::unlocated("gaeb.phase", "expected X50, X51, X52 or X80").into(),
            );
        }
        let root = self
            .source
            .central()
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?;
        bills(root, profile.family)
            .into_iter()
            .flat_map(|bill| approaches(bill, self.source.source()))
            .map(|result| result.map_err(Into::into))
            .collect()
    }
}
