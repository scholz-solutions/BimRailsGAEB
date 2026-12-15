use super::{Document, Schema, gaeb};
use pyo3::{exceptions::PyReferenceError, prelude::*, types::PyBytes};

#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(crate) struct Editor(pub gaeb::Editor);

#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(crate) struct Element(gaeb::Element);

#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(super) struct BillEdit(pub(super) gaeb::BillEdit);

#[pymethods]
impl BillEdit {
    #[staticmethod]
    #[pyo3(signature=(id,number,index=None))]
    fn renumber(id: String, number: String, index: Option<String>) -> Self {
        Self(gaeb::BillEdit::Renumber(id, number, index))
    }
    #[staticmethod]
    fn remove(id: String) -> Self {
        Self(gaeb::BillEdit::Remove(id))
    }
    #[staticmethod]
    fn insert_before(id: String, fragment: Vec<u8>) -> Self {
        Self(gaeb::BillEdit::InsertBefore(id, fragment))
    }
    #[staticmethod]
    fn replace(id: String, fragment: Vec<u8>) -> Self {
        Self(gaeb::BillEdit::Replace(id, fragment))
    }
    #[staticmethod]
    fn append(parent_id: String, fragment: Vec<u8>) -> Self {
        Self(gaeb::BillEdit::Append(parent_id, fragment))
    }
    #[staticmethod]
    fn move_before(id: String, anchor_id: String) -> Self {
        Self(gaeb::BillEdit::MoveBefore(id, anchor_id))
    }
    #[staticmethod]
    fn move_to(id: String, parent_id: String) -> Self {
        Self(gaeb::BillEdit::MoveTo(id, parent_id))
    }
}

#[pymethods]
impl Editor {
    fn apply_edits(
        &self,
        py: Python<'_>,
        schema: &Schema,
        edits: Vec<Py<BillEdit>>,
    ) -> PyResult<()> {
        schema.apply(py, move |s| {
            self.0
                .apply_edits(s, edits.iter().map(|edit| &edit.get().0))
        })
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
    #[pyo3(signature=(schema,id,number,index=None))]
    fn renumber(
        &self,
        py: Python<'_>,
        schema: &Schema,
        id: &str,
        number: &str,
        index: Option<&str>,
    ) -> PyResult<()> {
        schema.apply(py, |s| self.0.renumber(s, id, number, index))
    }
    fn remove(&self, py: Python<'_>, schema: &Schema, id: &str) -> PyResult<()> {
        schema.apply(py, |s| self.0.remove(s, id))
    }
    fn insert_before(
        &self,
        py: Python<'_>,
        schema: &Schema,
        id: &str,
        fragment: &[u8],
    ) -> PyResult<()> {
        schema.apply(py, |s| self.0.insert_before(s, id, fragment))
    }
    fn replace(&self, py: Python<'_>, schema: &Schema, id: &str, fragment: &[u8]) -> PyResult<()> {
        schema.apply(py, |s| self.0.replace(s, id, fragment))
    }
    fn append(
        &self,
        py: Python<'_>,
        schema: &Schema,
        parent_id: &str,
        fragment: &[u8],
    ) -> PyResult<()> {
        schema.apply(py, |s| self.0.append(s, parent_id, fragment))
    }

    fn move_to(&self, py: Python<'_>, schema: &Schema, id: &str, parent_id: &str) -> PyResult<()> {
        schema.apply(py, |s| self.0.move_to(s, id, parent_id))
    }

    fn move_before(
        &self,
        py: Python<'_>,
        schema: &Schema,
        id: &str,
        anchor_id: &str,
    ) -> PyResult<()> {
        schema.apply(py, |s| self.0.move_before(s, id, anchor_id))
    }
}

#[pymethods]
impl Element {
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
