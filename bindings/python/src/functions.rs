//! The functions of the Python module. Those that read, write or transform a
//! whole document release the GIL, so that other Python threads can run.

#![expect(clippy::doc_markdown, reason = "the documentation is for Python")]

use bimrails_gaeb::model::Entry;
use bimrails_gaeb::{Document, Notice, Phase, Place, Version};
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::pybacked::PyBackedBytes;
use pyo3::types::{PyBytes, PyTuple, PyType};

use crate::bridge::{Bridge, Functions, Tuple, changed, error, repr};
use crate::model::{PyDocument, PyEntry, functions};

/// Reads a GAEB XML document of any version.
///
/// Totals, VAT, the quantities of takeoffs and all other values that can be
/// calculated are not taken from the file. They are calculated here and after
/// every change of the document.
///
/// If an item has a total and a unit price but no quantity, as in most bids (84), its
/// quantity is calculated from them. An item of a bid without a total does not count.
///
/// Errors in the XML are accepted if the content is still clear, e.g. control
/// characters, which are dropped, or a `&` that is not escaped. White space around
/// texts is dropped too, except in formatted text, images, style sheets and rows of
/// quantity takeoffs.
///
/// Elements and attributes that are not part of GAEB DA XML, such as those of a
/// vendor, are ignored. They are missing when the document is written again.
///
/// Args:
///     data: The bytes of the file, which say themselves which encoding they have.
///
/// Raises:
///     Error: The file is truncated, is not XML or is nested too deeply, its
///         encoding is unknown or wrong, or its version or phase is missing or unknown.
#[pyfunction]
pub fn from_xml(py: Python<'_>, data: PyBackedBytes) -> PyResult<PyDocument> {
    let document = py.detach(|| Document::from_xml(data));
    document.map(PyDocument).map_err(error)
}

/// Writes a document as GAEB XML in its version and phase, following
/// Canonical XML 1.0, which is always in UTF-8.
///
/// A document can be saved while it is still incomplete, and `from_xml` reads all of it
/// again. `notices` says what is missing or wrong. Use `convert` to leave out what the
/// version and phase do not allow. For a bid (84) this happens here, because `convert`
/// keeps such content.
///
/// Raises:
///     Error: XML cannot represent the content, e.g. a control character.
#[pyfunction]
pub fn to_xml<'py>(py: Python<'py>, document: &PyDocument) -> PyResult<Bound<'py, PyBytes>> {
    let text = py.detach(|| document.0.to_xml()).map_err(error)?;
    Ok(PyBytes::new(py, text.as_bytes()))
}

/// Something in a document that a person should look at.
///
/// `convert` says with it what it changed, and `notices` what is still to be done.
#[pyclass(frozen, eq, name = "Notice", module = "bimrails_gaeb")]
#[derive(Clone, PartialEq)]
pub struct PyNotice(Notice);

#[pymethods]
impl PyNotice {
    /// The path of the field, e.g. `project.catalogue_assignments[1]`. Indices start at
    /// 0. From `convert` it is the path in the old document.
    #[getter]
    fn path(&self) -> &str {
        &self.0.path
    }

    /// The identifier of the item, category or other part that contains the field, if
    /// there is one around it.
    #[getter]
    fn id(&self) -> Option<&str> {
        self.0.id.as_deref()
    }

    /// What it is about.
    ///
    /// - `left out`: the target of the conversion does not allow the value
    /// - `replaced`: the conversion put another value in its place
    /// - `missing`: the version and phase require the field
    /// - `unanswered`: the bidder has not answered yet: a price, a percentage, a
    ///   requested quantity or a text complement. The file is valid without it.
    /// - `too long`: the text or number is longer than the version and phase allow
    /// - `malformed`: the value is not written as it has to be, e.g. a number with a comma,
    ///   or a number is out of range
    /// - `not allowed`: the version and phase do not allow the value here, or it has to be
    ///   unique
    /// - `deviating`: the file states something else than what the library has calculated,
    ///   e.g. as the total of an item. Only the calculated value is written.
    #[getter]
    fn kind(&self) -> &str {
        self.0.kind.name()
    }

