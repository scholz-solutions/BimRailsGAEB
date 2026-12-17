use super::{CostApproach, failure, gaeb};
use crate::value::{self, Amount, Value};
use pyo3::{
    prelude::*,
    types::{PyDict, PyTuple},
};

/// One position line of a bill, order, invoice or quantity determination.
///
/// Amounts keep the document's spelling. ``source`` is the path of the
/// position in the document. An immutable value:
/// compares equal by content (decimals by spelling), hashes, and pickles.
#[pyclass(eq, hash, frozen, module = "bimrails_gaeb._core")]
#[derive(PartialEq, Eq, Hash)]
pub(super) struct Line {
    /// Position ID, if any.
    #[pyo3(get)]
    id: Option<String>,
    /// Category numbers of the position, outermost first.
    #[pyo3(get)]
    categories: Vec<String>,
    /// Item number within its category.
    #[pyo3(get)]
    item: Option<String>,
    /// Item index, if any.
    #[pyo3(get)]
    index: Option<String>,
    /// The path of the position in the document.
    #[pyo3(get)]
    source: Option<String>,
    quantity: Option<Amount>,
    unit_price: Option<Amount>,
    total: Option<Amount>,
}

#[pymethods]
impl Line {
    #[new]
    #[pyo3(
        signature = (*, id=None, categories=Vec::new(), item=None, index=None, source=None, quantity=None, unit_price=None, total=None),
        text_signature = "(*, id=None, categories=(), item=None, index=None, source=None, quantity=None, unit_price=None, total=None)"
    )]
    #[expect(clippy::too_many_arguments, reason = "one keyword per field")]
    fn new(
        id: Option<String>,
        categories: Vec<String>,
        item: Option<String>,
        index: Option<String>,
        source: Option<String>,
        quantity: Option<&Bound<'_, PyAny>>,
        unit_price: Option<&Bound<'_, PyAny>>,
        total: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let amount = |v: Option<&Bound<'_, PyAny>>, name| v.map(|v| Amount::extract(v, name));
        Ok(Self {
            id,
            categories,
            item,
            index,
            source,
            quantity: amount(quantity, "quantity").transpose()?,
            unit_price: amount(unit_price, "unit_price").transpose()?,
            total: amount(total, "total").transpose()?,
        })
    }

    /// Quantity, as written.
    #[getter]
    fn quantity<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::optional(py, self.quantity.as_ref())
    }
    /// Unit price, as written.
    #[getter]
    fn unit_price<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::optional(py, self.unit_price.as_ref())
    }
    /// Total, as written.
    #[getter]
    fn total<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::optional(py, self.total.as_ref())
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        value::repr(slf)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        value::reduce(slf)
    }
}

impl Value for Line {
    fn fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let fields = PyDict::new(py);
        fields.set_item("id", &self.id)?;
        fields.set_item("categories", &self.categories)?;
        fields.set_item("item", &self.item)?;
        fields.set_item("index", &self.index)?;
        fields.set_item("source", &self.source)?;
        fields.set_item("quantity", self.quantity(py)?)?;
        fields.set_item("unit_price", self.unit_price(py)?)?;
        fields.set_item("total", self.total(py)?)?;
        Ok(fields)
    }
}

/// The model of an Award document: a bill of quantities and its phase.
///
/// ``lines`` is a tuple built once with the model. Methods that derive a
/// follow-up document return a Derivation and raise GaebError if the input
/// or the document does not allow it.
#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(super) struct Award {
    source: gaeb::Document,
    /// Name of the bill of quantities.
    #[pyo3(get)]
    name: Option<String>,
    /// Project name.
    #[pyo3(get)]
    project: Option<String>,
    /// Project ID.
    #[pyo3(get)]
    project_id: Option<String>,
    /// Currency code, such as ``'EUR'``.
    #[pyo3(get)]
    currency: Option<String>,
    /// Position lines in document order.
    #[pyo3(get)]
    lines: Py<PyTuple>,
}

/// The model of an Order document.
///
/// ``lines`` is a tuple built once with the model.
#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(super) struct Order {
    source: gaeb::Document,
    /// Position lines in document order.
    #[pyo3(get)]
    lines: Py<PyTuple>,
}

/// The model of an Invoice document.
///
/// ``lines`` is a tuple built once with the model.
#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(super) struct Invoice {
    source: gaeb::Document,
    /// Position lines in document order.
    #[pyo3(get)]
    lines: Py<PyTuple>,
}

/// The model of a QtyDeterm (quantity determination) document.
///
/// ``lines`` is a tuple built once with the model.
#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(super) struct QtyDeterm {
    source: gaeb::Document,
    /// Position lines in document order.
    #[pyo3(get)]
    lines: Py<PyTuple>,
}

