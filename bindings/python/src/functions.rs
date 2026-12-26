//! The functions of the Python module that work on any part of a document.

use pyo3::prelude::*;
use pyo3::types::{PyTuple, PyType};

use crate::bridge::Functions;
use crate::model::{PyDocument, functions};

/// Replaces every value of the class `kind` by the result of `change`. The
/// Python package wraps this function to add the types.
#[pyfunction(name = "_edit")]
pub fn edit<'py>(
    within: &Bound<'py, PyAny>,
    kind: &Bound<'py, PyType>,
    change: &Bound<'py, PyAny>,
) -> PyResult<Py<PyAny>> {
    let edit = functions(kind, |class| kind.is(class))?.edit;
    (functions_of(within)?.changed)(within, &|part| edit(part, change))
}

/// Returns all values of the class `kind`. The Python package wraps this function
/// to add the types.
#[pyfunction(name = "_find_all")]
pub fn find_all<'py>(
    within: &Bound<'py, PyAny>,
    kind: &Bound<'py, PyType>,
) -> PyResult<Bound<'py, PyTuple>> {
    let find_all = functions(kind, |class| kind.is(class))?.find_all;
    if let Ok(document) = within.cast::<PyDocument>() {
        // Any other part has to be copied first, which takes long for a whole bill.
        return find_all(kind.py(), &*document.get().0);
    }
    let part = (functions_of(within)?.part)(within)?;
    find_all(kind.py(), &*part)
}

/// The functions for the class of an object. An `Entry.Item` is an `Entry`.
fn functions_of<'py>(object: &Bound<'py, PyAny>) -> PyResult<Functions<'py>> {
    functions(&object.get_type(), |class| {
        object.is_instance(class).is_ok_and(|is| is)
    })
}
