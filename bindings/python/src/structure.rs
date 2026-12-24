//! Changes of the structure of a bill of quantities.

#![allow(clippy::doc_markdown, reason = "the documentation is for Python")]

use bimrails_gaeb::{Entry, Insert, Move, Place, Remove, Renumber, Transformation};
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;

use crate::bridge::{Bridge, calculated, error};
use crate::model::{PyDocument, PyEntry};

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
    document: &PyDocument,
    id: String,
    before: Option<String>,
    into: Option<String>,
) -> PyResult<PyDocument> {
    apply(document, &Move::new(id, place(before, into)?))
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
    document: &PyDocument,
    entry: PyEntry,
    before: Option<String>,
    into: Option<String>,
) -> PyResult<PyDocument> {
    let entry = Entry::from_python(entry)?;
    apply(document, &Insert::new(entry, place(before, into)?))
}

/// Removes the entry with the identifier `id` and everything in it.
///
/// Raises:
///     ValueError: The entry does not exist.
#[pyfunction]
pub fn remove_entry(document: &PyDocument, id: String) -> PyResult<PyDocument> {
    apply(document, &Remove::new(id))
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
pub fn renumber(document: &PyDocument, step: u32) -> PyResult<PyDocument> {
    apply(document, &Renumber::new(step))
}

fn place(before: Option<String>, into: Option<String>) -> PyResult<Place> {
    match (before, into) {
        (Some(id), None) => Ok(Place::Before(id)),
        (None, Some(id)) => Ok(Place::EndOf(id)),
        (None, None) => Ok(Place::End),
        (Some(_), Some(_)) => Err(PyTypeError::new_err("either `before` or `into`")),
    }
}

fn apply(document: &PyDocument, step: &dyn Transformation) -> PyResult<PyDocument> {
    let result = step.apply(document.0.clone()).map_err(error)?;
    Ok(calculated(result.document))
}
