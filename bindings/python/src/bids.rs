//! Translate the Rust price table without applying Python arithmetic.
use super::{Diagnostic, Document, diagnostics};
use crate::value::{self, Amount, Cache, Value};
use bimrails_gaeb as gaeb;
use pyo3::{
    exceptions::PyValueError,
    prelude::*,
    types::{PyDict, PyTuple},
};

/// A bidder, owner or site address.
///
/// An immutable value: compares equal by content, hashes, and pickles.
#[pyclass(eq, hash, frozen, module = "bimrails_gaeb._core", get_all)]
#[derive(PartialEq, Eq, Hash)]
pub(super) struct Bidder {
    /// Name.
    name: String,
    /// Street and house number.
    street: String,
    /// Postal code.
    postal_code: String,
    /// City.
    city: String,
}

#[pymethods]
impl Bidder {
    #[new]
    fn new(name: String, street: String, postal_code: String, city: String) -> Self {
        Self {
            name,
            street,
            postal_code,
            city,
        }
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        value::repr(slf)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        value::reduce(slf)
    }
}

impl Value for Bidder {
    fn fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let fields = PyDict::new(py);
        fields.set_item("name", &self.name)?;
        fields.set_item("street", &self.street)?;
        fields.set_item("postal_code", &self.postal_code)?;
        fields.set_item("city", &self.city)?;
        Ok(fields)
    }
}

impl From<&Bidder> for gaeb::Bidder {
    fn from(value: &Bidder) -> Self {
        let mut bidder = Self::default();
        bidder.name.clone_from(&value.name);
        bidder.street.clone_from(&value.street);
        bidder.postal_code.clone_from(&value.postal_code);
        bidder.city.clone_from(&value.city);
        bidder
    }
}

/// One bid's entry in a row of the price table.
///
/// ``contribution`` is computed; the other amounts keep the bid's spelling.
/// An immutable value: compares equal by content (decimals by spelling),
/// hashes, and pickles.
#[pyclass(eq, hash, frozen, module = "bimrails_gaeb._core")]
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct Offer {
    not_offered: bool,
    quantity: Option<Amount>,
    unit_price: Option<Amount>,
    markup_percent: Option<Amount>,
    contribution: Option<Amount>,
}

#[pymethods]
impl Offer {
    #[new]
    #[pyo3(signature = (*, not_offered=false, quantity=None, unit_price=None, markup_percent=None, contribution=None))]
    fn new(
        not_offered: bool,
        quantity: Option<&Bound<'_, PyAny>>,
        unit_price: Option<&Bound<'_, PyAny>>,
        markup_percent: Option<&Bound<'_, PyAny>>,
        contribution: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let amount = |v: Option<&Bound<'_, PyAny>>, name| v.map(|v| Amount::extract(v, name));
        Ok(Self {
            not_offered,
            quantity: amount(quantity, "quantity").transpose()?,
            unit_price: amount(unit_price, "unit_price").transpose()?,
            markup_percent: amount(markup_percent, "markup_percent").transpose()?,
            contribution: amount(contribution, "contribution").transpose()?,
        })
    }

    /// Whether the bidder marked the item as not offered.
    #[getter]
    fn not_offered(&self) -> bool {
        self.not_offered
    }
    /// Quantity, as written in the bid.
    #[getter]
    fn quantity<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::optional(py, self.quantity.as_ref())
    }
    /// Unit price, as written in the bid.
    #[getter]
    fn unit_price<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::optional(py, self.unit_price.as_ref())
    }
    /// Markup percentage, as written in the bid.
    #[getter]
    fn markup_percent<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::optional(py, self.markup_percent.as_ref())
    }
    /// Computed contribution to the bid total.
    #[getter]
    fn contribution<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::optional(py, self.contribution.as_ref())
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        value::repr(slf)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        value::reduce(slf)
    }
}

impl Value for Offer {
    fn fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let fields = PyDict::new(py);
        fields.set_item("not_offered", self.not_offered)?;
        fields.set_item("quantity", self.quantity(py)?)?;
        fields.set_item("unit_price", self.unit_price(py)?)?;
        fields.set_item("markup_percent", self.markup_percent(py)?)?;
        fields.set_item("contribution", self.contribution(py)?)?;
        Ok(fields)
    }
}

