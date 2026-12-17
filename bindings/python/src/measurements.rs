use super::gaeb;
use crate::value::{self, Amount, Cache, Value, instance};
use pyo3::{
    prelude::*,
    types::{PyDict, PyTuple},
};

/// One quantity takeoff row.
///
/// ``value`` is the computed result of the row. An immutable value: compares
/// equal by content (decimals by spelling), hashes, and pickles.
#[pyclass(eq, hash, frozen, module = "bimrails_gaeb._core")]
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct Takeoff {
    row: String,
    address: String,
    explanation: String,
    image: Option<String>,
    value: Option<Amount>,
}

#[pymethods]
impl Takeoff {
    #[new]
    #[pyo3(signature = (*, row, address, explanation, image=None, value=None))]
    fn new(
        row: String,
        address: String,
        explanation: String,
        image: Option<String>,
        value: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            row,
            address,
            explanation,
            image,
            value: value.map(|v| Amount::extract(v, "value")).transpose()?,
        })
    }

    /// The takeoff row as written.
    #[getter]
    fn row(&self) -> &str {
        &self.row
    }
    /// Row address.
    #[getter]
    fn address(&self) -> &str {
        &self.address
    }
    /// Explanatory text.
    #[getter]
    fn explanation(&self) -> &str {
        &self.explanation
    }
    /// Referenced image, if any.
    #[getter]
    fn image(&self) -> Option<&str> {
        self.image.as_deref()
    }
    /// Computed row result.
    #[getter]
    fn value<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::optional(py, self.value.as_ref())
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        value::repr(slf)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        value::reduce(slf)
    }
}

impl Value for Takeoff {
    fn fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let fields = PyDict::new(py);
        fields.set_item("row", &self.row)?;
        fields.set_item("address", &self.address)?;
        fields.set_item("explanation", &self.explanation)?;
        fields.set_item("image", &self.image)?;
        fields.set_item("value", self.value(py)?)?;
        Ok(fields)
    }
}

/// The measured quantity of one position with its takeoff rows.
///
/// ``total`` is computed from ``rows``; ``stated`` is the quantity written in
/// the document. ``rows`` is a tuple built on first access. An immutable
/// value: compares equal by content (decimals by spelling), hashes, and
/// pickles.
#[pyclass(eq, hash, frozen, module = "bimrails_gaeb._core")]
#[derive(PartialEq, Eq, Hash)]
pub(super) struct Measurement {
    id: String,
    categories: Vec<String>,
    item: String,
    index: Option<String>,
    rows: Vec<Takeoff>,
    total: Option<Amount>,
    stated: Option<Amount>,
    estimated: bool,
    cache: Cache,
    numbers: Cache,
}

#[pymethods]
impl Measurement {
    #[new]
    #[pyo3(
        signature = (*, id, categories, item, index=None, rows=Vec::new(), total=None, stated=None, estimated=false),
        text_signature = "(*, id, categories, item, index=None, rows=(), total=None, stated=None, estimated=False)"
    )]
    #[expect(clippy::too_many_arguments, reason = "one keyword per field")]
    fn new(
        id: String,
        categories: Vec<String>,
        item: String,
        index: Option<String>,
        rows: Vec<Bound<'_, PyAny>>,
        total: Option<&Bound<'_, PyAny>>,
        stated: Option<&Bound<'_, PyAny>>,
        estimated: bool,
    ) -> PyResult<Self> {
        Ok(Self {
            id,
            categories,
            item,
            index,
            rows: rows
                .into_iter()
                .enumerate()
                .map(|(n, row)| instance::<Takeoff>(&row, &format!("rows[{n}]")).cloned())
                .collect::<PyResult<_>>()?,
            total: total.map(|v| Amount::extract(v, "total")).transpose()?,
            stated: stated.map(|v| Amount::extract(v, "stated")).transpose()?,
            estimated,
            cache: Cache::default(),
            numbers: Cache::default(),
        })
    }

    /// Position ID.
    #[getter]
    fn id(&self) -> &str {
        &self.id
    }
    /// Category numbers of the position, outermost first, as a tuple.
    #[getter]
    fn categories<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        self.numbers
            .get(py, || PyTuple::new(py, &self.categories).map(Bound::unbind))
    }
    /// Item number within its category.
    #[getter]
    fn item(&self) -> &str {
        &self.item
    }
    /// Item index, if any.
    #[getter]
    fn index(&self) -> Option<&str> {
        self.index.as_deref()
    }
    /// Takeoff rows in document order.
    #[getter]
    fn rows<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        self.cache.get(py, || {
            PyTuple::new(py, self.rows.iter().cloned()).map(Bound::unbind)
        })
    }
    /// Quantity computed from the rows.
    #[getter]
    fn total<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::optional(py, self.total.as_ref())
    }
    /// Quantity as written in the document.
    #[getter]
    fn stated<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::optional(py, self.stated.as_ref())
    }
    /// Whether the quantity is an estimate.
    #[getter]
    fn estimated(&self) -> bool {
        self.estimated
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        value::repr(slf)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        value::reduce(slf)
    }
}

impl Value for Measurement {
    fn fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let fields = PyDict::new(py);
        fields.set_item("id", &self.id)?;
        fields.set_item("categories", &self.categories)?;
        fields.set_item("item", &self.item)?;
        fields.set_item("index", &self.index)?;
        fields.set_item("rows", self.rows(py)?)?;
        fields.set_item("total", self.total(py)?)?;
        fields.set_item("stated", self.stated(py)?)?;
        fields.set_item("estimated", self.estimated)?;
        Ok(fields)
    }
}

pub(super) fn wrap(values: Vec<gaeb::Measurement>) -> Vec<Measurement> {
    let takeoff = |v: gaeb::Takeoff| Takeoff {
        row: v.row,
        address: v.address,
        explanation: v.explanation,
        image: v.image,
        value: v.value.as_ref().map(Amount::plain),
    };
    values
        .into_iter()
        .map(|m| Measurement {
            id: m.id,
            categories: m.number.categories,
            item: m.number.item,
            index: m.number.index,
            rows: m.rows.into_iter().map(takeoff).collect(),
            total: m.total.as_ref().map(Amount::plain),
            stated: m.stated.as_ref().map(Amount::lexical),
            estimated: m.estimated,
            cache: Cache::default(),
            numbers: Cache::default(),
        })
        .collect()
}
