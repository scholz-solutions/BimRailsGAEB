//! Translate Python Decimal objects through fixed-point strings, without f64.
use bimrails_gaeb as gaeb;
use pyo3::{
    exceptions::{PyTypeError, PyValueError},
    prelude::*,
    types::PyDict,
};
use std::collections::BTreeMap;

/// Rounded monetary amounts before and after the signed discount.
#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
pub(super) struct LineAmounts {
    before_discount: Py<PyAny>,
    discount: Py<PyAny>,
    after_discount: Py<PyAny>,
}

fn from_decimal(class: &Bound<'_, PyAny>, obj: &Bound<'_, PyAny>) -> PyResult<gaeb::Decimal> {
    if !obj.is_instance(class)? {
        return Err(PyTypeError::new_err("expected decimal.Decimal"));
    }
    let text: String = obj.call_method1("__format__", ("f",))?.extract()?;
    gaeb::Decimal::parse(&text).ok_or_else(|| PyValueError::new_err("expected a finite decimal"))
}

pub(super) fn amounts(
    decimal: &Bound<'_, PyAny>,
    values: Option<&Bound<'_, PyDict>>,
) -> PyResult<BTreeMap<String, gaeb::Decimal>> {
    let Some(values) = values else {
        return Ok(BTreeMap::new());
    };
    // A Decimal subclass can modify its source dictionary during __format__.
    values
        .copy()?
        .into_iter()
        .map(|(key, value)| Ok((key.extract()?, from_decimal(decimal, &value)?)))
        .collect()
}

/// Price a quantity with an optional signed percentage.
#[pyfunction]
#[pyo3(signature=(quantity,unit_price,discount_percent=None))]
pub(super) fn line_amounts(
    py: Python<'_>,
    quantity: &Bound<'_, PyAny>,
    unit_price: &Bound<'_, PyAny>,
    discount_percent: Option<&Bound<'_, PyAny>>,
) -> PyResult<LineAmounts> {
    let decimal = py.import("decimal")?.getattr("Decimal")?;
    let qty = from_decimal(&decimal, quantity)?;
    let price = from_decimal(&decimal, unit_price)?;
    let percent = discount_percent
        .map(|d| from_decimal(&decimal, d))
        .transpose()?;
    let result = py.detach(|| gaeb::line_amounts(&qty, &price, percent.as_ref()));
    Ok(LineAmounts {
        before_discount: decimal
            .call1((result.before_discount.to_plain_string(),))?
            .unbind(),
        discount: decimal
            .call1((result.discount.to_plain_string(),))?
            .unbind(),
        after_discount: decimal
            .call1((result.after_discount.to_plain_string(),))?
            .unbind(),
    })
}
