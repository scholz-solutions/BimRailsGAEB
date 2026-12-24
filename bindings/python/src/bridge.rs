//! Converts the values of the model to Python and back.

use std::fmt::Display;

use bimrails_gaeb::{Amount, Document, Loss, Part, Quantity, Transformation};
use pyo3::conversion::FromPyObjectOwned;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyTuple, PyType};

use crate::model::PyDocument;

/// A type of the model with its counterpart in Python.
pub trait Bridge: Sized {
    type Object;

    fn to_python(self) -> Self::Object;
    fn from_python(value: Self::Object) -> PyResult<Self>;
}

impl Bridge for String {
    type Object = Self;

    fn to_python(self) -> Self {
        self
    }

    fn from_python(value: Self) -> PyResult<Self> {
        Ok(value)
    }
}

/// A calculated number, in Python a `decimal.Decimal`.
pub struct Decimal<T>(T);

impl Bridge for Amount {
    type Object = Decimal<Self>;

    fn to_python(self) -> Decimal<Self> {
        Decimal(self)
    }

    fn from_python(value: Decimal<Self>) -> PyResult<Self> {
        Ok(value.0)
    }
}

impl Bridge for Quantity {
    type Object = Decimal<Self>;

    fn to_python(self) -> Decimal<Self> {
        Decimal(self)
    }

    fn from_python(value: Decimal<Self>) -> PyResult<Self> {
        Ok(value.0)
    }
}

impl<'py, T: Display> IntoPyObject<'py> for Decimal<T> {
    type Target = PyAny;
    type Output = Bound<'py, PyAny>;
    type Error = PyErr;
    #[cfg(feature = "stubs")]
    const OUTPUT_TYPE: pyo3::inspect::PyStaticExpr =
        pyo3::type_hint_identifier!("decimal", "Decimal");

    fn into_pyobject(self, py: Python<'py>) -> PyResult<Self::Output> {
        static DECIMAL: PyOnceLock<Py<PyType>> = PyOnceLock::new();
        let decimal = DECIMAL.import(py, "decimal", "Decimal")?;
        decimal.call1((self.0.to_string(),))
    }
}

impl<T: Bridge> Bridge for Option<T> {
    type Object = Option<T::Object>;

    fn to_python(self) -> Self::Object {
        self.map(T::to_python)
    }

    fn from_python(value: Self::Object) -> PyResult<Self> {
        value.map(T::from_python).transpose()
    }
}

impl<T: Bridge> Bridge for Box<T> {
    type Object = T::Object;

    fn to_python(self) -> Self::Object {
        (*self).to_python()
    }

    fn from_python(value: Self::Object) -> PyResult<Self> {
        T::from_python(value).map(Self::new)
    }
}

impl<T: Bridge> Bridge for Vec<T> {
    type Object = Tuple<T::Object>;

    fn to_python(self) -> Self::Object {
        Tuple(self.into_iter().map(T::to_python).collect())
    }

    fn from_python(value: Self::Object) -> PyResult<Self> {
        value.0.into_iter().map(T::from_python).collect()
    }
}

impl<T: Bridge + Default, const N: usize> Bridge for [T; N] {
    type Object = Tuple<T::Object>;

    fn to_python(self) -> Self::Object {
        Vec::from(self).to_python()
    }

    /// Missing values at the end are filled with the default.
    fn from_python(value: Self::Object) -> PyResult<Self> {
        let mut values = Vec::from_python(value)?;
        if values.len() > N {
            return Err(PyValueError::new_err(format!("more than {N} values")));
        }
        values.resize_with(N, T::default);
        let values = values.try_into();
        values.map_err(|_| PyValueError::new_err(format!("expected {N} values")))
    }
}

/// A list of the model, which is a `tuple` in Python. A `list` would be a copy,
/// and changing it would have no effect on the document.
#[derive(Clone, PartialEq)]
pub struct Tuple<T>(Vec<T>);

impl<T> Default for Tuple<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> FromIterator<T> for Tuple<T> {
    fn from_iter<I: IntoIterator<Item = T>>(values: I) -> Self {
        Self(values.into_iter().collect())
    }
}

