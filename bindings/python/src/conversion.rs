use super::{Diagnostic, Document};
use crate::value::{self, Value};
use bimrails_gaeb as gaeb;
use pyo3::{
    prelude::*,
    types::{PyDict, PyTuple},
};

/// Content that a conversion or derivation could not carry over.
///
/// ``path`` names the element or attribute in the source document and ``oz``
/// the enclosing bill position. An immutable value: compares equal by
/// content, hashes, and pickles.
#[pyclass(eq, hash, frozen, module = "bimrails_gaeb._core")]
#[derive(PartialEq, Eq, Hash)]
pub(super) struct Loss {
    path: String,
    oz: Option<String>,
    reason: String,
}

#[pymethods]
impl Loss {
    #[new]
    #[pyo3(signature = (*, path, reason, oz=None))]
    fn new(path: String, reason: String, oz: Option<String>) -> Self {
        Self { path, oz, reason }
    }

    /// Path of the element or attribute that could not be carried over.
    #[getter]
    fn path(&self) -> &str {
        &self.path
    }
    /// Position number of the enclosing bill position, if any.
    #[getter]
    fn oz(&self) -> Option<&str> {
        self.oz.as_deref()
    }
    /// Why the content could not be carried over.
    #[getter]
    fn reason(&self) -> &str {
        &self.reason
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        value::repr(slf)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        value::reduce(slf)
    }
}

impl Value for Loss {
    fn fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let fields = PyDict::new(py);
        fields.set_item("path", &self.path)?;
        fields.set_item("oz", &self.oz)?;
        fields.set_item("reason", &self.reason)?;
        Ok(fields)
    }
}

/// The result of ``Document.convert``: the converted document, the content it
/// lost, and open findings. ``losses`` and ``open`` are tuples.
#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
pub(super) struct Conversion {
    /// The converted document.
    document: Py<Document>,
    /// Content that could not be carried over.
    losses: Py<PyTuple>,
    /// Findings that the converted document still has.
    open: Py<PyTuple>,
}

fn losses(py: Python<'_>, losses: Vec<gaeb::Loss>) -> PyResult<Py<PyTuple>> {
    let losses = losses.into_iter().map(|loss| Loss {
        path: loss.path,
        oz: loss.oz,
        reason: loss.reason,
    });
    PyTuple::new(py, losses).map(Bound::unbind)
}

fn open(py: Python<'_>, issues: &[gaeb::Diagnostic]) -> PyResult<Py<PyTuple>> {
    PyTuple::new(py, issues.iter().map(Diagnostic::from)).map(Bound::unbind)
}

pub(super) fn wrap(
    py: Python<'_>,
    result: Result<gaeb::Conversion, gaeb::Error>,
) -> PyResult<Conversion> {
    let result = result.map_err(crate::failure)?;
    Ok(Conversion {
        open: open(py, &result.open)?,
        losses: losses(py, result.losses)?,
        document: Py::new(py, Document::from_core(result.document))?,
    })
}

/// A follow-up document with the content it could not carry over and open
/// findings. ``losses`` and ``open`` are tuples.
#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
pub(super) struct Derivation {
    /// The derived document.
    document: Py<Document>,
    /// Content that could not be carried over.
    losses: Py<PyTuple>,
    /// Findings that the derived document still has.
    open: Py<PyTuple>,
}

pub(super) fn derive(py: Python<'_>, result: gaeb::Derivation) -> PyResult<Derivation> {
    Ok(Derivation {
        open: open(py, &result.open)?,
        losses: losses(py, result.losses)?,
        document: Py::new(py, Document::from_core(result.document))?,
    })
}

/// One content difference between two documents.
///
/// ``before`` is None for added and ``after`` for removed content. An
/// immutable value: compares equal by content, hashes, and pickles.
#[pyclass(eq, hash, frozen, module = "bimrails_gaeb._core", get_all)]
#[derive(PartialEq, Eq, Hash)]
pub(super) struct Difference {
    /// Element path.
    path: String,
    /// Text in this document.
    before: Option<String>,
    /// Text in the other document.
    after: Option<String>,
}

#[pymethods]
impl Difference {
    #[new]
    #[pyo3(signature = (*, path, before=None, after=None))]
    fn new(path: String, before: Option<String>, after: Option<String>) -> Self {
        Self {
            path,
            before,
            after,
        }
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        value::repr(slf)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        value::reduce(slf)
    }
}

impl Value for Difference {
    fn fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let fields = PyDict::new(py);
        fields.set_item("path", &self.path)?;
        fields.set_item("before", &self.before)?;
        fields.set_item("after", &self.after)?;
        Ok(fields)
    }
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
