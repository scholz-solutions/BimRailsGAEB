//! Converts the values of the model to Python and back.

use std::str::FromStr;
use std::sync::Arc;

use bimrails_gaeb::{Amount, Document, Figure, Part, edit, find_all};
use pyo3::IntoPyObjectExt;
use pyo3::conversion::FromPyObjectOwned;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::pybacked::PyBackedStr;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyString, PyTuple, PyType};

use crate::model::PyDocument;

// It is defined in Python, because the stubs would not contain an exception from here.
pyo3::import_exception!(bimrails_gaeb, Error);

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

impl Bridge for Figure {
    type Object = String;

    fn to_python(self) -> String {
        self.to_string()
    }

    fn from_python(value: String) -> PyResult<Self> {
        Ok(value.into())
    }
}

/// A value whose names the library defines, in Python a `str`. The type hint lists them.
#[derive(Clone, Copy, PartialEq)]
pub struct Name<T>(pub T);

/// A type with such names.
pub trait Named: Copy {
    fn name(self) -> &'static str;

    #[cfg(feature = "stubs")]
    const NAMES: pyo3::inspect::PyStaticExpr;
}

/// Implements [`Named`] and [`Bridge`] for an enum with these variants.
macro_rules! named {
    ($type:ident: $($variant:ident)*) => {
        impl crate::bridge::Named for $type {
            fn name(self) -> &'static str {
                Self::name(self)
            }

            #[cfg(feature = "stubs")]
            const NAMES: pyo3::inspect::PyStaticExpr = pyo3::type_hint_subscript!(
                pyo3::type_hint_identifier!("typing", "Literal"),
                $(pyo3::inspect::PyStaticExpr::Constant {
                    value: pyo3::inspect::PyStaticConstant::Str($type::$variant.name()),
                }),*
            );
        }

        impl Bridge for $type {
            type Object = Name<Self>;

            fn to_python(self) -> Name<Self> {
                Name(self)
            }

            fn from_python(value: Name<Self>) -> PyResult<Self> {
                Ok(value.0)
            }
        }
    };
}
pub(crate) use named;

impl<'py, T: Named> IntoPyObject<'py> for Name<T> {
    type Target = PyString;
    type Output = Bound<'py, PyString>;
    type Error = PyErr;
    #[cfg(feature = "stubs")]
    const OUTPUT_TYPE: pyo3::inspect::PyStaticExpr = T::NAMES;

    fn into_pyobject(self, py: Python<'py>) -> PyResult<Self::Output> {
        Ok(PyString::new(py, self.0.name()))
    }
}

impl<T: Named + FromStr<Err = bimrails_gaeb::Error>> FromPyObject<'_, '_> for Name<T> {
    type Error = PyErr;
    #[cfg(feature = "stubs")]
    const INPUT_TYPE: pyo3::inspect::PyStaticExpr = T::NAMES;

    fn extract(object: Borrowed<'_, '_, PyAny>) -> PyResult<Self> {
        let name: PyBackedStr = object.extract()?;
        name.parse().map(Self).map_err(error)
    }
}

/// An amount, in Python a `decimal.Decimal`.
pub struct Money(Amount);

impl Bridge for Amount {
    type Object = Money;

    fn to_python(self) -> Money {
        Money(self)
    }

    fn from_python(value: Money) -> PyResult<Self> {
        Ok(value.0)
    }
}

impl<'py> IntoPyObject<'py> for Money {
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
        values.resize_with(values.len().max(N), T::default);
        let values = values.try_into();
        values.map_err(|_| PyValueError::new_err(format!("more than {N} values")))
    }
}

/// A list of the model, which is a `tuple` in Python. A `list` would be a copy,
/// and changing it would have no effect on the document.
#[derive(Clone, PartialEq)]
pub struct Tuple<T>(pub Vec<T>);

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
    const INPUT_TYPE: pyo3::inspect::PyStaticExpr = pyo3::type_hint_subscript!(
        pyo3::type_hint_identifier!("collections.abc", "Sequence"),
        <T as FromPyObject<'_, '_>>::INPUT_TYPE
    );

    fn extract(object: Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        object.extract().map(Self)
    }
}

/// A parameter of `__replace__`.
pub enum Replacement<T> {
    /// It was not given.
    None,
    Value(T),
}

impl<T> Replacement<T> {
    /// Puts the value into the field, if there is one.
    pub fn put(self, field: &mut impl Bridge<Object = T>) -> PyResult<()> {
        if let Self::Value(value) = self {
            *field = Bridge::from_python(value)?;
        }
        Ok(())
    }
}

