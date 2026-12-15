use super::{Diagnostic, Document, conversion, failure, gaeb, measurements, models};
use pyo3::prelude::*;
#[pymethods]
impl models::Invoice {
    fn check_measurements(&self, py: Python<'_>, reply: &Document) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.view()?
                .check_measurements(&reply.0)
                .map(|v| v.iter().map(Into::into).collect())
        })
        .map_err(failure)
    }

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

    fn measurements(&self, py: Python<'_>) -> PyResult<Vec<measurements::Measurement>> {
        let values = py.detach(|| self.view()?.measurements()).map_err(failure)?;
        measurements::wrap(py, values)
    }
}
