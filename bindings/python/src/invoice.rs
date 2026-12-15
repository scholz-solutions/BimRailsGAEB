use super::{Diagnostic, Document, conversion, diagnostics, failure, gaeb, measurements, models};
use pyo3::prelude::*;
#[pymethods]
impl models::Invoice {
    /// Check an X31 against this bill and any embedded takeoffs by position.
    ///
    /// Returns the findings; raises GaebError if the documents cannot be compared.
    fn check_measurements(&self, py: Python<'_>, reply: &Document) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.view()?
                .check_measurements(&reply.0)
                .map(|v| diagnostics(&v))
        })
        .map_err(failure)
    }

    /// Extract an X31 from embedded measurements.
    ///
    /// Supply the REB ``method`` (such as ``'REB23003-2009'``) only when the
    /// source lacks it. Raises GaebError for incompatible phases, conflicting
    /// methods and unreadable bills.
    #[pyo3(signature=(date, program, *, method=None))]
    fn prepare_measurements(
        &self,
        py: Python<'_>,
        date: &str,
        program: &str,
        method: Option<&str>,
    ) -> PyResult<conversion::Derivation> {
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        let result = py
            .detach(|| self.view()?.prepare_measurements(&issue, method))
            .map_err(failure)?;
        conversion::derive(py, result)
    }

    /// Evaluate REB 23.003 takeoffs, without resolving image paths.
    ///
    /// Raises GaebError for unsupported methods, invalid rows, undefined
    /// calculations and circular references.
    fn measurements(&self, py: Python<'_>) -> PyResult<Vec<measurements::Measurement>> {
        let values = py.detach(|| self.view()?.measurements()).map_err(failure)?;
        Ok(measurements::wrap(values))
    }
}
