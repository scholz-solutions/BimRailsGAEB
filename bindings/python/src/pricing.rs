//! Translate Python Decimal objects through fixed-point strings, without f64.
use crate::value::{self, Amount, Cache, Value, element, from_decimal, instance, keyed, per_item};
use bimrails_gaeb as gaeb;
use pyo3::{
    exceptions::PyTypeError,
    prelude::*,
    types::{PyBool, PyDict, PyInt, PyMapping, PyTuple},
};
use std::collections::BTreeMap;

/// Rounded monetary amounts before and after the signed discount.
///
/// An immutable value: compares equal by content (decimals by spelling),
/// hashes, and pickles.
#[pyclass(eq, hash, frozen, module = "bimrails_gaeb._core")]
#[derive(PartialEq, Eq, Hash)]
pub(super) struct LineAmounts {
    before_discount: Amount,
    discount: Amount,
    after_discount: Amount,
}

#[pymethods]
impl LineAmounts {
    #[new]
    #[pyo3(signature = (*, before_discount, discount, after_discount))]
    fn new(
        before_discount: &Bound<'_, PyAny>,
        discount: &Bound<'_, PyAny>,
        after_discount: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        Ok(Self {
            before_discount: Amount::extract(before_discount, "before_discount")?,
            discount: Amount::extract(discount, "discount")?,
            after_discount: Amount::extract(after_discount, "after_discount")?,
        })
    }

    /// Quantity times unit price, rounded.
    #[getter]
    fn before_discount<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.before_discount.to_object(py)
    }
    /// Signed discount amount, rounded.
    #[getter]
    fn discount<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.discount.to_object(py)
    }
    /// Amount after the discount.
    #[getter]
    fn after_discount<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.after_discount.to_object(py)
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        value::repr(slf)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        value::reduce(slf)
    }
}

impl Value for LineAmounts {
    fn fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let fields = PyDict::new(py);
        fields.set_item("before_discount", self.before_discount(py)?)?;
        fields.set_item("discount", self.discount(py)?)?;
        fields.set_item("after_discount", self.after_discount(py)?)?;
        Ok(fields)
    }
}

/// Decimal per key, from a mapping of `decimal.Decimal` values.
pub(super) fn amounts(
    values: Option<&Bound<'_, PyMapping>>,
    name: &str,
) -> PyResult<BTreeMap<String, gaeb::Decimal>> {
    per_item(values, name, from_decimal)
}

fn optional_decimal(
    value: Option<&Bound<'_, PyAny>>,
    name: &str,
) -> PyResult<Option<gaeb::Decimal>> {
    value.map(|v| from_decimal(v, name)).transpose()
}

pub(super) fn comments(
    values: Option<&Bound<'_, PyMapping>>,
) -> PyResult<BTreeMap<String, Vec<String>>> {
    per_item(values, "comments", element)
}

fn slots(parts: &Bound<'_, PyAny>, name: &str) -> PyResult<Vec<Option<gaeb::Decimal>>> {
    element::<Vec<Bound<'_, PyAny>>>(parts, name)?
        .iter()
        .enumerate()
        .map(|(slot, part)| {
            if part.is_none() {
                Ok(None)
            } else {
                from_decimal(part, &format!("{name}[{slot}]")).map(Some)
            }
        })
        .collect()
}

pub(super) fn components(
    values: Option<&Bound<'_, PyMapping>>,
) -> PyResult<BTreeMap<String, Vec<Option<gaeb::Decimal>>>> {
    per_item(values, "components", slots)
}

/// Bidder entries for one numbered subdescription (GAEB tgSubDescr).
///
/// ``components`` holds unit price components in slots 1–6; None keeps a
/// gap. Raises TypeError or ValueError naming the argument for anything but a
/// finite ``decimal.Decimal``. An immutable value: compares equal by content
/// (decimals by spelling), hashes, and pickles.
#[pyclass(eq, hash, frozen, module = "bimrails_gaeb._core")]
#[derive(PartialEq, Eq, Hash)]
pub(super) struct SubBid(gaeb::SubBid, Cache);