/// The model of an ElementalCosting document.
///
/// ``approaches`` is a tuple built once with the model.
#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(super) struct ElementalCosting {
    source: gaeb::Document,
    /// Currency code, such as ``'EUR'``.
    #[pyo3(get)]
    currency: Option<String>,
    /// Cost approaches in document order.
    #[pyo3(get)]
    approaches: Py<PyTuple>,
}

pub(super) fn wrap(py: Python<'_>, doc: &gaeb::Document) -> PyResult<Py<PyAny>> {
    let line = |(v, source): (gaeb::Line<'_>, Option<String>)| Line {
        id: v.id.map(str::to_owned),
        categories: v.number.as_ref().map_or_default(|n| n.categories.clone()),
        item: v.number.as_ref().map(|n| n.item.clone()),
        index: v.number.and_then(|n| n.index),
        quantity: v.quantity.map(Amount::lexical),
        unit_price: v.unit_price.map(Amount::lexical),
        total: v.total.map(Amount::lexical),
        source,
    };
    // One parse of the document locates every line.
    let lines = |all: Vec<gaeb::Line<'_>>| {
        let sources = doc.locate_all(all.iter().map(|v| v.source));
        all.into_iter().zip(sources).map(line).collect()
    };
    let tuple = |lines: Vec<Line>| PyTuple::new(py, lines).map(Bound::unbind);
    Ok(match doc.model().map_err(failure)? {
        gaeb::Model::Award(v) => Py::new(
            py,
            Award {
                source: doc.clone(),
                name: v.name().map_err(failure)?.map(str::to_owned),
                project: v.project().map_err(failure)?.map(str::to_owned),
                project_id: v.project_id().map_err(failure)?.map(str::to_owned),
                currency: v.currency().map_err(failure)?.map(str::to_owned),
                lines: tuple(py.detach(|| v.lines().map(lines)).map_err(failure)?)?,
            },
        )?
        .into_any(),
        gaeb::Model::Order(v) => Py::new(
            py,
            Order {
                source: doc.clone(),
                lines: tuple(py.detach(|| lines(v.lines())))?,
            },
        )?
        .into_any(),
        gaeb::Model::Invoice(v) => Py::new(
            py,
            Invoice {
                source: doc.clone(),
                lines: tuple(py.detach(|| lines(v.lines())))?,
            },
        )?
        .into_any(),
        gaeb::Model::QtyDeterm(v) => Py::new(
            py,
            QtyDeterm {
                source: doc.clone(),
                lines: tuple(py.detach(|| lines(v.lines())))?,
            },
        )?
        .into_any(),
        gaeb::Model::ElementalCosting(v) => {
            // A document whose approaches cannot all be resolved shows none here;
            // cost_approaches() raises the reason.
            let entries = py.detach(|| v.cost_approaches().unwrap_or_default());
            Py::new(
                py,
                ElementalCosting {
                    source: doc.clone(),
                    currency: v.model().ec_info.as_ref().and_then(|i| i.cur.clone()),
                    approaches: PyTuple::new(py, costs(entries))?.unbind(),
                },
            )?
            .into_any()
        }
        _ => {
            return Err(failure(
                gaeb::Diagnostic::unlocated(
                    "gaeb.unsupported",
                    "the bindings do not know this document family",
                )
                .into(),
            ));
        }
    })
}

pub(super) fn costs(entries: Vec<gaeb::CostApproach>) -> Vec<CostApproach> {
    entries
        .into_iter()
        .map(|entry| CostApproach {
            item_id: entry.item_id,
            key: entry.key,
            unit: entry.unit,
            quantity: entry.quantity.as_ref().map(Amount::lexical),
            performance: entry.performance.as_ref().map(Amount::lexical),
            value: entry.value.as_ref().map(Amount::lexical),
            unit_cost: entry.unit_cost.as_ref().map(Amount::plain),
        })
        .collect()
}

impl Award {
    pub(super) fn view(&self) -> Result<gaeb::Translated<'_, gaeb::central::Award>, gaeb::Error> {
        (&self.source).try_into()
    }
}

impl Order {
    pub(super) fn view(&self) -> Result<gaeb::Translated<'_, gaeb::central::Order>, gaeb::Error> {
        (&self.source).try_into()
    }
}

impl Invoice {
    pub(super) fn view(&self) -> Result<gaeb::Translated<'_, gaeb::central::Invoice>, gaeb::Error> {
        (&self.source).try_into()
    }
}

impl ElementalCosting {
    pub(super) fn view(
        &self,
    ) -> Result<gaeb::Translated<'_, gaeb::central::ElementalCosting>, gaeb::Error> {
        (&self.source).try_into()
    }
}

impl QtyDeterm {
    pub(super) fn view(
        &self,
    ) -> Result<gaeb::Translated<'_, gaeb::central::QtyDetermination>, gaeb::Error> {
        (&self.source).try_into()
    }
}
