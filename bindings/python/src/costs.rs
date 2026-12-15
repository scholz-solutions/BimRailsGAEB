use super::{
    CostApproach, Diagnostic, Document, Reconciliation, failure, models, wrap_amounts,
    wrap_reconciliation,
};
use pyo3::prelude::*;
#[pymethods]
impl models::ElementalCosting {
    /// Compute the unit-price total per Item ID, in original order.
    fn item_amounts(&self, py: Python<'_>) -> PyResult<Vec<(String, Option<Py<PyAny>>)>> {
        wrap_amounts(py, py.detach(|| self.view()?.item_amounts()))
    }

    fn reconcile_items(&self, py: Python<'_>, other: &Document) -> PyResult<Vec<Reconciliation>> {
        let rows = py
            .detach(|| self.view()?.reconcile_items(&other.0))
            .map_err(failure)?;
        wrap_reconciliation(py, rows)
    }

    fn cost_approaches(&self, py: Python<'_>) -> PyResult<Vec<CostApproach>> {
        let entries = py
            .detach(|| self.view()?.cost_approaches())
            .map_err(failure)?;
        models::costs(py, entries)
    }

    fn check_calculation(
        &self,
        py: Python<'_>,
        calculation: &Document,
    ) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.view()?
                .check_calculation(&calculation.0)
                .map(|v| v.iter().map(Into::into).collect())
        })
        .map_err(failure)
    }
}