#[pymethods]
impl SubBid {
    #[new]
    #[pyo3(
        signature = (price=None, quantity=None, components=Vec::new()),
        text_signature = "(price=None, quantity=None, components=())"
    )]
    fn new(
        price: Option<&Bound<'_, PyAny>>,
        quantity: Option<&Bound<'_, PyAny>>,
        components: Vec<Option<Bound<'_, PyAny>>>,
    ) -> PyResult<Self> {
        let mut input = gaeb::SubBid::default();
        input.price = optional_decimal(price, "price")?;
        input.quantity = optional_decimal(quantity, "quantity")?;
        input.components = components
            .into_iter()
            .enumerate()
            .map(|(slot, n)| optional_decimal(n.as_ref(), &format!("components[{slot}]")))
            .collect::<PyResult<_>>()?;
        Ok(Self(input, Cache::default()))
    }

    /// Unit price authorized by the client.
    #[getter]
    fn price<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::lexical(py, self.0.price.as_ref())
    }

    /// Bidder quantity requested via ``QtyTBD``.
    #[getter]
    fn quantity<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::lexical(py, self.0.quantity.as_ref())
    }

    /// Unit price components, preserving gaps as None.
    #[getter]
    fn components<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        self.1.get(py, || {
            let values = self
                .0
                .components
                .iter()
                .map(|n| value::lexical(py, n.as_ref()))
                .collect::<PyResult<Vec<_>>>()?;
            PyTuple::new(py, values).map(Bound::unbind)
        })
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        value::repr(slf)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        value::reduce(slf)
    }
}

impl Value for SubBid {
    fn fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let fields = PyDict::new(py);
        fields.set_item("price", self.price(py)?)?;
        fields.set_item("quantity", self.quantity(py)?)?;
        fields.set_item("components", self.components(py)?)?;
        Ok(fields)
    }
}

fn sub_number(number: &Bound<'_, PyAny>, name: &str) -> PyResult<u8> {
    if number.is_instance_of::<PyBool>() || !number.is_instance_of::<PyInt>() {
        return Err(PyTypeError::new_err(format!(
            "{name}: expected an integer subitem number, not {}",
            number.get_type().name()?
        )));
    }
    element(number, name)
}

pub(super) fn sub_complements(
    values: Option<&Bound<'_, PyMapping>>,
) -> PyResult<BTreeMap<(String, u8, String), String>> {
    keyed(
        values,
        "sub_complements",
        |key, name| {
            let (id, number, label): (String, Bound<'_, PyAny>, String) = element(key, name)?;
            Ok((id, sub_number(&number, name)?, label))
        },
        element,
    )
}

pub(super) fn subitems(
    values: Option<&Bound<'_, PyMapping>>,
) -> PyResult<BTreeMap<(String, u8), gaeb::SubBid>> {
    keyed(
        values,
        "subitems",
        |key, name| {
            let (id, number): (String, Bound<'_, PyAny>) = element(key, name)?;
            Ok((id, sub_number(&number, name)?))
        },
        |value, name| Ok(instance::<SubBid>(value, name)?.0.clone()),
    )
}

/// Supplier prices of one order item (GAEB tgOrderItem).
///
/// Raises TypeError or ValueError naming the argument for anything but a
/// finite ``decimal.Decimal``. An immutable value: compares equal by content
/// (decimals by spelling), hashes, and pickles.
#[pyclass(eq, hash, frozen, module = "bimrails_gaeb._core")]
#[derive(PartialEq, Eq, Hash)]
pub(super) struct OrderPrice(gaeb::OrderPrice);

#[pymethods]
impl OrderPrice {
    #[new]
    #[pyo3(signature=(net_price=None, price_basis=None, offer_price=None))]
    fn new(
        net_price: Option<&Bound<'_, PyAny>>,
        price_basis: Option<&Bound<'_, PyAny>>,
        offer_price: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let mut input = gaeb::OrderPrice::default();
        input.net_price = optional_decimal(net_price, "net_price")?;
        input.price_basis = optional_decimal(price_basis, "price_basis")?;
        input.offer_price = optional_decimal(offer_price, "offer_price")?;
        Ok(Self(input))
    }

    /// Net unit price.
    #[getter]
    fn net_price<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::lexical(py, self.0.net_price.as_ref())
    }

    /// Reference quantity for the price.
    #[getter]
    fn price_basis<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::lexical(py, self.0.price_basis.as_ref())
    }

    /// Gross offer price.
    #[getter]
    fn offer_price<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::lexical(py, self.0.offer_price.as_ref())
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        value::repr(slf)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        value::reduce(slf)
    }
}

