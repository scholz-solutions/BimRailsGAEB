use super::measurements;
use super::{Document, PyMapping, Schema, failure, gaeb, models};
use crate::value;
use pyo3::prelude::*;
#[pymethods]
impl models::QtyDeterm {
    /// Insert 80-character REB rows by X31 item ID, validated against ``schema``.
    ///
    /// Raises GaebError for unknown IDs, invalid issuer data, REB errors and
    /// invalid output.
    fn add_takeoffs(
        &self,
        py: Python<'_>,
        schema: &Schema,
        date: &str,
        program: &str,
        rows: &Bound<'_, PyMapping>,
    ) -> PyResult<Document> {
        let rows = value::per_item(Some(rows), "rows", value::element)?;
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        schema.edit(py, |s| self.view()?.add_takeoffs(s, &issue, &rows))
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
