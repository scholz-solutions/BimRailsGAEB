use super::{Diagnostic, Document};
use crate::value::{self, Value};
use bimrails_gaeb as gaeb;
use pyo3::{
    prelude::*,
    types::{PyBytes, PyDict, PyTuple},
};

/// Content that a conversion or derivation could not carry over.
///
/// ``original`` holds the dropped source bytes, found at byte ``offset`` of
/// the source document. An immutable value: compares equal by content,
/// hashes, and pickles.
#[pyclass(eq, hash, frozen, module = "bimrails_gaeb._core")]
#[derive(PartialEq, Eq, Hash)]
pub(super) struct Loss {
    path: String,
    reason: String,
    original: Vec<u8>,
    offset: usize,
}

#[pymethods]
impl Loss {
    #[new]
    #[pyo3(signature = (*, path, reason, original, offset))]
    fn new(
        path: String,
        reason: String,
        original: &Bound<'_, PyAny>,
        offset: usize,
    ) -> PyResult<Self> {
        Ok(Self {
            path,
            reason,
            original: value::with_bytes(original, "original", <[u8]>::to_vec)?,
            offset,
        })
    }

    /// Element path of the dropped content.
    #[getter]
    fn path(&self) -> &str {
        &self.path
    }
    /// Why the content could not be carried over.
    #[getter]
    fn reason(&self) -> &str {
        &self.reason
    }
    /// The dropped source bytes.
    #[getter]
    fn original<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.original)
    }
    /// Byte offset of the dropped content in the source document.
    #[getter]
    fn offset(&self) -> usize {
        self.offset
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
        fields.set_item("reason", &self.reason)?;
        fields.set_item("original", self.original(py))?;
        fields.set_item("offset", self.offset)?;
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
        reason: loss.reason,
        original: loss.original,
        offset: loss.offset,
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
