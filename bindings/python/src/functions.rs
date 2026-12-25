//! The functions of the Python module. Those that read, write or transform a
//! whole document release the GIL, so that other Python threads can run.

#![expect(clippy::doc_markdown, reason = "the documentation is for Python")]

use bimrails_gaeb::{
    Convert, Document, Entry, Insert, Loss, Move, Phase, Place, Remove, Renumber, TakeOverBid,
    Version,
};
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyTuple, PyType};

use crate::bridge::{Bridge, Tuple, apply, calculated, error};
use crate::model::{self, PyDocument, PyEntry, PyVersion};

/// Reads a GAEB XML document of any version.
///
/// Totals, VAT, the quantities of takeoffs and all other values that can be
/// calculated are not taken from the file. They are calculated here and after
/// every change of the document.
///
/// White space around texts is dropped, except in formatted text, images,
/// style sheets and rows of quantity takeoffs.
///
/// Errors in the XML are accepted if the content is still clear, e.g. control
/// characters, which are dropped, or a `&` that is not escaped.
///
/// Raises:
///     ValueError: The text is truncated, is not XML or is nested too deeply, or
///         its version or phase is missing or unknown.
#[pyfunction]
pub fn read_str(py: Python<'_>, text: &str) -> PyResult<PyDocument> {
    let document = py.detach(|| bimrails_gaeb::read_str(text));
    document.map(PyDocument).map_err(error)
}

/// Writes a document as GAEB XML in its version and phase, following
/// Canonical XML 1.0.
///
/// The document is not validated. It can be saved while it is still incomplete,
/// and `read_str` reads all of it again. Use `convert` to leave out what the
/// version and phase do not allow.
///
/// Raises:
///     ValueError: XML cannot represent the content, e.g. a control character.
#[pyfunction]
pub fn write_string(py: Python<'_>, document: &PyDocument) -> PyResult<String> {
    let text = py.detach(|| bimrails_gaeb::write_string(&document.0));
    text.map_err(error)
}

/// Returns the version of the library.
#[pyfunction]
pub fn version() -> &'static str {
    bimrails_gaeb::version()
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "PyO3 needs `&self`")]
#[pymethods]
impl PyVersion {
    /// The version number, e.g. `3.1`.
    fn number(&self) -> PyResult<&'static str> {
        Ok(bimrails_gaeb::Version::from_python(*self)?.number())
    }

    /// The date of the edition, e.g. `2009-12`.
    fn edition(&self) -> PyResult<&'static str> {
        Ok(bimrails_gaeb::Version::from_python(*self)?.edition())
    }
}

/// Content that `convert` left out or replaced.
#[pyclass(frozen, eq, name = "Loss", module = "bimrails_gaeb")]
#[derive(Clone, PartialEq)]
pub struct PyLoss(Loss);

#[pymethods]
impl PyLoss {
    /// The path of the value in the old document, e.g.
    /// `project.catalogue_assignments[1]`. Indices start at 0.
    #[getter]
    fn path(&self) -> &str {
        &self.0.path
    }

    /// The value it was replaced by, or `None` if it was left out.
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

/// Converts a document to another version, phase or both.
///
/// Content that the target does not allow is left out, e.g. the prices of a
/// cost estimate (82) in a tender (83). Converting to the current phase removes
/// everything that the phase does not allow. Without `phase`, only the version
/// decides.
///
/// Nothing is made up. If the target requires more, such as the bidder of a bid,
/// the caller has to add it. What the document already contains is used: the items
/// of an individual order (86ZE) refer to their ordinal numbers in the time contract.
///
/// Amounts are calculated from what the new document contains. A bid (84), for
/// example, does not say which items are alternatives, so they count like any
/// other item.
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
    let version = Option::<Version>::from_python(version)?.unwrap_or(document.0.version);
    let step = match Option::<Phase>::from_python(phase)? {
        Some(phase) => Convert::to(version, phase),
        None => Convert::to_version(version),
    };
    let (document, losses) = apply(py, document, &step)?;
    Ok((document, losses.into_iter().map(PyLoss).collect()))
}

