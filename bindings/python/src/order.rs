use super::{
    Diagnostic, Document, PyMapping, conversion, diagnostics, failure, gaeb, models, pricing,
};
use pyo3::prelude::*;
#[pymethods]
impl models::Order {
    /// Prepare an X94 quotation or X97 confirmation from this X93 or X96.
    ///
    /// Raises GaebError for unknown item IDs, conflicting terms and invalid
    /// headers or prices.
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
        prices: Option<&Bound<'_, PyMapping>>,
        unavailable: Option<Vec<String>>,
    ) -> PyResult<conversion::Derivation> {
        let mut reply = gaeb::OrderReply::default();
        reply.number = number;
        reply.prices = pricing::order_prices(prices)?;
        reply.unavailable = unavailable.into_iter().flatten().collect();
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        let result = py
            .detach(|| self.view()?.prepare_order_reply(&issue, &reply))
            .map_err(failure)?;
        conversion::derive(py, result)
    }

    /// Order X94 items or request a delivery from an X96 call order.
    ///
    /// A delivery needs explicit ``quantities`` and keeps the agreed prices.
    /// Raises GaebError for unavailable items, unknown IDs and invalid
    /// quantities or headers.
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
        quantities: Option<&Bound<'_, PyMapping>>,
    ) -> PyResult<conversion::Derivation> {
        let mut purchase = gaeb::Purchase::default();
        purchase.number = number;
        purchase.call_order = call_order;
        purchase.quantities = quantities
            .map(|q| pricing::amounts(Some(q), "quantities"))
            .transpose()?;
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        let result = py
            .detach(|| self.view()?.prepare_purchase(&issue, &purchase))
            .map_err(failure)?;
        conversion::derive(py, result)
    }

    /// Check an order response or delivery against this request.
    ///
    /// Returns the findings; raises GaebError if the documents cannot be compared.
    fn check_order(&self, py: Python<'_>, reply: &Document) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| self.view()?.check_order(&reply.0).map(|v| diagnostics(&v)))
            .map_err(failure)
    }
}
