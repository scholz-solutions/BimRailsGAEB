//! `CPython` bindings. Domain operations run without the GIL.
use bimrails_gaeb as gaeb;
use pyo3::{exceptions::PyValueError, prelude::*, types::PyBytes};
use std::path::PathBuf;

/// Located diagnostic from the GAEB reader or validator.
#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
struct Diagnostic {
    code: &'static str,
    message: String,
    line: usize,
    column: usize,
}

impl From<&gaeb::Diagnostic> for Diagnostic {
    fn from(d: &gaeb::Diagnostic) -> Self {
        Self {
            code: d.code,
            message: d.message.clone(),
            line: d.line,
            column: d.column,
        }
    }
}

/// A decimal occurrence paired with its unmodified character data.
#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
struct Field {
    name: &'static str,
    offset: usize,
    lexical: String,
    value: Py<PyAny>,
}

/// Lossless GAEB input, including any diagnostics.
#[pyclass(frozen, module = "bimrails_gaeb._core")]
struct Document(gaeb::Document);

#[pymethods]
impl Document {
    #[new]
    fn new(py: Python<'_>, data: &[u8]) -> Self {
        Self(py.detach(|| gaeb::Document::read(data)))
    }

    /// Return a byte-for-byte copy.
    fn to_bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, self.0.as_bytes())
    }

    #[getter]
    fn version(&self) -> PyResult<&'static str> {
        Ok(self.profile()?.version)
    }
    #[getter]
    fn phase(&self) -> PyResult<&'static str> {
        Ok(self.profile()?.phase)
    }
    #[getter]
    fn family(&self) -> PyResult<&'static str> {
        Ok(self.profile()?.family)
    }
    #[getter]
    fn diagnostics(&self) -> Vec<Diagnostic> {
        self.0.diagnostics().iter().map(Into::into).collect()
    }

    #[getter]
    fn decimals(&self, py: Python<'_>) -> PyResult<Vec<Field>> {
        let decimal = py.import("decimal")?.getattr("Decimal")?;
        self.0
            .decimals()
            .iter()
            .map(|field| {
                let lexical = field.number.lexical();
                Ok(Field {
                    name: field.name,
                    offset: field.offset,
                    lexical: lexical.into(),
                    value: decimal.call1((lexical,))?.unbind(),
                })
            })
            .collect()
    }
}
impl Document {
    fn profile(&self) -> PyResult<gaeb::Profile> {
        self.0.profile().ok_or_else(|| {
            PyValueError::new_err(
                self.0
                    .diagnostics()
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
        })
    }
}

/// A reusable validator compiled from a trusted local schema.
#[pyclass(frozen, module = "bimrails_gaeb._core")]
// The validator interns names in a RefCell. Share it only under a lock,
// acquired while detached from the interpreter.
struct Schema(std::sync::Mutex<gaeb::Schema>);

#[pymethods]
impl Schema {
    #[new]
    fn new(py: Python<'_>, path: PathBuf) -> PyResult<Self> {
        py.detach(|| gaeb::Schema::compile(path))
            .map(|schema| Self(std::sync::Mutex::new(schema)))
            .map_err(PyValueError::new_err)
    }
    /// Return the XSD violations, separately from identity diagnostics.
    fn validate(&self, py: Python<'_>, document: &Document) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            let schema = self
                .0
                .lock()
                .map_err(|_| PyValueError::new_err("schema unavailable"))?;
            Ok(schema
                .validate(&document.0)
                .iter()
                .map(Into::into)
                .collect())
        })
    }
}

/// Native extension module.
#[pymodule]
mod _core {
    #[pymodule_export]
    use super::{Diagnostic, Document, Field, Schema};
    use pyo3::prelude::*;

    /// Return the version of the underlying Rust crate.
    #[pyfunction]
    fn version() -> &'static str {
        bimrails_gaeb::version()
    }
}
