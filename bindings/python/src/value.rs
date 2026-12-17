//! Conversions at the boundary and the protocol of immutable value classes.
//!
//! Value classes derive equality and hashing in Rust (`#[pyclass(eq, hash,
//! frozen)]`). Their `repr` and pickle support both use the keyword arguments
//! that rebuild the object, so `eval(repr(value)) == value` and pickling needs
//! only the public constructor.
use bimrails_gaeb as gaeb;
use pyo3::{
    PyClass,
    buffer::PyBuffer,
    exceptions::{PyTypeError, PyValueError},
    prelude::*,
    pyclass::boolean_struct::True,
    sync::PyOnceLock,
    types::{PyBytes, PyDict, PyInt, PyMapping, PyTuple, PyType},
};
use std::{collections::BTreeMap, hash::Hash};

static DECIMAL: PyOnceLock<Py<PyType>> = PyOnceLock::new();
static NEWOBJ: PyOnceLock<Py<PyAny>> = PyOnceLock::new();

/// `decimal.Decimal`, imported once per interpreter.
pub(crate) fn decimal(py: Python<'_>) -> PyResult<&Bound<'_, PyType>> {
    DECIMAL.import(py, "decimal", "Decimal")
}

/// The exact text of a decimal, compared by spelling.
///
/// `1.0` and `1.00` differ, as they do for the core's [`gaeb::Decimal`]:
/// GAEB documents keep their trailing zeroes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Amount(String);

impl Amount {
    /// A computed result, in plain notation.
    pub(crate) fn plain(number: &gaeb::Number) -> Self {
        Self(number.to_plain_string())
    }

    /// A document value, spelled as in the source.
    pub(crate) fn lexical(number: &gaeb::Decimal) -> Self {
        Self(number.lexical().to_owned())
    }

    /// The core decimal with this spelling, or `None` beyond its length limit.
    pub(crate) fn decimal(&self) -> Option<gaeb::Decimal> {
        gaeb::Decimal::parse(&self.0)
    }

    pub(crate) fn to_object<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        decimal(py)?.call1((self.0.as_str(),))
    }

    pub(crate) fn extract(value: &Bound<'_, PyAny>, name: &str) -> PyResult<Self> {
        from_decimal(value, name).map(|number| Self::lexical(&number))
    }
}

/// Convert an optional amount for a getter or a field.
pub(crate) fn optional<'py>(
    py: Python<'py>,
    value: Option<&Amount>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    value.map(|amount| amount.to_object(py)).transpose()
}

/// Convert an optional core decimal, keeping its spelling.
pub(crate) fn lexical<'py>(
    py: Python<'py>,
    value: Option<&gaeb::Decimal>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    optional(py, value.map(Amount::lexical).as_ref())
}

/// Read a `decimal.Decimal` argument exactly, without binary floating point.
///
/// Python's integer digit limit does not apply to `Decimal`, and writing
/// `Decimal('1E+1000000')` in plain notation would block the interpreter, so
/// the sign, digits and exponent go to [`gaeb::Decimal::from_parts`], which
/// checks the length before writing any digit.
///
/// # Errors
/// `TypeError` for anything but a `decimal.Decimal` (or subclass) and
/// `ValueError` for infinities, NaN and values longer than
/// [`gaeb::Decimal::MAX_LENGTH`] characters in plain notation. Both name the
/// argument.
pub(crate) fn from_decimal(value: &Bound<'_, PyAny>, name: &str) -> PyResult<gaeb::Decimal> {
    let class = decimal(value.py())?;
    if !value.is_instance(class)? {
        return Err(PyTypeError::new_err(format!(
            "{name} must be decimal.Decimal, not {}",
            value.get_type().name()?
        )));
    }
    // Call the base method: a subclass may override as_tuple.
    let (sign, digits, exponent): (u8, Bound<'_, PyTuple>, Bound<'_, PyAny>) =
        class.call_method1("as_tuple", (value,))?.extract()?;
    if !exponent.is_instance_of::<PyInt>() {
        return Err(PyValueError::new_err(format!(
            "{name} must be finite, not {}",
            value.str()?
        )));
    }
    let too_long = || {
        PyValueError::new_err(format!(
            "{name} has more than {} characters in plain notation",
            gaeb::Decimal::MAX_LENGTH
        ))
    };
    if digits.len() > gaeb::Decimal::MAX_LENGTH {
        return Err(too_long());
    }
    let digits: Vec<u8> = digits.extract()?;
    // An exponent beyond i64 cannot fit the length limit either.
    let exponent: i64 = exponent.extract().map_err(|_| too_long())?;
    gaeb::Decimal::from_parts(sign == 1, &digits, exponent).ok_or_else(too_long)
}

/// Prefix an extraction error with the argument it concerns, keeping its type.
pub(crate) fn named(py: Python<'_>, name: &str, error: PyErr) -> PyErr {
    let message = format!("{name}: {}", error.value(py));
    let renamed = if error.is_instance_of::<PyTypeError>(py) {
        PyTypeError::new_err(message)
    } else if error.is_instance_of::<PyValueError>(py) {
        PyValueError::new_err(message)
    } else {
        return error;
    };
    renamed.set_cause(py, Some(error));
    renamed
}

/// Extract a plain value from a container element, naming it on failure.
pub(crate) fn element<'py, T: FromPyObjectOwned<'py>>(
    value: &Bound<'py, PyAny>,
    name: &str,
) -> PyResult<T> {
    value
        .extract::<T>()
        .map_err(Into::into)
        .map_err(|error| named(value.py(), name, error))
}

