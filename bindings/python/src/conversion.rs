use super::{Diagnostic, Document};
use bimrails_gaeb as gaeb;
use pyo3::{exceptions::PyValueError, prelude::*, types::PyBytes};

#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
pub(super) struct Loss {
    path: String,
    reason: String,
    original: Py<PyBytes>,
    offset: usize,
}

#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
pub(super) struct Conversion {
    document: Py<Document>,
    losses: Vec<Py<Loss>>,
    open: Vec<Py<Diagnostic>>,
}

pub(super) fn wrap(
    py: Python<'_>,
    result: Result<gaeb::Conversion, gaeb::Diagnostic>,
) -> PyResult<Conversion> {
    let result = result.map_err(|error| PyValueError::new_err(error.to_string()))?;
    let losses = result
        .losses
        .into_iter()
        .map(|loss| {
            Py::new(
                py,
                Loss {
                    path: loss.path,
                    reason: loss.reason,
                    original: PyBytes::new(py, &loss.original).unbind(),
                    offset: loss.offset,
                },
            )
        })
        .collect::<PyResult<_>>()?;
    let open = result
        .open
        .iter()
        .map(|issue| Py::new(py, Diagnostic::from(issue)))
        .collect::<PyResult<_>>()?;
    Ok(Conversion {
        document: Py::new(py, Document::from_core(py, result.document))?,
        losses,
        open,
    })
}

#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
pub(super) struct Derivation {
    document: Py<Document>,
    open: Vec<Py<Diagnostic>>,
}

pub(super) fn derive(py: Python<'_>, result: gaeb::Derivation) -> PyResult<Derivation> {
    Ok(Derivation {
        document: Py::new(py, Document::from_core(py, result.document))?,
        open: result
            .open
            .iter()
            .map(|issue| Py::new(py, Diagnostic::from(issue)))
            .collect::<PyResult<_>>()?,
    })
}

#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
pub(super) struct Difference {
    path: String,
    before: Option<String>,
    after: Option<String>,
}

impl From<gaeb::Difference> for Difference {
    fn from(change: gaeb::Difference) -> Self {
        Self {
            path: change.path,
            before: change.before,
            after: change.after,
        }
    }
}
