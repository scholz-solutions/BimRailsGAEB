//! Translate Python Decimal objects through fixed-point strings, without f64.
use bimrails_gaeb as gaeb;
use pyo3::{
    exceptions::{PyTypeError, PyValueError},
    prelude::*,
    types::{PyBool, PyDict, PyInt, PyList, PyTuple},
};
use std::collections::BTreeMap;

/// Rounded monetary amounts before and after the signed discount.
#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
pub(super) struct LineAmounts {
    before_discount: Py<PyAny>,
    discount: Py<PyAny>,
    after_discount: Py<PyAny>,
}

pub(super) fn from_decimal(
    class: &Bound<'_, PyAny>,
    obj: &Bound<'_, PyAny>,
) -> PyResult<gaeb::Decimal> {
    if !obj.is_instance(class)? {
        return Err(PyTypeError::new_err("expected decimal.Decimal"));
    }
    // A subclass can round for display in its own __format__.
    let text: String = class.call_method1("__format__", (obj, "f"))?.extract()?;
    gaeb::Decimal::parse(&text).ok_or_else(|| PyValueError::new_err("expected a finite decimal"))
}

pub(super) fn per_item<'py, K: FromPyObjectOwned<'py> + Ord, T>(
    values: Option<&Bound<'py, PyDict>>,
    convert: impl Fn(&Bound<'_, PyAny>) -> PyResult<T>,
) -> PyResult<BTreeMap<K, T>> {
    keyed(values, |key| key.extract().map_err(Into::into), convert)
}

fn keyed<'py, K: Ord, T>(
    values: Option<&Bound<'py, PyDict>>,
    extract: impl Fn(&Bound<'py, PyAny>) -> PyResult<K>,
    convert: impl Fn(&Bound<'_, PyAny>) -> PyResult<T>,
) -> PyResult<BTreeMap<K, T>> {
    let mut result = BTreeMap::new();
    if let Some(values) = values {
        for (key, value) in values.copy()? {
            let key = extract(&key)?;
            if result.insert(key, convert(&value)?).is_some() {
                return Err(PyValueError::new_err("duplicate key after conversion"));
            }
        }
    }
    Ok(result)
}

pub(super) fn comments(
    values: Option<&Bound<'_, PyDict>>,
) -> PyResult<BTreeMap<String, Vec<String>>> {
    per_item(values, |lines| lines.cast::<PyList>()?.to_tuple().extract())
}

pub(super) fn amounts(
    decimal: &Bound<'_, PyAny>,
    values: Option<&Bound<'_, PyDict>>,
) -> PyResult<BTreeMap<String, gaeb::Decimal>> {
    per_item(values, |value| from_decimal(decimal, value))
}

pub(super) fn components(
    decimal: &Bound<'_, PyAny>,
    values: Option<&Bound<'_, PyDict>>,
) -> PyResult<BTreeMap<String, Vec<Option<gaeb::Decimal>>>> {
    per_item(values, |parts| {
        parts
            .cast::<PyList>()?
            .to_tuple()
            .iter()
            .map(|part| {
                if part.is_none() {
                    Ok(None)
                } else {
                    from_decimal(decimal, &part).map(Some)
                }
            })
            .collect()
    })
}

#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(super) struct SubBid(gaeb::SubBid);

#[pymethods]
impl SubBid {
    #[new]
    #[pyo3(
        signature = (price=None, quantity=None, components=Vec::new()),
        text_signature = "(price=None, quantity=None, components=())"
    )]
    fn new(
        py: Python<'_>,
        price: Option<&Bound<'_, PyAny>>,
        quantity: Option<&Bound<'_, PyAny>>,
        components: Vec<Option<Bound<'_, PyAny>>>,
    ) -> PyResult<Self> {
        let decimal = py.import("decimal")?.getattr("Decimal")?;
        let parse = |v: Option<&Bound<'_, PyAny>>| v.map(|n| from_decimal(&decimal, n)).transpose();
        let mut input = gaeb::SubBid::default();
        input.price = parse(price)?;
        input.quantity = parse(quantity)?;
        input.components = components
            .into_iter()
            .map(|n| parse(n.as_ref()))
            .collect::<PyResult<_>>()?;
        Ok(Self(input))
    }

    #[getter]
    fn price(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        as_decimal(py, self.0.price.as_ref())
    }

    #[getter]
    fn quantity(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        as_decimal(py, self.0.quantity.as_ref())
    }

    #[getter]
    fn components<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        let values = self
            .0
            .components
            .iter()
            .map(|n| as_decimal(py, n.as_ref()))
            .collect::<PyResult<Vec<_>>>()?;
        PyTuple::new(py, values)
    }
}

fn sub_number(number: &Bound<'_, PyInt>) -> PyResult<u8> {
    if number.is_instance_of::<PyBool>() {
        return Err(PyTypeError::new_err("expected an integer subitem number"));
    }
    number.extract()
}