impl Value for OrderPrice {
    fn fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let fields = PyDict::new(py);
        fields.set_item("net_price", self.net_price(py)?)?;
        fields.set_item("price_basis", self.price_basis(py)?)?;
        fields.set_item("offer_price", self.offer_price(py)?)?;
        Ok(fields)
    }
}

pub(super) fn order_prices(
    values: Option<&Bound<'_, PyMapping>>,
) -> PyResult<BTreeMap<String, gaeb::OrderPrice>> {
    per_item(values, "prices", |value, name| {
        Ok(instance::<OrderPrice>(value, name)?.0.clone())
    })
}

/// Price a quantity with an optional signed percentage.
///
/// Raises TypeError or ValueError naming the argument for anything but a
/// finite ``decimal.Decimal``.
#[pyfunction]
#[pyo3(signature=(quantity,unit_price,discount_percent=None))]
pub(super) fn line_amounts(
    py: Python<'_>,
    quantity: &Bound<'_, PyAny>,
    unit_price: &Bound<'_, PyAny>,
    discount_percent: Option<&Bound<'_, PyAny>>,
) -> PyResult<LineAmounts> {
    let qty = from_decimal(quantity, "quantity")?;
    let price = from_decimal(unit_price, "unit_price")?;
    let percent = optional_decimal(discount_percent, "discount_percent")?;
    let result = py.detach(|| gaeb::line_amounts(&qty, &price, percent.as_ref()));
    Ok(LineAmounts {
        before_discount: Amount::plain(&result.before_discount),
        discount: Amount::plain(&result.discount),
        after_discount: Amount::plain(&result.after_discount),
    })
}

/// One ordered service of a call-off (X86ZE).
///
/// ``id`` defaults to ``source_id``; ``references`` lists the X86ZE IDs a
/// surcharge applies to. Raises TypeError or ValueError naming the argument
/// for anything but a finite ``decimal.Decimal``. An immutable value:
/// compares equal by content (decimals by spelling), hashes, and pickles.
#[pyclass(eq, hash, frozen, module = "bimrails_gaeb._core")]
#[derive(PartialEq, Eq, Hash)]
pub(super) struct CallOffLine(pub(super) gaeb::CallOffLine, Cache);

#[pymethods]
impl CallOffLine {
    #[new]
    #[pyo3(signature=(source_id,*,id=None,quantity=None,material=None,references=None))]
    fn new(
        source_id: String,
        id: Option<String>,
        quantity: Option<&Bound<'_, PyAny>>,
        material: Option<&Bound<'_, PyAny>>,
        references: Option<Vec<String>>,
    ) -> PyResult<Self> {
        let mut input = gaeb::CallOffLine::default();
        input.source_id = source_id;
        input.id = id;
        input.quantity = optional_decimal(quantity, "quantity")?;
        input.material = optional_decimal(material, "material")?;
        input.references = references.unwrap_or_default();
        Ok(Self(input, Cache::default()))
    }

    /// Framework service ID.
    #[getter]
    fn source_id(&self) -> &str {
        &self.0.source_id
    }

    /// X86ZE service ID, if different from the source ID.
    #[getter]
    fn id(&self) -> Option<&str> {
        self.0.id.as_deref()
    }