impl<'py, T: IntoPyObject<'py>> IntoPyObject<'py> for Tuple<T> {
    type Target = PyTuple;
    type Output = Bound<'py, PyTuple>;
    type Error = PyErr;
    #[cfg(feature = "stubs")]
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

impl<'py, T: FromPyObjectOwned<'py>> FromPyObject<'_, 'py> for Tuple<T> {
    type Error = PyErr;
    #[cfg(feature = "stubs")]
    const INPUT_TYPE: pyo3::inspect::PyStaticExpr = <Vec<T> as FromPyObject<'_, '_>>::INPUT_TYPE;

    fn extract(object: Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        object.extract().map(Self)
    }
}

/// The keyword arguments of `__replace__`.
pub struct Changes<'py>(pub Option<Bound<'py, PyDict>>);

impl<'py> Changes<'py> {
    /// Sets the field if there is a new value for it.
    pub fn apply<T>(&self, name: &str, field: &mut T) -> PyResult<()>
    where
        T: Bridge<Object: FromPyObjectOwned<'py>>,
    {
        let Some(changes) = &self.0 else {
            return Ok(());
        };
        if let Some(value) = changes.get_item(name)? {
            changes.del_item(name)?;
            *field = T::from_python(value.extract().map_err(Into::into)?)?;
        }
        Ok(())
    }

    /// Fails if a name is left that is not a field.
    pub fn finish(&self) -> PyResult<()> {
        match self.0.iter().flat_map(PyDictMethods::keys).next() {
            Some(name) => Err(PyTypeError::new_err(format!("no field {name}"))),
            None => Ok(()),
        }
    }
}

/// Replaces every value of type `T` in the document by the result of `change`.
/// Stops calling `change` after the first exception.
pub fn edit_values<'py, T>(document: &mut Document, change: &Bound<'py, PyAny>) -> PyResult<()>
where
    T: Part + Clone + Bridge<Object: IntoPyObject<'py> + FromPyObjectOwned<'py>>,
{
    let mut result = Ok(());
    document.edit(|value: &mut T| {
        if result.is_ok() {
            result = change
                .call1((value.clone().to_python(),))
                .and_then(|new| T::from_python(new.extract().map_err(Into::into)?))
                .map(|new| *value = new);
        }
    });
    result
}

/// Returns all values of type `T` in the document.
pub fn find_values<'py, T>(py: Python<'py>, document: &Document) -> PyResult<Bound<'py, PyTuple>>
where
    T: Part + Clone + Bridge<Object: IntoPyObject<'py>>,
{
    let found = document.find::<T>().into_iter();
    PyTuple::new(
        py,
        found
            .map(|value| value.clone().to_python())
            .collect::<Vec<_>>(),
    )
}

/// Selects the function that belongs to a class of the model.
pub fn of_class<F: Copy>(
    functions: &[(Bound<'_, PyType>, F)],
    kind: &Bound<'_, PyType>,
) -> PyResult<F> {
    let found = functions.iter().find(|(class, _)| kind.is(class));
    found
        .map(|(_, function)| *function)
        .ok_or_else(|| PyTypeError::new_err(format!("{kind} is no class of the model")))
}

/// Converts an error of the library to a `ValueError`.
#[expect(clippy::needless_pass_by_value, reason = "used with `map_err`")]
pub fn error(error: bimrails_gaeb::Error) -> PyErr {
    PyValueError::new_err(error.to_string())
}

/// Applies a transformation to a copy of the document. Releases the GIL.
pub fn apply(
    py: Python<'_>,
    document: &PyDocument,
    step: &(impl Transformation + Sync),
) -> PyResult<(PyDocument, Vec<Loss>)> {
    let result = py.detach(|| {
        let result = step.apply(document.0.clone())?;
        Ok((calculated(result.document), result.losses))
    });
    result.map_err(error)
}

/// Calculates the amounts and wraps the document for Python.
pub fn calculated(mut document: Document) -> PyDocument {
    document.calculate();
    PyDocument(document)
}
