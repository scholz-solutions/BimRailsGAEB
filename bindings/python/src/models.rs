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

#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
pub(super) struct Award {
    name: Option<String>,
    project: Option<String>,
    project_id: Option<String>,
    currency: Option<String>,
    lines: Vec<Line>,
}

#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
pub(super) struct Order {
    lines: Vec<Line>,
}

#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
pub(super) struct Invoice {
    lines: Vec<Line>,
}

#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
pub(super) struct QtyDeterm {
    lines: Vec<Line>,
}

#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
pub(super) struct ElementalCosting {
    currency: Option<String>,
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
                name: v.name().map(str::to_owned),
                project: v.project().map(str::to_owned),
                project_id: v.project_id().map(str::to_owned),
                currency: v.currency().map(str::to_owned),
                lines: py.detach(|| v.lines().map(line).collect()),
            },
        )?
        .into_any(),
        gaeb::Model::Order(v) => Py::new(
            py,
            Order {
                lines: py.detach(|| v.lines().map(line).collect()),
            },
        )?
        .into_any(),
        gaeb::Model::Invoice(v) => Py::new(
            py,
            Invoice {
                lines: py.detach(|| v.lines().map(line).collect()),
            },
        )?
        .into_any(),
        gaeb::Model::QtyDeterm(v) => Py::new(
            py,
            QtyDeterm {
                lines: py.detach(|| v.lines().map(line).collect()),
            },
        )?
        .into_any(),
        gaeb::Model::ElementalCosting(v) => {
            let entries = py.detach(|| v.approaches().cloned().collect());
            Py::new(
                py,
                ElementalCosting {
                    currency: v.currency().map(str::to_owned),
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