    /// Ordered quantity or hours, including explicit zero.
    #[getter]
    fn quantity<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::lexical(py, self.0.quantity.as_ref())
    }

    /// Ordered material amount.
    #[getter]
    fn material<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::lexical(py, self.0.material.as_ref())
    }

    /// X86ZE IDs to which a surcharge applies, as a tuple.
    #[getter]
    fn references<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        self.1.get(py, || {
            PyTuple::new(py, &self.0.references).map(Bound::unbind)
        })
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        value::repr(slf)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        value::reduce(slf)
    }
}

impl Value for CallOffLine {
    fn fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let fields = PyDict::new(py);
        fields.set_item("source_id", self.source_id())?;
        fields.set_item("id", self.id())?;
        fields.set_item("quantity", self.quantity(py)?)?;
        fields.set_item("material", self.material(py)?)?;
        fields.set_item("references", self.references(py)?)?;
        Ok(fields)
    }
}

/// Values for one sustainability indicator (GAEB 3.4 §11.1.2).
///
/// ``stages`` maps life cycle stages to values. Raises TypeError or
/// ValueError naming the argument for anything but a finite
/// ``decimal.Decimal``. An immutable value: compares equal by content
/// (decimals by spelling), hashes, and pickles.
#[pyclass(eq, hash, frozen, module = "bimrails_gaeb._core")]
#[derive(PartialEq, Eq, Hash)]
pub(super) struct Indicator(gaeb::Indicator);

#[pymethods]
impl Indicator {
    #[new]
    #[pyo3(signature=(value=None,*,unit=None,conversion_factor=None,stages=None,source=None,comment=None))]
    fn new(
        value: Option<&Bound<'_, PyAny>>,
        unit: Option<String>,
        conversion_factor: Option<&Bound<'_, PyAny>>,
        stages: Option<&Bound<'_, PyMapping>>,
        source: Option<String>,
        comment: Option<String>,
    ) -> PyResult<Self> {
        let mut input = gaeb::Indicator::default();
        input.value = optional_decimal(value, "value")?;
        input.unit = unit;
        input.conversion_factor = optional_decimal(conversion_factor, "conversion_factor")?;
        input.stages = amounts(stages, "stages")?;
        input.source = source;
        input.comment = comment;
        Ok(Self(input))
    }
    /// Unrounded value. Zero and omission are distinct.
    #[getter]
    fn value<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::lexical(py, self.0.value.as_ref())
    }
    /// Positive conversion factor, defaulting to the invitation's factor.
    #[getter]
    fn conversion_factor<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::lexical(py, self.0.conversion_factor.as_ref())
    }
    /// Unit, defaulting to the requested unit.
    #[getter]
    fn unit(&self) -> Option<&str> {
        self.0.unit.as_deref()
    }
    /// Bidder's comment on the indicator.
    #[getter]
    fn comment(&self) -> Option<&str> {
        self.0.comment.as_deref()
    }
    /// Origin of the value. Never fetched.
    #[getter]
    fn source(&self) -> Option<&str> {
        self.0.source.as_deref()
    }
    /// Unrounded values keyed by life cycle stage, as a new dict.
    #[getter]
    fn stages<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let stages = PyDict::new(py);
        for (key, value) in &self.0.stages {
            stages.set_item(key, Amount::lexical(value).to_object(py)?)?;
        }
        Ok(stages)
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        value::repr(slf)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        value::reduce(slf)
    }
}

impl Value for Indicator {
    fn fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let fields = PyDict::new(py);
        fields.set_item("value", self.value(py)?)?;
        fields.set_item("unit", self.unit())?;
        fields.set_item("conversion_factor", self.conversion_factor(py)?)?;
        fields.set_item("stages", self.stages(py)?)?;
        fields.set_item("source", self.source())?;
        fields.set_item("comment", self.comment())?;
        Ok(fields)
    }
}

pub(super) fn indicators(
    values: Option<&Bound<'_, PyMapping>>,
) -> PyResult<BTreeMap<(String, String), gaeb::Indicator>> {
    per_item(values, "sustainability", |value, name| {
        Ok(instance::<Indicator>(value, name)?.0.clone())
    })
}