    /// The notice for a person, e.g. `longer than 20 characters`.
    #[getter]
    fn text(&self) -> &str {
        &self.0.text
    }

    /// The value that a conversion put in place of the old one. A discount that became a
    /// percentage ends with ` %`.
    #[getter]
    fn replacement(&self) -> Option<&str> {
        self.0.replacement.as_deref()
    }

    fn __str__(&self) -> String {
        self.0.to_string()
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        repr(slf.as_any(), &["path", "id", "kind", "text", "replacement"])
    }
}

/// Returns what is missing or wrong in a document for its version and phase, in the
/// order of the document.
///
/// If there are none, or only those of the kinds `unanswered` and `deviating`, the file from
/// `to_xml` is valid by the GAEB schema. A document with notices can still be edited, converted and
/// written, for example as a draft.
///
/// They are found anew with each call, so they always fit the given document. Content
/// without a place in the file of a bid (84) is no notice, because `to_xml` leaves it out.
#[pyfunction]
pub fn notices(py: Python<'_>, document: &PyDocument) -> Tuple<PyNotice> {
    let notices = py.detach(|| document.0.notices());
    Tuple(notices.into_iter().map(PyNotice).collect())
}

/// Converts a document to another version, phase or both.
///
/// Content that the target does not allow is left out, e.g. the prices of a
/// cost estimate (82) in a tender (83). Without `phase`, the document keeps its phase.
/// Version 3.1 allows nearly the same content in every phase. So give the phase to
/// remove what does not belong to it, e.g. prices in a tender (83).
///
/// Nothing is made up. If the target requires more, such as the bidder of a bid,
/// the caller has to add it. What the document already contains is used: the items
/// of an individual order (86ZE) refer to their ordinal numbers in the time contract.
///
/// If the version or phase changes, `creation` loses the names and the certificate of
/// the programs that wrote the old file. The caller sets the new ones.
///
/// An entry that is marked as dropped is left out as a whole if the target does not
/// allow the mark. Only a bid (84) keeps it. In a new invoice (89, 89B), discounts that
/// are amounts become percentages, so that a partial invoice contains only a part of
/// them. The quantities to which a markup item applies are reduced to the billed part. An
/// agreed lump sum stays.
///
/// A bid (84) keeps what its file cannot contain, for example which items are
/// alternatives, because its amounts depend on it. It is reported here, and `to_xml`
/// leaves it out.
///
/// Args:
///     document: The document. It is not changed.
///     version: `3.1-2007`, `3.1-2009`, `3.2`, `3.3-2021`, `3.3-2023` or `3.4`. The
///         number behind the hyphen is the year of the edition.
///     phase: The number of the phase, e.g. `83`.
///
/// Returns:
///     The new document, and what was left out or replaced. Content that the target only
///     writes in another way is not listed, for example a list in the long text of a
///     time contract, which becomes paragraphs without numbers.
///
/// Raises:
///     Error: The version or phase is unknown, or the version does not have the phase.
#[pyfunction]
#[pyo3(signature = (document, *, version = None, phase = None))]
pub fn convert(
    py: Python<'_>,
    document: &PyDocument,
    version: Option<String>,
    phase: Option<String>,
) -> PyResult<(PyDocument, Tuple<PyNotice>)> {
    let version = Option::<Version>::from_python(version)?;
    let phase = Option::<Phase>::from_python(phase)?;
    let (document, changes) = changed(py, document, |it| it.convert(version, phase))?;
    let changes = changes.into_iter().map(PyNotice).collect();
    Ok((document, Tuple(changes)))
}

