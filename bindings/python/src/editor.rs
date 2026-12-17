use super::{Document, gaeb};
use crate::value;
use pyo3::{exceptions::PyReferenceError, prelude::*, types::PyBytes};
use std::sync::{Arc, Mutex, MutexGuard};

/// A working copy of an Award document's bill of quantities.
///
/// Every edit is validated, also against the schema given to
/// ``Award.editor``. An invalid edit raises GaebError and leaves the working
/// copy unchanged. Each operation is linear in the size of the whole
/// document; pass many changes to ``apply_edits``, which pays that once and
/// accepts intermediate states that would be invalid on their own.
/// ``document()`` returns a snapshot. The editor is mutable and not a value.
#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(crate) struct Editor(Copy);

// The working copy, shared with the handles of its elements. Python objects
// are shared between threads, so the edits of one working copy take turns.
type Copy = Arc<Mutex<gaeb::Editor<gaeb::Schema>>>;

fn locked(copy: &Copy) -> Result<MutexGuard<'_, gaeb::Editor<gaeb::Schema>>, gaeb::Error> {
    copy.lock().map_err(|_| {
        gaeb::Diagnostic::unlocated("edit.lock", "an edit of this working copy panicked").into()
    })
}

impl Editor {
    pub(crate) fn new(editor: gaeb::Editor<gaeb::Schema>) -> Self {
        Self(Arc::new(Mutex::new(editor)))
    }
}

/// A handle to one element of an Editor's document.
///
/// The handle follows its element through later edits. Once the element is
/// deleted, its methods raise ReferenceError, as a weak reference proxy does
/// for a collected object.
#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(crate) struct Element {
    owner: Copy,
    key: gaeb::Element,
}

/// A category or item to insert with an Editor or BillEdit.
///
/// Build one with ``Award.item``, ``Award.category``, ``Element.entry`` or
/// ``BillEntry.read``.
#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(super) struct BillEntry(pub(super) gaeb::BillEntry);

#[pymethods]
impl BillEntry {
    /// Import one UTF-8 position or category, including extension fields.
    ///
    /// ``data`` is any bytes-like object. Raises GaebError unless it holds a
    /// single position or category with an ID.
    #[staticmethod]
    fn read(data: &Bound<'_, PyAny>) -> PyResult<Self> {
        value::with_bytes(data, "data", gaeb::BillEntry::read)?
            .map(Self)
            .map_err(crate::failure)
    }
}

/// One edit for ``Editor.apply_edits``; build it with the static methods.
#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(super) struct BillEdit(pub(super) gaeb::BillEdit);

#[pymethods]
impl BillEdit {
    /// Give the position or category ``id`` a new local OZ part and index.
    #[staticmethod]
    #[pyo3(signature = (id, *, number, index=None))]
    fn renumber(id: String, number: String, index: Option<String>) -> Self {
        Self(gaeb::BillEdit::Renumber { id, number, index })
    }
    /// Delete the subtree ``id``.
    #[staticmethod]
    fn remove(id: String) -> Self {
        Self(gaeb::BillEdit::Remove(id))
    }
    /// Insert ``entry`` before the entry ``id``.
    #[staticmethod]
    fn insert_before(id: String, entry: &BillEntry) -> Self {
        Self(gaeb::BillEdit::InsertBefore(id, entry.0.clone()))
    }
    /// Replace the subtree ``id`` with ``entry``, keeping its ID and kind.
    #[staticmethod]
    fn replace(id: String, entry: &BillEntry) -> Self {
        Self(gaeb::BillEdit::Replace(id, entry.0.clone()))
    }
    /// Add ``entry`` to the end of the bill or category ``parent_id``.
    #[staticmethod]
    fn append(parent_id: String, entry: &BillEntry) -> Self {
        Self(gaeb::BillEdit::Append(parent_id, entry.0.clone()))
    }
    /// Move the entry ``id`` before the entry ``anchor_id``.
    #[staticmethod]
    #[pyo3(signature = (id, *, anchor_id))]
    fn move_before(id: String, anchor_id: String) -> Self {
        Self(gaeb::BillEdit::MoveBefore { id, anchor_id })
    }
    /// Move the subtree ``id`` to the end of the bill or category ``parent_id``.
    #[staticmethod]
    #[pyo3(signature = (id, *, parent_id))]
    fn move_to(id: String, parent_id: String) -> Self {
        Self(gaeb::BillEdit::MoveTo { id, parent_id })
    }
}

