//! The methods of the class `Document` and what they return. Those that read, write or
//! change a whole document release the GIL, so that other Python threads can run.

#![expect(clippy::doc_markdown, reason = "the documentation is for Python")]

use bimrails_gaeb::model::{Entry, Text};
use bimrails_gaeb::{Document, Notice, NoticeKind, Place, Version};
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::pybacked::PyBackedBytes;
use pyo3::types::PyBytes;

use crate::bridge::{Bridge, Name, Tuple, changed, error, repr};
use crate::model::{PyDocument, PyEntry, PyText};

#[pymethods]
impl PyDocument {
    /// Reads a GAEB XML document of any version.
    ///
    /// Totals, VAT, the quantities of takeoffs and all other values that can be
    /// calculated are not taken from the file. They are calculated here and after
    /// every change of the document. `notices` says where the file states something else.
    ///
    /// If an item has a total and a unit price but no quantity, as in most bids, its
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
    ///         encoding is unknown or wrong, or its version or kind is missing or unknown.
    #[staticmethod]
    fn from_xml(py: Python<'_>, data: PyBackedBytes) -> PyResult<Self> {
        let document = py.detach(|| Document::from_xml(data));
        document.map(Document::to_python).map_err(error)
    }

    /// Writes the document as GAEB XML in its version and kind, following
    /// Canonical XML 1.0, which is always in UTF-8.
    ///
    /// A document can be saved while it is still incomplete, and `from_xml` reads all of it
    /// again. `notices` says what is missing or wrong. Use `convert` to leave out what the
    /// version and kind do not allow. For a bid this happens here, because its amounts depend
    /// on such content.
    ///
    /// Raises:
    ///     Error: XML cannot represent the content, e.g. a control character.
    fn to_xml<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyBytes>> {
        let text = py.detach(|| self.0.to_xml()).map_err(error)?;
        Ok(PyBytes::new(py, text.as_bytes()))
    }

    /// Returns what is missing or wrong in the document for its version and kind, in the
    /// order of the document.
    ///
    /// If there are none, or only those of the kinds `unanswered` and `deviating`, the file
    /// from `to_xml` is valid by the GAEB schema. A document with notices can still be
    /// edited, converted and written, for example as a draft.
    ///
    /// They are found anew with each call. Content without a place in the file of a bid
    /// is no notice, because `to_xml` leaves it out.
    fn notices(&self, py: Python<'_>) -> Tuple<PyNotice> {
        PyNotice::all(py.detach(|| self.0.notices()))
    }

    /// Converts the document to another version. A `WorkPackage` makes a document of
    /// another kind.
    ///
    /// Content that the version does not allow is left out. A bid keeps it, because its
    /// amounts depend on it. It is reported here, and `to_xml` leaves it out.
    ///
    /// Version 3.1 hardly says what belongs to which kind of document, so what 3.2 does not
    /// allow is left out too, e.g. prices in a tender.
    ///
    /// Nothing is made up. If the version requires more, the caller has to add it.
    ///
    /// If the version changes, `creation` loses the names and the certificate of the programs
    /// that wrote the old file. The caller sets the new ones.
    ///
    /// Args:
    ///     version: The version. The number behind the hyphen is the year of the edition.
    ///
    /// Returns:
    ///     The new document, and what was left out or replaced. Content that the version only
    ///     writes in another way is not listed, for example nested lists.
    ///
    /// Raises:
    ///     Error: The version does not have this kind of document.
    fn convert(&self, py: Python<'_>, version: Name<Version>) -> PyResult<(Self, Tuple<PyNotice>)> {
        let (document, changes) = changed(py, self, |it| it.convert(version.0))?;
        Ok((document, PyNotice::all(changes)))
    }

