use super::measurements;
use super::{Document, PyDict, PyList, Schema, failure, gaeb, models, pricing};
use pyo3::prelude::*;
#[pymethods]
impl models::QtyDeterm {
    fn add_takeoffs(
        &self,
        py: Python<'_>,
        schema: &Schema,
        date: &str,
        program: &str,
        rows: &Bound<'_, PyDict>,
    ) -> PyResult<Document> {
        let rows = pricing::per_item(Some(rows), |lines| lines.cast::<PyList>()?.extract())?;
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        schema.edit(py, |s| self.view()?.add_takeoffs(s, &issue, &rows))
    }

    fn measurements(&self, py: Python<'_>) -> PyResult<Vec<measurements::Measurement>> {
        let values = py.detach(|| self.view()?.measurements()).map_err(failure)?;
        measurements::wrap(py, values)
    }
}