/// Copies the answers of a bid (84) into the tender it answers: the bidder, the
/// prices, the text complements and so on. Everything else stays as in the
/// tender.
///
/// The result keeps the phase of the tender. Use `convert` to turn it into an
/// order (86).
///
/// Raises:
///     ValueError: The document is not a bid, or it answers another tender.
#[pyfunction]
pub fn take_over_bid(
    py: Python<'_>,
    tender: &PyDocument,
    bid: &PyDocument,
) -> PyResult<PyDocument> {
    let step = py.detach(|| TakeOverBid::new(bid.0.clone()));
    let (document, _) = apply(py, tender, &step.map_err(error)?)?;
    Ok(document)
}

/// Replaces every value of the class `kind` by the result of `change`. The
/// Python package wraps this function to add the types.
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

/// Returns all values of the class `kind`. The Python package wraps this function
/// to add the types.
#[pyfunction]
pub fn find<'py>(
    document: &PyDocument,
    kind: &Bound<'py, PyType>,
) -> PyResult<Bound<'py, PyTuple>> {
    model::find(&document.0, kind)
}

/// Moves an entry and everything in it to another place in the bill.
///
/// The numbers do not change, so two entries may have the same number
/// afterwards. Use `renumber` to assign new ones.
///
/// Args:
///     document: The document. It is not changed.
///     id: The identifier of the entry.
///     before: The identifier of the entry to move it in front of.
///     into: The identifier of the category to append it to. Without `before`
///         and `into`, the entry goes to the end of the top level.
///
/// Raises:
///     TypeError: Both `before` and `into` are given.
///     ValueError: The entry or the place does not exist, the place is inside
///         the entry, or items and categories would be next to each other.
#[pyfunction]
#[pyo3(signature = (document, id, *, before = None, into = None))]
pub fn move_entry(
    py: Python<'_>,
    document: &PyDocument,
    id: String,
    before: Option<String>,
    into: Option<String>,
) -> PyResult<PyDocument> {
    apply(py, document, &Move::new(id, place(before, into)?)).map(|(document, _)| document)
}

/// Adds an entry to the bill of quantities.
///
/// Args:
///     document: The document. It is not changed.
///     entry: The new entry.
///     before: The identifier of the entry to insert it in front of.
///     into: The identifier of the category to append it to. Without `before`
///         and `into`, the entry goes to the end of the top level.
///
/// Raises:
///     TypeError: Both `before` and `into` are given.
///     ValueError: The place does not exist, or items and categories would be
///         next to each other.
#[pyfunction]
#[pyo3(signature = (document, entry, *, before = None, into = None))]
pub fn insert_entry(
    py: Python<'_>,
    document: &PyDocument,
    entry: PyEntry,
    before: Option<String>,
    into: Option<String>,
) -> PyResult<PyDocument> {
    let entry = Entry::from_python(entry)?;
    apply(py, document, &Insert::new(entry, place(before, into)?)).map(|(document, _)| document)
}

/// Removes the entry with the identifier `id` and everything in it.
///
/// Raises:
///     ValueError: The entry does not exist.
#[pyfunction]
pub fn remove_entry(py: Python<'_>, document: &PyDocument, id: String) -> PyResult<PyDocument> {
    apply(py, document, &Remove::new(id)).map(|(document, _)| document)
}

/// Renumbers categories, items and markup items in their current order, with as
/// many digits as the breakdown of the bill defines. Indices are removed.
///
/// Use it only before the bill is sent to anyone. GAEB requires the numbers of a
/// tender (83) to stay the same in the bid (84), and those of an order (86) up
/// to the invoice.
///
/// Args:
///     document: The document. It is not changed.
///     step: The distance between the numbers of two items, e.g. 10 to leave
///         room for later additions. Categories are always numbered in steps
///         of 1.
///
/// Raises:
///     ValueError: The step is 0, the breakdown has no level for an entry, or a
///         number does not fit into its level.
#[pyfunction]
#[pyo3(signature = (document, *, step = 1))]
pub fn renumber(py: Python<'_>, document: &PyDocument, step: u32) -> PyResult<PyDocument> {
    apply(py, document, &Renumber::new(step)).map(|(document, _)| document)
}

fn place(before: Option<String>, into: Option<String>) -> PyResult<Place> {
    match (before, into) {
        (Some(id), None) => Ok(Place::Before(id)),
        (None, Some(id)) => Ok(Place::EndOf(id)),
        (None, None) => Ok(Place::End),
        (Some(_), Some(_)) => Err(PyTypeError::new_err("either `before` or `into`")),
    }
}
