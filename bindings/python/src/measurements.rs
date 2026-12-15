use super::{amount, gaeb};
use pyo3::prelude::*;

#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
pub(super) struct Takeoff {
    row: String,
    address: String,
    explanation: String,
    image: Option<String>,
    value: Option<Py<PyAny>>,
}

#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
pub(super) struct Measurement {
    id: String,
    categories: Vec<String>,
    item: String,
    index: Option<String>,
    rows: Vec<Py<Takeoff>>,
    total: Option<Py<PyAny>>,
    stated: Option<Py<PyAny>>,
    estimated: bool,
}

pub(super) fn wrap(py: Python<'_>, values: Vec<gaeb::Measurement>) -> PyResult<Vec<Measurement>> {
    let decimal = py.import("decimal")?.getattr("Decimal")?;
    let takeoff = |v: gaeb::Takeoff| {
        Py::new(
            py,
            Takeoff {
                row: v.row,
                address: v.address,
                explanation: v.explanation,
                image: v.image,
                value: amount(&decimal, v.value.map(|n| n.to_plain_string()))?,
            },
        )
    };
    values
        .into_iter()
        .map(|m| {
            Ok(Measurement {
                id: m.id,
                categories: m.number.categories,
                item: m.number.item,
                index: m.number.index,
                rows: m.rows.into_iter().map(takeoff).collect::<PyResult<_>>()?,
                total: amount(&decimal, m.total.map(|n| n.to_plain_string()))?,
                stated: amount(&decimal, m.stated.map(|n| n.lexical().to_owned()))?,
                estimated: m.estimated,
            })
        })
        .collect()
}