impl From<&gaeb::Offer> for Offer {
    fn from(offer: &gaeb::Offer) -> Self {
        Self {
            not_offered: offer.not_offered,
            quantity: offer.quantity.as_ref().map(Amount::lexical),
            unit_price: offer.unit_price.as_ref().map(Amount::lexical),
            markup_percent: offer.markup_percent.as_ref().map(Amount::lexical),
            contribution: offer.contribution.as_ref().map(Amount::plain),
        }
    }
}

impl Offer {
    /// The core offer, or `None` if an amount exceeds the core's length limit.
    fn core(&self) -> Option<gaeb::Offer> {
        // `None` outside means too long; `None` inside means absent.
        let decimal = |amount: &Option<Amount>| match amount {
            Some(amount) => amount.decimal().map(Some),
            None => Some(None),
        };
        let mut core = gaeb::Offer::default();
        core.not_offered = self.not_offered;
        core.quantity = decimal(&self.quantity)?;
        core.unit_price = decimal(&self.unit_price)?;
        core.markup_percent = decimal(&self.markup_percent)?;
        core.contribution = decimal(&self.contribution)?.map(|d| d.number().clone());
        Some(core)
    }
}

/// One row of the price table that ``Award.compare_bids`` returns.
///
/// ``offers`` holds one Offer per compared bid, in the order given. An
/// immutable value: compares equal by content (decimals by spelling), hashes,
/// and pickles.
#[pyclass(eq, hash, frozen, module = "bimrails_gaeb._core")]
pub(super) struct BidRow {
    row: gaeb::BidRow,
    offers: Vec<Offer>,
    categories: Cache,
    tuple: Cache,
}

impl PartialEq for BidRow {
    fn eq(&self, other: &Self) -> bool {
        self.row.number == other.row.number && self.offers == other.offers
    }
}

impl Eq for BidRow {}

impl std::hash::Hash for BidRow {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.row.number.hash(state);
        self.offers.hash(state);
    }
}

impl From<gaeb::BidRow> for BidRow {
    fn from(row: gaeb::BidRow) -> Self {
        Self {
            offers: row.offers.iter().map(Offer::from).collect(),
            row,
            categories: Cache::default(),
            tuple: Cache::default(),
        }
    }
}

/// Count, minimum, maximum and mean of the offered unit prices of a row.
///
/// An immutable value: compares equal by content (decimals by spelling),
/// hashes, and pickles.
#[pyclass(eq, hash, frozen, module = "bimrails_gaeb._core")]
#[derive(PartialEq, Eq, Hash)]
pub(super) struct BidStatistics {
    count: usize,
    minimum: Amount,
    maximum: Amount,
    mean: Amount,
}

#[pymethods]
impl BidStatistics {
    #[new]
    #[pyo3(signature = (*, count, minimum, maximum, mean))]
    fn new(
        count: usize,
        minimum: &Bound<'_, PyAny>,
        maximum: &Bound<'_, PyAny>,
        mean: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        Ok(Self {
            count,
            minimum: Amount::extract(minimum, "minimum")?,
            maximum: Amount::extract(maximum, "maximum")?,
            mean: Amount::extract(mean, "mean")?,
        })
    }

    /// Number of offered unit prices.
    #[getter]
    fn count(&self) -> usize {
        self.count
    }
    /// Lowest unit price.
    #[getter]
    fn minimum<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.minimum.to_object(py)
    }
    /// Highest unit price.
    #[getter]
    fn maximum<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.maximum.to_object(py)
    }
    /// Mean unit price.
    #[getter]
    fn mean<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.mean.to_object(py)
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        value::repr(slf)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        value::reduce(slf)
    }
}

impl Value for BidStatistics {
    fn fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let fields = PyDict::new(py);
        fields.set_item("count", self.count)?;
        fields.set_item("minimum", self.minimum(py)?)?;
        fields.set_item("maximum", self.maximum(py)?)?;
        fields.set_item("mean", self.mean(py)?)?;
        Ok(fields)
    }
}

