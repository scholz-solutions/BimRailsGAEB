use super::{Document, Schema, gaeb};
use pyo3::{
    exceptions::{PyReferenceError, PyValueError},
    prelude::*,
    types::PyBytes,
};

#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(crate) struct Editor(pub gaeb::Editor);

#[pyclass(frozen, module = "bimrails_gaeb._core")]
pub(crate) struct Element(gaeb::Element);

#[pymethods]
impl Editor {
    fn document(&self, py: Python<'_>) -> PyResult<Document> {
        py.detach(|| self.0.document())
            .map(|doc| Document::from_core(py, doc))
            .map_err(|e| PyValueError::new_err(e.to_string()))
    }
    fn element(&self, py: Python<'_>, id: &str) -> PyResult<Element> {
        py.detach(|| self.0.element(id))
            .map(Element)
            .map_err(|e| PyValueError::new_err(e.to_string()))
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
                if e.code == "edit.deleted" {
                    PyReferenceError::new_err(e.to_string())
                } else {
                    PyValueError::new_err(e.to_string())
                }
            })
    }
}
