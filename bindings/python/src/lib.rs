//! Python bindings for `bimrails-gaeb`.

use pyo3::prelude::*;

/// Native extension module `bimrails_gaeb._core`.
#[pymodule]
mod _core {
    use pyo3::exceptions::PyValueError;
    use pyo3::prelude::*;

    /// A GAEB document read into the central model.
    #[pyclass(frozen)]
    struct Document(bimrails_gaeb::Document);

    /// Reads a GAEB XML document of any version.
    #[pyfunction]
    fn read_str(text: &str) -> PyResult<Document> {
        bimrails_gaeb::read_str(text)
            .map(Document)
            .map_err(|err| PyValueError::new_err(err.to_string()))
    }

    /// Writes a document as GAEB XML in its version and phase.
    #[pyfunction]
    fn write_string(document: &Document) -> PyResult<String> {
        bimrails_gaeb::write_string(&document.0)
            .map_err(|err| PyValueError::new_err(err.to_string()))
    }

    /// Returns the version of the underlying Rust crate.
    #[pyfunction]
    fn version() -> &'static str {
        bimrails_gaeb::version()
    }
}
