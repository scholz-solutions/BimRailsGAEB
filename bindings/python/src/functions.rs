//! The functions of the library. They release the GIL, so that other Python
//! threads run in the meantime.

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
/// Totals, VAT and all other amounts that follow from quantities, prices and
/// rates are not read but calculated, here and after every change of the
/// document.
///
/// White space around texts is dropped, except in formatted text, images,
/// style sheets and rows of quantity takeoffs.
///
/// Raises:
///     ValueError: The text is not well-formed XML or nested too deeply, or
///         its version or phase is missing or unknown.
#[pyfunction]
pub fn read_str(py: Python<'_>, text: &str) -> PyResult<PyDocument> {
    let document = py.detach(|| bimrails_gaeb::read_str(text));
    document.map(PyDocument).map_err(error)
}

/// Writes a document as GAEB XML in its version and phase, following
/// Canonical XML 1.0.
///
/// The library does not validate: it writes what is in the document, also if
/// something is still missing. So work can be saved at any time, and `read_str`
/// reads all of it again. `convert` leaves out what the version and phase have
/// no place for.
///
/// Raises:
///     ValueError: Content would get lost, because XML has no way to say it,
///         e.g. a control character.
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
    /// The version number as written, e.g. `3.1`.
    fn number(&self) -> PyResult<&'static str> {
        Ok(bimrails_gaeb::Version::from_python(*self)?.number())
    }

    /// The edition written as `VersDate`.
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
    let version = Option::<Version>::from_python(version)?.unwrap_or(document.0.version);
    let step = match Option::<Phase>::from_python(phase)? {
        Some(phase) => Convert::to(version, phase),
        None => Convert::to_version(version),
    };
    let (document, losses) = apply(py, document, &step)?;
    Ok((document, losses.into_iter().map(PyLoss).collect()))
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
    let step = py.detach(|| TakeOverBid::new(bid.0.clone()));
    let (document, _) = apply(py, tender, &step.map_err(error)?)?;
    Ok(document)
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

/// Moves an entry with everything in it to another place in the bill, or to
/// another position in the same category.
///
/// The numbers stay, so two entries may have the same one afterwards;
/// `renumber` gives new ones.
///
/// Args:
///     document: The document; it stays as it is.
///     id: The identifier of the entry.
///     before: The identifier of the entry that comes next.
///     into: The identifier of the category at whose end it goes. Without
///         `before` and `into`, it goes to the end of the top level.
///
/// Raises:
///     TypeError: Both `before` and `into` are given.
///     ValueError: The entry or the place does not exist, the place is in the
///         entry itself, or items and categories would be next to each other.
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
///     document: The document; it stays as it is.
///     entry: The new entry.
///     before: The identifier of the entry that comes next.
///     into: The identifier of the category at whose end it goes. Without
///         `before` and `into`, it goes to the end of the top level.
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

/// Numbers categories, items and markup items by their order, with as many
/// digits as the breakdown of the bill says. An index is dropped.
///
/// Only for bills that nobody else has yet: GAEB demands that the numbers of a
/// tender (83) stay the same in the bid (84), and those of an order (86) up to
/// the invoice.
///
/// Args:
///     document: The document; it stays as it is.
///     step: Items are numbered in steps of this, so that others fit in between
///         later; categories always in steps of 1.
///
/// Raises:
///     ValueError: The step is 0, or the breakdown has no level for an entry or
///         one that is too short for its number.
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
