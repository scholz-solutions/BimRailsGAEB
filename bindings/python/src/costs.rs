use super::{
    CostApproach, Diagnostic, Document, Reconciliation, diagnostics, failure, models, wrap_amounts,
    wrap_reconciliation,
};
use pyo3::prelude::*;
#[pymethods]
impl models::ElementalCosting {
    /// Compute the unit-price total per item ID, in source order.
    ///
    /// Categories are not summed. Raises GaebError if the identity is ambiguous
    /// or an item lacks its ID.
    fn item_amounts(&self, py: Python<'_>) -> PyResult<Vec<(String, Option<Py<PyAny>>)>> {
        wrap_amounts(py, py.detach(|| self.view()?.item_amounts()))
    }

    /// Match the items of this document and ``other`` and compare their totals.
    ///
    /// Raises GaebError for duplicate keys, ambiguous references and
    /// conflicting currencies.
    fn reconcile_items(&self, py: Python<'_>, other: &Document) -> PyResult<Vec<Reconciliation>> {
        let rows = py
            .detach(|| self.view()?.reconcile_items(&other.0))
            .map_err(failure)?;
        Ok(wrap_reconciliation(rows))
    }

    /// Resolve the cost approaches in document order.
    ///
    /// Raises GaebError for missing identifiers, unresolved units and malformed
    /// numbers.
    fn cost_approaches(&self, py: Python<'_>) -> PyResult<Vec<CostApproach>> {
        let entries = py
            .detach(|| self.view()?.cost_approaches())
            .map_err(failure)?;
        Ok(models::costs(entries))
    }

    /// Check an X52 calculation against this bill; findings refer to the X52.
    ///
    /// Raises GaebError if the documents cannot be compared.
    fn check_calculation(
        &self,
        py: Python<'_>,
        calculation: &Document,
    ) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.view()?
                .check_calculation(&calculation.0)
                .map(|v| diagnostics(&v))
        })
        .map_err(failure)
    }
}
