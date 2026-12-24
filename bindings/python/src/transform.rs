//! The transformations of the library.

#![allow(clippy::doc_markdown, reason = "the documentation is for Python")]

use bimrails_gaeb::{Convert, Document, Loss, Phase, TakeOverBid, Transformation, Version};
use pyo3::prelude::*;
use pyo3::types::{PyTuple, PyType};

use crate::bridge::{Bridge, Tuple, calculated, error};
use crate::model::{self, PyDocument, PyVersion};

/// Content that `convert` left out or replaced.
#[pyclass(frozen, eq, name = "Loss", module = "bimrails_gaeb")]
#[derive(Clone, PartialEq)]
pub struct PyLoss(Loss);

#[pymethods]
impl PyLoss {
    /// The fields down to the value in the document before, e.g.
    /// `project.catalogue_assignments[1]`; numbers start at 0.
    #[getter]
    fn path(&self) -> &str {
        &self.0.path
    }

    /// The value that is there instead; none if there is nothing.
    #[getter]
    fn replacement(&self) -> Option<&str> {
        self.0.replacement.as_deref()
    }

    fn __str__(&self) -> String {
        self.0.to_string()
    }

    fn __repr__(&self) -> String {
        format!("{:?}", self.0)
    }
}

/// Takes a document to another version, phase or both.
///
/// Content that the version or phase has no place for is left out, e.g. the
/// prices of a cost estimate (82) in a tender (83). This holds too if the
/// document is in that phase already: while someone works on it, it may have
/// more than is allowed. Without `phase`, only the version counts. What the new version or
/// phase requires in addition, such as the bidder of a bid, is left to the
/// caller.
///
/// Returns:
///     The new document, and what was left out or replaced.
///
/// Raises:
///     ValueError: The version does not have the phase.
#[pyfunction]
#[pyo3(signature = (document, *, version = None, phase = None))]
pub fn convert(
    py: Python<'_>,
    document: &PyDocument,
    version: Option<PyVersion>,
    phase: Option<String>,
) -> PyResult<(PyDocument, Tuple<PyLoss>)> {
    let document = &document.0;
    let version = Option::<Version>::from_python(version)?.unwrap_or(document.version);
    let step = match Option::<Phase>::from_python(phase)? {
        Some(phase) => Convert::to(version, phase),
        None => Convert::to_version(version),
    };
    let result = py.detach(|| step.apply(document.clone()));
    let result = result.map_err(error)?;
    let losses = result.losses.into_iter().map(PyLoss).collect();
    Ok((calculated(result.document), losses))
}

/// Puts the answers of a bid (84) into the tender it answers: the bidder,
/// prices, text complements and so on. All else stays as in the tender.
///
/// The result keeps the phase of the tender; `convert` makes the order (86).
///
/// Raises:
///     ValueError: The bid is of another phase or answers another tender.
#[pyfunction]
pub fn take_over_bid(
    py: Python<'_>,
    tender: &PyDocument,
    bid: &PyDocument,
) -> PyResult<PyDocument> {
    let result = py.detach(|| TakeOverBid::new(bid.0.clone())?.apply(tender.0.clone()));
    result
        .map(|result| calculated(result.document))
        .map_err(error)
}

/// Replaces every value of the class `kind` by what `change` returns for it.
/// The function of the package adds the types.
#[pyfunction]
pub fn edit(
    document: &PyDocument,
    kind: &Bound<'_, PyType>,
    change: &Bound<'_, PyAny>,
) -> PyResult<PyDocument> {
    let mut document: Document = document.0.clone();
    model::edit(&mut document, kind, change)?;
    Ok(calculated(document))
}

/// All values of the class `kind`. The function of the package adds the types.
#[pyfunction]
pub fn find<'py>(
    document: &PyDocument,
    kind: &Bound<'py, PyType>,
) -> PyResult<Bound<'py, PyTuple>> {
    model::find(&document.0, kind)
}