/// Borrow an instance of a binding class from a container element.
pub(crate) fn instance<'a, T: PyClass<Frozen = True> + Sync>(
    value: &'a Bound<'_, PyAny>,
    name: &str,
) -> PyResult<&'a T> {
    match value.cast::<T>() {
        Ok(bound) => Ok(bound.get()),
        Err(_) => Err(PyTypeError::new_err(format!(
            "{name} must be {}, not {}",
            value.py().get_type::<T>().name()?,
            value.get_type().name()?
        ))),
    }
}

/// Run `operation` on the bytes of any contiguous buffer without the GIL.
///
/// `bytes` is immutable and is borrowed. Any other buffer (`bytearray`,
/// `memoryview`, `array`) may change while the GIL is released, so it is
/// copied first.
///
/// # Errors
/// `TypeError` naming the argument if `data` does not support the buffer
/// protocol with byte items.
pub(crate) fn with_bytes<R: Send>(
    data: &Bound<'_, PyAny>,
    name: &str,
    operation: impl FnOnce(&[u8]) -> R + Send,
) -> PyResult<R> {
    let py = data.py();
    if let Ok(bytes) = data.cast::<PyBytes>() {
        let bytes = bytes.as_bytes();
        return Ok(py.detach(|| operation(bytes)));
    }
    let copy = PyBuffer::<u8>::get(data)
        .and_then(|buffer| buffer.to_vec(py))
        .map_err(|error| {
            let message = format!(
                "{name} must be a bytes-like object, not {}",
                data.get_type()
                    .name()
                    .map_or_else(|_| "unknown".into(), |n| n.to_string())
            );
            let renamed = PyTypeError::new_err(message);
            renamed.set_cause(py, Some(error));
            renamed
        })?;
    Ok(py.detach(|| operation(&copy)))
}

/// Convert every entry of an optional mapping into an ordered map.
///
/// Any `collections.abc.Mapping` is accepted. The entries are read once, so a
/// mapping that changes during conversion cannot be seen half-updated.
///
/// # Errors
/// `TypeError` or `ValueError` naming the entry, or `ValueError` if two keys
/// convert to the same value.
pub(crate) fn keyed<'py, K: Ord, T>(
    values: Option<&Bound<'py, PyMapping>>,
    name: &str,
    extract: impl Fn(&Bound<'py, PyAny>, &str) -> PyResult<K>,
    convert: impl Fn(&Bound<'py, PyAny>, &str) -> PyResult<T>,
) -> PyResult<BTreeMap<K, T>> {
    let mut result = BTreeMap::new();
    let Some(values) = values else {
        return Ok(result);
    };
    for item in values.items()? {
        let (key, value): (Bound<'py, PyAny>, Bound<'py, PyAny>) = item.extract()?;
        let label = format!("{name}[{}]", key.repr()?);
        let converted = extract(&key, &format!("key of {label}"))?;
        if result.insert(converted, convert(&value, &label)?).is_some() {
            return Err(PyValueError::new_err(format!(
                "{name}: two keys convert to the same key as {}",
                key.repr()?
            )));
        }
    }
    Ok(result)
}

/// Convert an optional mapping with plain keys.
pub(crate) fn per_item<'py, K: FromPyObjectOwned<'py> + Ord, T>(
    values: Option<&Bound<'py, PyMapping>>,
    name: &str,
    convert: impl Fn(&Bound<'py, PyAny>, &str) -> PyResult<T>,
) -> PyResult<BTreeMap<K, T>> {
    keyed(values, name, |key, label| element(key, label), convert)
}

/// An immutable class whose constructor accepts all of its fields as keywords.
pub(crate) trait Value: PyClass<Frozen = True> + Sync {
    /// Keyword arguments that rebuild the object, in display order.
    fn fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>>;
}

/// `Name(field=repr, ...)`, which evaluates to an equal object.
pub(crate) fn repr<T: Value>(value: &Bound<'_, T>) -> PyResult<String> {
    let mut parts = Vec::new();
    for (key, field) in value.get().fields(value.py())? {
        parts.push(format!("{key}={}", field.repr()?));
    }
    Ok(format!(
        "{}({})",
        value.as_any().get_type().qualname()?,
        parts.join(", ")
    ))
}

/// `copyreg.__newobj_ex__(cls, (), fields)` for every pickle protocol.
pub(crate) fn reduce<'py, T: Value>(value: &Bound<'py, T>) -> PyResult<Bound<'py, PyTuple>> {
    let py = value.py();
    let rebuild = NEWOBJ.get_or_try_init(py, || {
        py.import("copyreg")?
            .getattr("__newobj_ex__")
            .map(Bound::unbind)
    })?;
    let arguments = (
        value.as_any().get_type(),
        PyTuple::empty(py),
        value.get().fields(py)?,
    );
    (rebuild.bind(py), arguments).into_pyobject(py)
}

/// A Python tuple built at most once from data that is compared elsewhere.
///
/// The cache never takes part in equality or hashing.
pub(crate) struct Cache(PyOnceLock<Py<PyTuple>>);

impl Default for Cache {
    fn default() -> Self {
        Self(PyOnceLock::new())
    }
}

impl Cache {
    pub(crate) fn get<'py>(
        &self,
        py: Python<'py>,
        build: impl FnOnce() -> PyResult<Py<PyTuple>>,
    ) -> PyResult<Bound<'py, PyTuple>> {
        self.0
            .get_or_try_init(py, build)
            .map(|tuple| tuple.bind(py).clone())
    }
}

impl PartialEq for Cache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Cache {}

impl Hash for Cache {
    fn hash<H: std::hash::Hasher>(&self, _: &mut H) {}
}
