use super::{Diagnostic, Document, PyDict, PyList, conversion, failure, gaeb, models, pricing};
use pyo3::prelude::*;
#[pymethods]
impl models::Order {
    #[expect(
        clippy::too_many_arguments,
        reason = "keyword-only Python order inputs"
    )]
    #[pyo3(signature=(date, program, *, number=None, prices=None, unavailable=None))]
    fn prepare_order_reply(
        &self,
        py: Python<'_>,
        date: &str,
        program: &str,
        number: Option<String>,
        prices: Option<&Bound<'_, PyDict>>,
        unavailable: Option<&Bound<'_, PyList>>,
    ) -> PyResult<conversion::Derivation> {
        let mut reply = gaeb::OrderReply::default();
        reply.number = number;
        reply.prices = pricing::order_prices(prices)?;
        reply.unavailable = unavailable
            .into_iter()
            .flatten()
            .map(|id| id.extract())
            .collect::<PyResult<_>>()?;
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        let result = py
            .detach(|| self.view()?.prepare_order_reply(&issue, &reply))
            .map_err(failure)?;
        conversion::derive(py, result)
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "keyword-only Python purchase inputs"
    )]
    #[pyo3(signature=(date, program, *, number=None, call_order=None, quantities=None))]
    fn prepare_purchase(
        &self,
        py: Python<'_>,
        date: &str,
        program: &str,
        number: Option<String>,
        call_order: Option<String>,
        quantities: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<conversion::Derivation> {
        let decimal = py.import("decimal")?.getattr("Decimal")?;
        let mut purchase = gaeb::Purchase::default();
        purchase.number = number;
        purchase.call_order = call_order;
        purchase.quantities = quantities
            .map(|q| pricing::amounts(&decimal, Some(q)))
            .transpose()?;
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        let result = py
            .detach(|| self.view()?.prepare_purchase(&issue, &purchase))
            .map_err(failure)?;
        conversion::derive(py, result)
    }

    fn check_order(&self, py: Python<'_>, reply: &Document) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.view()?
                .check_order(&reply.0)
                .map(|v| v.iter().map(Into::into).collect())
        })
        .map_err(failure)
    }
}