impl<'py, T: FromPyObjectOwned<'py>> FromPyObject<'_, 'py> for Replacement<T> {
    type Error = PyErr;
    #[cfg(feature = "stubs")]
    const INPUT_TYPE: pyo3::inspect::PyStaticExpr = <T as FromPyObject<'_, '_>>::INPUT_TYPE;

    fn extract(object: Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        object.extract().map(Self::Value).map_err(Into::into)
    }
}

/// The fields of an object by name. A variant without content has no `value`.
pub fn fields<'py>(object: &Bound<'py, PyAny>, names: &[&str]) -> PyResult<Bound<'py, PyDict>> {
    let fields = PyDict::new(object.py());
    for name in names {
        if let Some(value) = object.getattr_opt(*name)? {
            fields.set_item(name, value)?;
        }
    }
    Ok(fields)
}

/// The call that creates the object, without the fields that have no value. Of a long
/// list it says only the length, so that a bill can be printed.
pub fn repr(object: &Bound<'_, PyAny>, names: &[&str]) -> PyResult<String> {
    let mut arguments = Vec::new();
    for (name, value) in fields(object, names)? {
        let value = match value.cast::<PyTuple>() {
            Ok(values) if values.iter().all(|value| value.is_none()) => continue,
            Ok(values) if values.len() > 6 => format!("<{} values>", values.len()),
            _ if value.is_none() => continue,
            _ => value.repr()?.to_string(),
        };
        arguments.push(format!("{name}={value}"));
    }
    let class = object.get_type().qualname()?;
    Ok(format!("{class}({})", arguments.join(", ")))
}

/// The functions of the module that work with one type of the model.
pub struct Functions<'py> {
    /// Replaces the values of this type in a part by the results of a Python function.
    pub edit: fn(&mut dyn Part, &Bound<'py, PyAny>) -> PyResult<()>,
    /// The values of this type in a part.
    pub find_all: fn(Python<'py>, &dyn Part) -> PyResult<Bound<'py, PyTuple>>,
    /// The part in an object of this type.
    pub part: fn(&Bound<'py, PyAny>) -> PyResult<Box<dyn Part>>,
    /// Changes a copy of an object of this type.
    pub changed: fn(&Bound<'py, PyAny>, &Change<'_>) -> PyResult<Py<PyAny>>,
}

type Change<'a> = dyn Fn(&mut dyn Part) -> PyResult<()> + 'a;

impl<'py> Functions<'py> {
    pub fn of<T>() -> Self
    where
        T: Part + Clone + Bridge<Object: IntoPyObject<'py> + FromPyObjectOwned<'py>>,
    {
        Self {
            edit: |within, change| {
                let mut result = Ok(());
                edit(within, |value: &mut T| {
                    // Nothing is changed after the first exception.
                    if result.is_ok() {
                        result = change
                            .call1((value.clone().to_python(),))
                            .and_then(|new| part_in(&new))
                            .map(|new| *value = new);
                    }
                });
                result
            },
            find_all: |py, within| {
                let found = find_all::<T>(within).into_iter();
                let found: Vec<_> = found.map(|value| value.clone().to_python()).collect();
                PyTuple::new(py, found)
            },
            part: |object| Ok(Box::new(part_in::<T>(object)?)),
            changed: |object, change| {
                let mut part: T = part_in(object)?;
                change(&mut part)?;
                part.to_python().into_py_any(object.py())
            },
        }
    }
}

fn part_in<'py, T: Bridge<Object: FromPyObjectOwned<'py>>>(
    object: &Bound<'py, PyAny>,
) -> PyResult<T> {
    T::from_python(object.extract().map_err(Into::into)?)
}

/// Converts an error of the library to the exception.
#[expect(clippy::needless_pass_by_value, reason = "used with `map_err`")]
pub fn error(error: bimrails_gaeb::Error) -> PyErr {
    Error::new_err(error.to_string())
}

/// Changes a copy of the document. Releases the GIL.
pub fn changed<T: Send>(
    py: Python<'_>,
    document: &PyDocument,
    change: impl FnOnce(&mut Document) -> Result<T, bimrails_gaeb::Error> + Send,
) -> PyResult<(PyDocument, T)> {
    let result = py.detach(|| {
        let mut document = Document::clone(&document.0);
        let result = change(&mut document)?;
        Ok((PyDocument(Arc::new(document)), result))
    });
    result.map_err(error)
}
