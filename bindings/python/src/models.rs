use super::{CostApproach, amount, failure, gaeb, pricing::as_decimal};
use pyo3::{exceptions::PyValueError, prelude::*};

#[derive(Clone)]
#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(super) struct Line {
    #[pyo3(get)]
    id: Option<String>,
    #[pyo3(get)]
    categories: Vec<String>,
    #[pyo3(get)]
    item: Option<String>,
    #[pyo3(get)]
    index: Option<String>,
    #[pyo3(get)]
    source: Option<(usize, usize)>,
    quantity: Option<gaeb::Decimal>,
    unit_price: Option<gaeb::Decimal>,
    total: Option<gaeb::Decimal>,
}

#[pymethods]
impl Line {
    #[getter]
    fn quantity(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        as_decimal(py, self.quantity.as_ref())
    }
    #[getter]
    fn unit_price(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        as_decimal(py, self.unit_price.as_ref())
    }
    #[getter]
    fn total(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        as_decimal(py, self.total.as_ref())
    }
}

#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(super) struct Award {
    source: gaeb::Document,
    #[pyo3(get)]
    name: Option<String>,
    #[pyo3(get)]
    project: Option<String>,
    #[pyo3(get)]
    project_id: Option<String>,
    #[pyo3(get)]
    currency: Option<String>,
    #[pyo3(get)]
    lines: Vec<Line>,
}

#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(super) struct Order {
    source: gaeb::Document,
    #[pyo3(get)]
    lines: Vec<Line>,
}

#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(super) struct Invoice {
    source: gaeb::Document,
    #[pyo3(get)]
    lines: Vec<Line>,
}

#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(super) struct QtyDeterm {
    source: gaeb::Document,
    #[pyo3(get)]
    lines: Vec<Line>,
}

#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(super) struct ElementalCosting {
    source: gaeb::Document,
    #[pyo3(get)]
    currency: Option<String>,
    #[pyo3(get)]
    approaches: Vec<Py<CostApproach>>,
}

pub(super) fn wrap(py: Python<'_>, doc: &gaeb::Document) -> PyResult<Py<PyAny>> {
    let line = |v: gaeb::Line<'_>| Line {
        id: v.id.map(str::to_owned),
        categories: v.number.map_or_default(|n| n.categories.clone()),
        item: v.number.map(|n| n.item.clone()),
        index: v.number.and_then(|n| n.index.clone()),
        quantity: v.quantity.cloned(),
        unit_price: v.unit_price.cloned(),
        total: v.total.cloned(),
        source: doc.locate(v.source),
    };
    Ok(match doc.model().map_err(failure)? {
        gaeb::Model::Award(v) => Py::new(
            py,
            Award {
                source: doc.clone(),
                name: v.model().name().map(str::to_owned),
                project: v.model().project().map(str::to_owned),
                project_id: v.model().project_id().map(str::to_owned),
                currency: v.model().currency().map(str::to_owned),
                lines: py.detach(|| v.model().lines().map(line).collect()),
            },
        )?
        .into_any(),
        gaeb::Model::Order(v) => Py::new(
            py,
            Order {
                source: doc.clone(),
                lines: py.detach(|| v.model().lines().map(line).collect()),
            },
        )?
        .into_any(),
        gaeb::Model::Invoice(v) => Py::new(
            py,
            Invoice {
                source: doc.clone(),
                lines: py.detach(|| v.model().lines().map(line).collect()),
            },
        )?
        .into_any(),
        gaeb::Model::QtyDeterm(v) => Py::new(
            py,
            QtyDeterm {
                source: doc.clone(),
                lines: py.detach(|| v.model().lines().map(line).collect()),
            },
        )?
        .into_any(),
        gaeb::Model::ElementalCosting(v) => {
            let entries = py.detach(|| v.model().approaches().cloned().collect());
            Py::new(
                py,
                ElementalCosting {
                    source: doc.clone(),
                    currency: v.model().currency().map(str::to_owned),
                    approaches: costs(py, entries)?
                        .into_iter()
                        .map(|value| Py::new(py, value))
                        .collect::<PyResult<_>>()?,
                },
            )?
            .into_any()
        }
        _ => return Err(PyValueError::new_err("unknown GAEB family")),
    })
}

pub(super) fn costs(
    py: Python<'_>,
    entries: Vec<gaeb::CostApproach>,
) -> PyResult<Vec<CostApproach>> {
    let decimal = py.import("decimal")?.getattr("Decimal")?;
    let original =
        |value: Option<gaeb::Decimal>| amount(&decimal, value.map(|v| v.lexical().to_owned()));
    entries
        .into_iter()
        .map(|entry| {
            Ok(CostApproach {
                item_id: entry.item_id,
                key: entry.key,
                unit: entry.unit,
                quantity: original(entry.quantity)?,
                performance: original(entry.performance)?,
                value: original(entry.value)?,
                unit_cost: amount(&decimal, entry.unit_cost.map(|v| v.to_plain_string()))?,
            })
        })
        .collect()
}

impl Award {
    pub(super) fn view(&self) -> Result<gaeb::Translated<'_, gaeb::Award>, gaeb::Error> {
        (&self.source).try_into()
    }
}

impl Order {
    pub(super) fn view(&self) -> Result<gaeb::Translated<'_, gaeb::Order>, gaeb::Error> {
        (&self.source).try_into()
    }
}

impl Invoice {
    pub(super) fn view(&self) -> Result<gaeb::Translated<'_, gaeb::Invoice>, gaeb::Error> {
        (&self.source).try_into()
    }
}

impl ElementalCosting {
    pub(super) fn view(&self) -> Result<gaeb::Translated<'_, gaeb::ElementalCosting>, gaeb::Error> {
        (&self.source).try_into()
    }
}

impl QtyDeterm {
    pub(super) fn view(&self) -> Result<gaeb::Translated<'_, gaeb::QtyDeterm>, gaeb::Error> {
        (&self.source).try_into()
    }
}