/// Copies the answers of a bid (84, or 84Z of a time contract) into the tender it
/// answers: the bidder, the prices or markups, the text complements and so on.
/// Everything else stays as in the tender.
///
/// Entries are matched by their ordinal numbers. Those that the bid does not contain
/// stay as they are.
///
/// The result keeps the phase of the tender. Use `convert` to turn it into an
/// order (86 or 86ZR).
///
/// Raises:
///     Error: `bid` is not a bid or answers another tender, or `tender` is already an
///         order or an invoice.
#[pyfunction]
pub fn take_over_bid(
    py: Python<'_>,
    tender: &PyDocument,
    bid: &PyDocument,
) -> PyResult<PyDocument> {
    let (order, ()) = changed(py, tender, |it| it.take_over_bid(&bid.0))?;
    Ok(order)
}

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
        return find_all(kind.py(), &document.get().0);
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
///     Error: The entry or the place does not exist, the place is inside
///         the entry, or items and categories would be next to each other.
#[pyfunction]
#[pyo3(signature = (document, id, *, before = None, into = None))]
pub fn move_entry(
    py: Python<'_>,
    document: &PyDocument,
    id: &str,
    before: Option<&str>,
    into: Option<&str>,
) -> PyResult<PyDocument> {
    let place = place(before, into)?;
    changed(py, document, |it| it.move_entry(id, place)).map(|(it, ())| it)
}

/// Adds an entry to the bill of quantities, e.g. a new one, a copy of one that is
/// already there, or one of another bill.
///
/// The entry and those in it get a new identifier if they have none, or one that is
/// already used in the document. References from one of them to another follow. All
/// other references stay as they are: a copy of a markup item applies to the same items
/// as the original. In an entry of another bill, they can lead to nothing or to
/// something else here, e.g. to another catalogue. The numbers stay too; `renumber`
/// assigns new ones.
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
///     Error: The place does not exist, or items and categories would be
///         next to each other.
#[pyfunction]
#[pyo3(signature = (document, entry, *, before = None, into = None))]
pub fn insert_entry(
    py: Python<'_>,
    document: &PyDocument,
    entry: PyEntry,
    before: Option<&str>,
    into: Option<&str>,
) -> PyResult<PyDocument> {
    let entry = Entry::from_python(entry)?;
    let place = place(before, into)?;
    changed(py, document, |it| it.insert_entry(entry, place)).map(|(it, ())| it)
}

/// Removes the entry with the identifier `id` and everything in it.
///
/// It also disappears from the lists that name it: the lots of a lot group, the items
/// of a markup item, the base items of an extended use, and the parts of a wage change.
/// A lot group or a wage change with nothing left to apply to is removed too. A
/// `TextSource` that names the entry stays, because it shows that the text of its item is
/// incomplete.
///
/// Raises:
///     Error: The entry does not exist.
#[pyfunction]
pub fn remove_entry(py: Python<'_>, document: &PyDocument, id: &str) -> PyResult<PyDocument> {
    changed(py, document, |it| it.remove_entry(id)).map(|(it, _)| it)
}

/// Renumbers categories and all kinds of items in their current order, with as
/// many digits as the breakdown of the bill defines. Indices are removed. Remarks
/// and performance descriptions keep their numbers.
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
///     Error: The step is 0, the breakdown has no level for an entry, or a
///         number does not fit into its level.
#[pyfunction]
#[pyo3(signature = (document, *, step = 1))]
pub fn renumber(py: Python<'_>, document: &PyDocument, step: u32) -> PyResult<PyDocument> {
    changed(py, document, |it| it.renumber(step)).map(|(it, ())| it)
}

fn place<'a>(before: Option<&'a str>, into: Option<&'a str>) -> PyResult<Place<'a>> {
    match (before, into) {
        (Some(id), None) => Ok(Place::Before(id)),
        (None, Some(id)) => Ok(Place::Into(id)),
        (None, None) => Ok(Place::End),
        (Some(_), Some(_)) => Err(PyTypeError::new_err("either `before` or `into`")),
    }
}
