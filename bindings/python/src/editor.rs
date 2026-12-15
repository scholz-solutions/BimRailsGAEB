use super::{Document, gaeb};
use pyo3::{exceptions::PyReferenceError, prelude::*, types::PyBytes};

#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(crate) struct Editor(pub gaeb::Editor<gaeb::Schema>);

#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(crate) struct Element(gaeb::Element);

#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(super) struct BillEntry(pub(super) gaeb::BillEntry);

#[pymethods]
impl BillEntry {
    #[staticmethod]
    fn read(py: Python<'_>, data: &[u8]) -> PyResult<Self> {
        py.detach(|| gaeb::BillEntry::read(data))
            .map(Self)
            .map_err(crate::failure)
    }
}

#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(super) struct BillEdit(pub(super) gaeb::BillEdit);

#[pymethods]
impl BillEdit {
    #[staticmethod]
    #[pyo3(signature=(id,number,index=None))]
    fn renumber(id: String, number: String, index: Option<String>) -> Self {
        Self(gaeb::BillEdit::Renumber { id, number, index })
    }
    #[staticmethod]
    fn remove(id: String) -> Self {
        Self(gaeb::BillEdit::Remove(id))
    }
    #[staticmethod]
    fn insert_before(id: String, entry: &BillEntry) -> Self {
        Self(gaeb::BillEdit::InsertBefore(id, entry.0.clone()))
    }
    #[staticmethod]
    fn replace(id: String, entry: &BillEntry) -> Self {
        Self(gaeb::BillEdit::Replace(id, entry.0.clone()))
    }
    #[staticmethod]
    fn append(parent_id: String, entry: &BillEntry) -> Self {
        Self(gaeb::BillEdit::Append(parent_id, entry.0.clone()))
    }
    #[staticmethod]
    fn move_before(id: String, anchor_id: String) -> Self {
        Self(gaeb::BillEdit::MoveBefore { id, anchor_id })
    }
    #[staticmethod]
    fn move_to(id: String, parent_id: String) -> Self {
        Self(gaeb::BillEdit::MoveTo { id, parent_id })
    }
}

#[pymethods]
impl Editor {
    fn apply_edits(&self, py: Python<'_>, edits: Vec<Py<BillEdit>>) -> PyResult<()> {
        py.detach(move || self.0.apply_edits(edits.iter().map(|edit| &edit.get().0)))
            .map_err(crate::failure)
    }

    fn document(&self, py: Python<'_>) -> PyResult<Document> {
        py.detach(|| self.0.document())
            .map(|doc| Document::from_core(py, doc))
            .map_err(crate::failure)
    }
    fn element(&self, py: Python<'_>, id: &str) -> PyResult<Element> {
        py.detach(|| self.0.element(id))
            .map(Element)
            .map_err(crate::failure)
    }
    #[pyo3(signature=(id,number,index=None))]
    fn renumber(
        &self,
        py: Python<'_>,
        id: &str,
        number: &str,
        index: Option<&str>,
    ) -> PyResult<()> {
        py.detach(|| self.0.renumber(id, number, index))
            .map_err(crate::failure)
    }
    fn remove(&self, py: Python<'_>, id: &str) -> PyResult<()> {
        py.detach(|| self.0.remove(id)).map_err(crate::failure)
    }
    fn insert_before(&self, py: Python<'_>, id: &str, entry: &BillEntry) -> PyResult<()> {
        py.detach(|| self.0.insert_before(id, entry.0.clone()))
            .map_err(crate::failure)
    }
    fn replace(&self, py: Python<'_>, id: &str, entry: &BillEntry) -> PyResult<()> {
        py.detach(|| self.0.replace(id, entry.0.clone()))
            .map_err(crate::failure)
    }
    fn append(&self, py: Python<'_>, parent_id: &str, entry: &BillEntry) -> PyResult<()> {
        py.detach(|| self.0.append(parent_id, entry.0.clone()))
            .map_err(crate::failure)
    }

    fn move_to(&self, py: Python<'_>, id: &str, parent_id: &str) -> PyResult<()> {
        py.detach(|| self.0.move_to(id, parent_id))
            .map_err(crate::failure)
    }

    fn move_before(&self, py: Python<'_>, id: &str, anchor_id: &str) -> PyResult<()> {
        py.detach(|| self.0.move_before(id, anchor_id))
            .map_err(crate::failure)
    }
}

#[pymethods]
impl Element {
    #[pyo3(signature=(id,number,index=None))]
    fn entry(
        &self,
        py: Python<'_>,
        id: &str,
        number: &str,
        index: Option<&str>,
    ) -> PyResult<BillEntry> {
        py.detach(|| self.0.entry(id, number, index))
            .map(BillEntry)
            .map_err(crate::failure)
    }
    fn to_bytes(&self, py: Python<'_>) -> PyResult<Py<PyBytes>> {
        py.detach(|| self.0.to_bytes())
            .map(|bytes| PyBytes::new(py, &bytes).unbind())
            .map_err(|e| {
                if e.diagnostic.code == "edit.deleted" {
                    PyReferenceError::new_err(e.to_string())
                } else {
                    crate::failure(e)
                }
            })
    }
}