#[pymethods]
impl Editor {
    /// Apply a sequence of BillEdit objects as one batch.
    ///
    /// All IDs address the document before the batch. Raises GaebError and
    /// leaves the working copy unchanged if the result is invalid.
    fn apply_edits(&self, py: Python<'_>, edits: Vec<Py<BillEdit>>) -> PyResult<()> {
        py.detach(move || locked(&self.0)?.apply_edits(edits.iter().map(|edit| &edit.get().0)))
            .map_err(crate::failure)
    }

    /// Return a snapshot of the edited document.
    fn document(&self, py: Python<'_>) -> PyResult<Document> {
        py.detach(|| Ok(locked(&self.0)?.document().clone()))
            .map(Document::from_core)
            .map_err(crate::failure)
    }
    /// Return a handle tracking the element ``id``.
    ///
    /// Raises GaebError unless the ID resolves uniquely.
    fn element(&self, py: Python<'_>, id: &str) -> PyResult<Element> {
        py.detach(|| locked(&self.0)?.element(id))
            .map(|key| Element {
                owner: Arc::clone(&self.0),
                key,
            })
            .map_err(crate::failure)
    }
    /// Give the position or category ``id`` a new local OZ part and index.
    #[pyo3(signature = (id, *, number, index=None))]
    fn renumber(
        &self,
        py: Python<'_>,
        id: &str,
        number: &str,
        index: Option<&str>,
    ) -> PyResult<()> {
        py.detach(|| locked(&self.0)?.renumber(id, number, index))
            .map_err(crate::failure)
    }
    /// Delete the subtree ``id`` and invalidate its Element handles.
    fn remove(&self, py: Python<'_>, id: &str) -> PyResult<()> {
        py.detach(|| locked(&self.0)?.remove(id))
            .map_err(crate::failure)
    }
    /// Insert ``entry`` before the entry ``id``.
    fn insert_before(&self, py: Python<'_>, id: &str, entry: &BillEntry) -> PyResult<()> {
        py.detach(|| locked(&self.0)?.insert_before(id, entry.0.clone()))
            .map_err(crate::failure)
    }
    /// Replace the subtree ``id`` with ``entry``, keeping its ID and kind.
    fn replace(&self, py: Python<'_>, id: &str, entry: &BillEntry) -> PyResult<()> {
        py.detach(|| locked(&self.0)?.replace(id, entry.0.clone()))
            .map_err(crate::failure)
    }
    /// Add ``entry`` to the end of the bill or category ``parent_id``.
    fn append(&self, py: Python<'_>, parent_id: &str, entry: &BillEntry) -> PyResult<()> {
        py.detach(|| locked(&self.0)?.append(parent_id, entry.0.clone()))
            .map_err(crate::failure)
    }

    /// Move the subtree ``id`` to the end of the bill or category ``parent_id``.
    #[pyo3(signature = (id, *, parent_id))]
    fn move_to(&self, py: Python<'_>, id: &str, parent_id: &str) -> PyResult<()> {
        py.detach(|| locked(&self.0)?.move_to(id, parent_id))
            .map_err(crate::failure)
    }

    /// Move the entry ``id`` before the entry ``anchor_id``.
    #[pyo3(signature = (id, *, anchor_id))]
    fn move_before(&self, py: Python<'_>, id: &str, anchor_id: &str) -> PyResult<()> {
        py.detach(|| locked(&self.0)?.move_before(id, anchor_id))
            .map_err(crate::failure)
    }
}

/// ReferenceError for a deleted element, GaebError otherwise.
fn element_failure(error: gaeb::Error) -> PyErr {
    if error.diagnostic.code == "edit.deleted" {
        PyReferenceError::new_err(error.to_string())
    } else {
        crate::failure(error)
    }
}

#[pymethods]
impl Element {
    /// Copy the element as a new entry with another ID, number and index.
    ///
    /// Raises ReferenceError if the element was deleted.
    #[pyo3(signature = (id, *, number, index=None))]
    fn entry(
        &self,
        py: Python<'_>,
        id: &str,
        number: &str,
        index: Option<&str>,
    ) -> PyResult<BillEntry> {
        py.detach(|| locked(&self.owner)?.entry(&self.key, id, number, index))
            .map(BillEntry)
            .map_err(element_failure)
    }
    /// Return the element's current XML.
    ///
    /// Raises ReferenceError if the element was deleted.
    fn to_bytes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyBytes>> {
        py.detach(|| locked(&self.owner)?.to_bytes(&self.key))
            .map(|bytes| PyBytes::new(py, &bytes))
            .map_err(element_failure)
    }
}
