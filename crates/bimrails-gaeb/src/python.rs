//! What `#[python]` needs to make the model available in Python.

use pyo3::conversion::FromPyObjectOwned;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

use crate::Error;

impl From<Error> for PyErr {
    fn from(error: Error) -> Self {
        PyValueError::new_err(error.to_string())
    }
}

/// A list in Python as `tuple`. A `list` would be a copy that can be changed
/// without an effect on the document.
pub(crate) struct Tuple<T>(pub(crate) Vec<T>);

impl<'py, T: IntoPyObject<'py>> IntoPyObject<'py> for Tuple<T> {
    type Target = PyTuple;
    type Output = Bound<'py, PyTuple>;
    type Error = PyErr;
    #[cfg(feature = "python-stubs")]
    const OUTPUT_TYPE: pyo3::inspect::PyStaticExpr = pyo3::type_hint_subscript!(
        <PyTuple as pyo3::PyTypeInfo>::TYPE_HINT,
        T::OUTPUT_TYPE,
        pyo3::inspect::PyStaticExpr::Constant {
            value: pyo3::inspect::PyStaticConstant::Ellipsis,
        }
    );

    fn into_pyobject(self, py: Python<'py>) -> PyResult<Self::Output> {
        PyTuple::new(py, self.0)
    }
}

/// The keyword arguments of `__replace__`.
pub(crate) struct Changes<'py>(pub(crate) Option<Bound<'py, PyDict>>);

impl<'py> Changes<'py> {
    /// The new value of a field, or a copy of the old one.
    pub(crate) fn take<T>(&self, name: &str, old: &T) -> PyResult<T>
    where
        T: Clone + FromPyObjectOwned<'py>,
    {
        let Some(changes) = &self.0 else {
            return Ok(old.clone());
        };
        let Some(value) = changes.get_item(name)? else {
            return Ok(old.clone());
        };
        changes.del_item(name)?;
        value.extract().map_err(Into::into)
    }

    /// Refuses names that are no fields.
    pub(crate) fn finish(&self) -> PyResult<()> {
        match self.0.iter().flat_map(PyDictMethods::keys).next() {
            Some(name) => Err(PyTypeError::new_err(format!("no field {name}"))),
            None => Ok(()),
        }
    }
}