pub(super) fn sub_complements(
    values: Option<&Bound<'_, PyDict>>,
) -> PyResult<BTreeMap<(String, u8, String), String>> {
    keyed(
        values,
        |key| {
            let (id, number, label): (String, Bound<'_, PyInt>, String) = key.extract()?;
            Ok((id, sub_number(&number)?, label))
        },
        |value| value.extract(),
    )
}

pub(super) fn subitems(
    values: Option<&Bound<'_, PyDict>>,
) -> PyResult<BTreeMap<(String, u8), gaeb::SubBid>> {
    keyed(
        values,
        |key| {
            let (id, number): (String, Bound<'_, PyInt>) = key.extract()?;
            Ok((id, sub_number(&number)?))
        },
        |value| Ok(value.cast::<SubBid>()?.get().0.clone()),
    )
}

#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(super) struct OrderPrice(gaeb::OrderPrice);

#[pymethods]
impl OrderPrice {
    #[new]
    #[pyo3(signature=(net_price=None, price_basis=None, offer_price=None))]
    fn new(
        py: Python<'_>,
        net_price: Option<&Bound<'_, PyAny>>,
        price_basis: Option<&Bound<'_, PyAny>>,
        offer_price: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let decimal = py.import("decimal")?.getattr("Decimal")?;
        let parse = |v: Option<&Bound<'_, PyAny>>| v.map(|n| from_decimal(&decimal, n)).transpose();
        let mut input = gaeb::OrderPrice::default();
        input.net_price = parse(net_price)?;
        input.price_basis = parse(price_basis)?;
        input.offer_price = parse(offer_price)?;
        Ok(Self(input))
    }

    #[getter]
    fn net_price(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        as_decimal(py, self.0.net_price.as_ref())
    }

    #[getter]
    fn price_basis(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        as_decimal(py, self.0.price_basis.as_ref())
    }

    #[getter]
    fn offer_price(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        as_decimal(py, self.0.offer_price.as_ref())
    }
}

pub(super) fn as_decimal(
    py: Python<'_>,
    value: Option<&gaeb::Decimal>,
) -> PyResult<Option<Py<PyAny>>> {
    let decimal = py.import("decimal")?.getattr("Decimal")?;
    super::amount(&decimal, value.map(|v| v.lexical().to_owned()))
}

pub(super) fn order_prices(
    values: Option<&Bound<'_, PyDict>>,
) -> PyResult<BTreeMap<String, gaeb::OrderPrice>> {
    per_item(values, |value| {
        Ok(value.cast::<OrderPrice>()?.get().0.clone())
    })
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

#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(super) struct CallOffLine(pub(super) gaeb::CallOffLine);

#[pymethods]
impl CallOffLine {
    #[new]
    #[pyo3(signature=(source_id,*,id=None,quantity=None,material=None,references=None))]
    fn new(
        py: Python<'_>,
        source_id: String,
        id: Option<String>,
        quantity: Option<&Bound<'_, PyAny>>,
        material: Option<&Bound<'_, PyAny>>,
        references: Option<Vec<String>>,
    ) -> PyResult<Self> {
        let decimal = py.import("decimal")?.getattr("Decimal")?;
        let parse = |v: Option<&Bound<'_, PyAny>>| v.map(|n| from_decimal(&decimal, n)).transpose();
        let mut input = gaeb::CallOffLine::default();
        input.source_id = source_id;
        input.id = id;
        input.quantity = parse(quantity)?;
        input.material = parse(material)?;
        input.references = references.unwrap_or_default();
        Ok(Self(input))
    }

    #[getter]
    fn source_id(&self) -> &str {
        &self.0.source_id
    }

    #[getter]
    fn id(&self) -> Option<&str> {
        self.0.id.as_deref()
    }

    #[getter]
    fn quantity(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        as_decimal(py, self.0.quantity.as_ref())
    }

    #[getter]
    fn material(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        as_decimal(py, self.0.material.as_ref())
    }

    #[getter]
    fn references(&self) -> Vec<String> {
        self.0.references.clone()
    }
}

#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(super) struct Indicator(gaeb::Indicator);

#[pymethods]
impl Indicator {
    #[new]
    #[expect(clippy::too_many_arguments, reason = "keyword-only indicator fields")]
    #[pyo3(signature=(value=None,*,unit=None,conversion_factor=None,stages=None,source=None,comment=None))]
    fn new(
        py: Python<'_>,
        value: Option<&Bound<'_, PyAny>>,
        unit: Option<String>,
        conversion_factor: Option<&Bound<'_, PyAny>>,
        stages: Option<&Bound<'_, PyDict>>,
        source: Option<String>,
        comment: Option<String>,
    ) -> PyResult<Self> {
        let decimal = py.import("decimal")?.getattr("Decimal")?;
        let parse = |v: Option<&Bound<'_, PyAny>>| v.map(|n| from_decimal(&decimal, n)).transpose();
        let mut input = gaeb::Indicator::default();
        input.value = parse(value)?;
        input.unit = unit;
        input.conversion_factor = parse(conversion_factor)?;
        input.stages = amounts(&decimal, stages)?;
        input.source = source;
        input.comment = comment;
        Ok(Self(input))
    }
    #[getter]
    fn value(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        as_decimal(py, self.0.value.as_ref())
    }
    #[getter]
    fn conversion_factor(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        as_decimal(py, self.0.conversion_factor.as_ref())
    }
    #[getter]
    fn unit(&self) -> Option<&str> {
        self.0.unit.as_deref()
    }
    #[getter]
    fn comment(&self) -> Option<&str> {
        self.0.comment.as_deref()
    }
    #[getter]
    fn source(&self) -> Option<&str> {
        self.0.source.as_deref()
    }
    #[getter]
    fn stages(&self, py: Python<'_>) -> PyResult<Py<PyDict>> {
        let decimal = py.import("decimal")?.getattr("Decimal")?;
        let stages = PyDict::new(py);
        for (key, value) in &self.0.stages {
            stages.set_item(key, decimal.call1((value.lexical(),))?)?;
        }
        Ok(stages.unbind())
    }
}

pub(super) fn indicators(
    values: Option<&Bound<'_, PyDict>>,
) -> PyResult<BTreeMap<(String, String), gaeb::Indicator>> {
    per_item(values, |value| {
        Ok(value.cast::<Indicator>()?.get().0.clone())
    })
}
