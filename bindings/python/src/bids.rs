//! Translate the Rust price table without applying Python arithmetic.
use super::{Diagnostic, Document};
use bimrails_gaeb as gaeb;
use pyo3::{exceptions::PyValueError, prelude::*};

#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
pub(super) struct Bidder {
    name: String,
    street: String,
    postal_code: String,
    city: String,
}

#[pymethods]
impl Bidder {
    #[new]
    fn new(name: String, street: String, postal_code: String, city: String) -> Self {
        Self {
            name,
            street,
            postal_code,
            city,
        }
    }
}

impl From<&Bidder> for gaeb::Bidder {
    fn from(value: &Bidder) -> Self {
        Self {
            name: value.name.clone(),
            street: value.street.clone(),
            postal_code: value.postal_code.clone(),
            city: value.city.clone(),
        }
    }
}

#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
pub(super) struct Offer {
    not_offered: bool,
    quantity: Option<Py<PyAny>>,
    unit_price: Option<Py<PyAny>>,
    markup_percent: Option<Py<PyAny>>,
    contribution: Option<Py<PyAny>>,
}

#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(super) struct BidRow(gaeb::BidRow);

#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
pub(super) struct BidStatistics {
    count: usize,
    minimum: Py<PyAny>,
    maximum: Py<PyAny>,
    mean: Py<PyAny>,
}

#[pymethods]
impl BidRow {
    fn statistics(&self, py: Python<'_>) -> PyResult<Option<BidStatistics>> {
        let Some(stats) = py.detach(|| self.0.statistics()) else {
            return Ok(None);
        };
        let decimal = py.import("decimal")?.getattr("Decimal")?;
        Ok(Some(BidStatistics {
            count: stats.count,
            minimum: decimal.call1((stats.minimum.to_plain_string(),))?.unbind(),
            maximum: decimal.call1((stats.maximum.to_plain_string(),))?.unbind(),
            mean: decimal.call1((stats.mean.to_plain_string(),))?.unbind(),
        }))
    }

    #[getter]
    fn categories(&self) -> Vec<String> {
        self.0.number.categories.clone()
    }
    #[getter]
    fn item(&self) -> &str {
        &self.0.number.item
    }
    #[getter]
    fn index(&self) -> Option<&str> {
        self.0.number.index.as_deref()
    }
    #[getter]
    fn offers(&self, py: Python<'_>) -> PyResult<Vec<Py<Offer>>> {
        let decimal = py.import("decimal")?.getattr("Decimal")?;
        self.0
            .offers
            .iter()
            .map(|offer| to_python(py, &decimal, offer))
            .collect()
    }
}

/// Sum contributions before category discounts, bill discounts and taxes.
#[pyfunction]
pub(super) fn bid_subtotal(
    py: Python<'_>,
    rows: &Bound<'_, pyo3::types::PyList>,
    column: usize,
    categories: &Bound<'_, pyo3::types::PyList>,
) -> PyResult<Option<Py<PyAny>>> {
    let rows = rows.extract::<Vec<Py<BidRow>>>()?;
    let categories = categories.extract::<Vec<String>>()?;
    let amount =
        py.detach(|| gaeb::bid_subtotal(rows.iter().map(|row| &row.get().0), column, &categories));
    let decimal = py.import("decimal")?.getattr("Decimal")?;
    amount
        .map(|n| decimal.call1((n.to_plain_string(),)).map(Bound::unbind))
        .transpose()
}

fn to_python(
    py: Python<'_>,
    decimal: &Bound<'_, PyAny>,
    offer: &gaeb::Offer,
) -> PyResult<Py<Offer>> {
    let convert = |number: &gaeb::Decimal| decimal.call1((number.lexical(),)).map(Bound::unbind);
    Py::new(
        py,
        Offer {
            not_offered: offer.not_offered,
            quantity: offer.quantity.as_ref().map(convert).transpose()?,
            unit_price: offer.unit_price.as_ref().map(convert).transpose()?,
            markup_percent: offer.markup_percent.as_ref().map(convert).transpose()?,
            contribution: offer
                .contribution
                .as_ref()
                .map(|n| decimal.call1((n.to_plain_string(),)).map(Bound::unbind))
                .transpose()?,
        },
    )
}

pub(super) fn check(
    py: Python<'_>,
    request: &Document,
    bid: &Document,
) -> PyResult<Vec<Diagnostic>> {
    py.detach(|| {
        request
            .0
            .check_bid(&bid.0)
            .map(|v| v.iter().map(Into::into).collect())
    })
    .map_err(|error| PyValueError::new_err(error.to_string()))
}

pub(super) fn compare(
    py: Python<'_>,
    request: &Document,
    bids: &[Py<Document>],
) -> PyResult<Vec<BidRow>> {
    let documents: Vec<_> = bids.iter().map(|bid| &bid.get().0).collect();
    let rows = py
        .detach(|| request.0.compare_bids(&documents))
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok(rows.into_iter().map(BidRow).collect())
}