    /// Moves an entry and everything in it to another place in the bill.
    ///
    /// The numbers do not change, so two entries may have the same number
    /// afterwards. Use `renumber` to assign new ones.
    ///
    /// Args:
    ///     id: The identifier of the entry.
    ///     before: The identifier of the entry to move it in front of.
    ///     into: The identifier of the category to append it to. Without `before`
    ///         and `into`, the entry goes to the end of the top level.
    ///
    /// Raises:
    ///     TypeError: Both `before` and `into` are given.
    ///     Error: The entry or the place does not exist, the place is inside
    ///         the entry, or items and categories would be next to each other.
    #[pyo3(signature = (id, *, before = None, into = None))]
    fn move_entry(
        &self,
        py: Python<'_>,
        id: &str,
        before: Option<&str>,
        into: Option<&str>,
    ) -> PyResult<PyDocument> {
        let place = place(before, into)?;
        changed(py, self, |it| it.move_entry(id, place)).map(|(it, ())| it)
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
    ///     entry: The new entry.
    ///     before: The identifier of the entry to insert it in front of.
    ///     into: The identifier of the category to append it to. Without `before`
    ///         and `into`, the entry goes to the end of the top level.
    ///
    /// Raises:
    ///     TypeError: Both `before` and `into` are given.
    ///     Error: The place does not exist, or items and categories would be
    ///         next to each other.
    #[pyo3(signature = (entry, *, before = None, into = None))]
    fn insert_entry(
        &self,
        py: Python<'_>,
        entry: PyEntry,
        before: Option<&str>,
        into: Option<&str>,
    ) -> PyResult<PyDocument> {
        let entry = Entry::from_python(entry)?;
        let place = place(before, into)?;
        changed(py, self, |it| it.insert_entry(entry, place)).map(|(it, ())| it)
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
    fn remove_entry(&self, py: Python<'_>, id: &str) -> PyResult<PyDocument> {
        changed(py, self, |it| it.remove_entry(id)).map(|(it, _)| it)
    }

    /// Renumbers categories and all kinds of items in their current order, with as
    /// many digits as the breakdown of the bill defines. Indices are removed. Remarks
    /// and performance descriptions keep their numbers.
    ///
    /// Use it only before the bill is sent to anyone. GAEB requires the numbers of a
    /// tender to stay the same in the bid, and those of an order up
    /// to the invoice.
    ///
    /// Args:
    ///     step: The distance between the numbers of two items, e.g. 10 to leave
    ///         room for later additions. Categories are always numbered in steps
    ///         of 1.
    ///
    /// Raises:
    ///     Error: The step is 0, the breakdown has no level for an entry, or a
    ///         number does not fit into its level.
    #[pyo3(signature = (*, step = 1))]
    fn renumber(&self, py: Python<'_>, step: u32) -> PyResult<PyDocument> {
        changed(py, self, |it| it.renumber(step)).map(|(it, ())| it)
    }
}

fn place<'a>(before: Option<&'a str>, into: Option<&'a str>) -> PyResult<Place<'a>> {
    match (before, into) {
        (Some(id), None) => Ok(Place::Before(id)),
        (None, Some(id)) => Ok(Place::Into(id)),
        (None, None) => Ok(Place::End),
        (Some(_), Some(_)) => Err(PyTypeError::new_err("either `before` or `into`")),
    }
}

#[pymethods]
impl PyText {
    /// Makes a text without formatting, with a line break between two lines.
    ///
    /// In `Description.outline` and `Description.detail`, it goes into a
    /// `TextNode.Text`::
    ///
    ///     Text(content=[TextNode.Text(Text.from_str("Brickwork"))])
    #[staticmethod]
    fn from_str(text: &str) -> Self {
        Self(Text::from(text))
    }

    fn __str__(&self) -> String {
        self.0.to_string()
    }
}

/// Something in a document that a person should look at.
///
/// `Document.convert` and the methods of `WorkPackage` say with it what they changed, and
/// `Document.notices` what is still to be done.
#[pyclass(frozen, eq, name = "Notice", module = "bimrails_gaeb")]
#[derive(Clone, PartialEq)]
pub struct PyNotice(Notice);

impl PyNotice {
    pub fn all(notices: Vec<Notice>) -> Tuple<Self> {
        Tuple(notices.into_iter().map(Self).collect())
    }
}

#[pymethods]
impl PyNotice {
    /// The path of the field, e.g. `project.catalogue_assignments[1]`. Indices start at
    /// 0. For a change it is the path in the old document.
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
    /// - `left out`: the target does not allow the value
    /// - `replaced`: another value was put in its place
    /// - `missing`: the version and kind require the field
    /// - `unanswered`: the bidder has not answered yet: a price, a percentage, a
    ///   requested quantity or a text complement. The file is valid without it.
    /// - `too long`: the text or number is longer than the version and kind allow
    /// - `malformed`: the value is not written as it has to be, e.g. a number with a comma,
    ///   or a number is out of range
    /// - `not allowed`: the version and kind do not allow the value here, or it has to be
    ///   unique
    /// - `deviating`: the file states something else than what the library has calculated,
    ///   e.g. as the total of an item. Only the calculated value is written.
    #[getter]
    fn kind(&self) -> Name<NoticeKind> {
        Name(self.0.kind)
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

    fn __copy__(slf: Py<Self>) -> Py<Self> {
        slf
    }

    fn __deepcopy__(slf: Py<Self>, _memo: &Bound<'_, PyAny>) -> Py<Self> {
        slf
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        repr(slf.as_any(), &["path", "id", "kind", "text", "replacement"])
    }
}