#[pymethods]
impl BidRow {
    #[new]
    #[pyo3(
        signature = (*, categories, item, index=None, offers=Vec::new()),
        text_signature = "(*, categories, item, index=None, offers=())"
    )]
    fn new(
        categories: Vec<String>,
        item: String,
        index: Option<String>,
        offers: Vec<Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let offers = offers
            .into_iter()
            .enumerate()
            .map(|(n, offer)| value::instance::<Offer>(&offer, &format!("offers[{n}]")).cloned())
            .collect::<PyResult<Vec<_>>>()?;
        let mut row = gaeb::BidRow::default();
        row.number.categories = categories;
        row.number.item = item;
        row.number.index = index;
        row.offers = offers
            .iter()
            .enumerate()
            .map(|(n, offer)| {
                offer.core().ok_or_else(|| {
                    PyValueError::new_err(format!("offers[{n}] has an amount that is too long"))
                })
            })
            .collect::<PyResult<_>>()?;
        Ok(Self {
            row,
            offers,
            categories: Cache::default(),
            tuple: Cache::default(),
        })
    }

    /// Statistics of the offered unit prices, or None without any.
    fn statistics(&self, py: Python<'_>) -> Option<BidStatistics> {
        py.detach(|| self.row.statistics())
            .map(|stats| BidStatistics {
                count: stats.count,
                minimum: Amount::plain(&stats.minimum),
                maximum: Amount::plain(&stats.maximum),
                mean: Amount::plain(&stats.mean),
            })
    }

    /// Category numbers of the position, outermost first, as a tuple.
    #[getter]
    fn categories<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        self.categories.get(py, || {
            PyTuple::new(py, &self.row.number.categories).map(Bound::unbind)
        })
    }
    /// Item number within its category.
    #[getter]
    fn item(&self) -> &str {
        &self.row.number.item
    }
    /// Item index, if any.
    #[getter]
    fn index(&self) -> Option<&str> {
        self.row.number.index.as_deref()
    }
    /// One Offer per compared bid, in the order given.
    #[getter]
    fn offers<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        self.tuple.get(py, || {
            PyTuple::new(py, self.offers.iter().cloned()).map(Bound::unbind)
        })
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        value::repr(slf)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        value::reduce(slf)
    }
}

impl Value for BidRow {
    fn fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let fields = PyDict::new(py);
        fields.set_item("categories", self.categories(py)?)?;
        fields.set_item("item", self.item())?;
        fields.set_item("index", self.index())?;
        fields.set_item("offers", self.offers(py)?)?;
        Ok(fields)
    }
}

/// Sum contributions before category discounts, bill discounts and taxes.
///
/// ``rows`` comes from ``Award.compare_bids``; ``column`` selects the bid and
/// ``categories`` restricts the sum to positions below those category
/// numbers. Returns None if nothing contributes.
#[pyfunction]
pub(super) fn bid_subtotal(
    py: Python<'_>,
    rows: Vec<Py<BidRow>>,
    column: usize,
    categories: Vec<String>,
) -> PyResult<Option<Py<PyAny>>> {
    let amount = py.detach(move || {
        gaeb::bid_subtotal(rows.iter().map(|row| &row.get().row), column, &categories)
    });
    Ok(value::optional(py, amount.as_ref().map(Amount::plain).as_ref())?.map(Bound::unbind))
}

pub(super) fn check(
    py: Python<'_>,
    request: &super::models::Award,
    bid: &Document,
) -> PyResult<Vec<Diagnostic>> {
    py.detach(|| request.view()?.check_bid(&bid.0).map(|v| diagnostics(&v)))
        .map_err(crate::failure)
}

pub(super) fn compare(
    py: Python<'_>,
    request: &super::models::Award,
    bids: Vec<Py<Document>>,
) -> PyResult<Vec<BidRow>> {
    let rows = py
        .detach(move || {
            let documents: Vec<_> = bids.iter().map(|bid| &bid.get().0).collect();
            request.view()?.compare_bids(&documents)
        })
        .map_err(crate::failure)?;
    Ok(rows.into_iter().map(BidRow::from).collect())
}
