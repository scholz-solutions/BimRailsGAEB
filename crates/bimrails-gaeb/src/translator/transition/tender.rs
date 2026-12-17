//! Export of the X83 and X84 that an X86 represents, and the element conditions each route applies.
use super::{Derivation, Input, transition};
use crate::IssueData;

impl crate::Translated<'_, crate::central::Award> {
    /// Export the X83 invitation and X84 prices represented by this X86.
    ///
    /// # Errors
    /// Requires an identifiable contract and consistent issuer data.
    pub fn export_tender(
        &self,
        data: &IssueData<'_>,
    ) -> Result<(Derivation, Derivation), crate::Error> {
        let (request, response) = transition::tender(self.source.identified()?.phase.as_str())
            .ok_or_else(|| {
                crate::Diagnostic::unlocated("gaeb.phase", "BVBS AVA 3.3 §§3.3–3.4 require X86")
            })?;
        Ok((
            self.source.project(request, data, Input::None)?,
            self.source.project(response, data, Input::None)?,
        ))
    }
}
