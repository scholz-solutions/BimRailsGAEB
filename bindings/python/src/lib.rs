//! `CPython` bindings. Domain operations run without the GIL.
#![expect(
    clippy::doc_markdown,
    reason = "PyO3 turns doc comments into Python docstrings, written as reST"
)]
mod award;
mod bids;
mod conversion;
mod costs;
mod editor;
mod invoice;
mod measurements;
mod models;
mod order;
mod pricing;
mod rules;
mod takeoffs;
mod value;
use bimrails_gaeb as gaeb;
use pyo3::{
    exceptions::PyValueError,
    prelude::*,
    sync::PyOnceLock,
    types::{PyBytes, PyDict, PyMapping, PyTuple},
};
use std::path::PathBuf;
use value::{Amount, Value};

pyo3::create_exception!(
    bimrails_gaeb._core,
    GaebError,
    PyValueError,
    "A GAEB diagnostic that stopped an operation.\n\n\
     Attributes mirror Diagnostic: code, message, severity, rule_source, path,\n\
     oz, line\n\
     and column. GaebError subclasses ValueError, so `except ValueError` also\n\
     catches it."
);

fn failure(error: gaeb::Error) -> PyErr {
    let issue = error.diagnostic;
    let error = GaebError::new_err(issue.to_string());
    let result: PyResult<()> = Python::attach(|py| {
        let value = error.value(py);
        value.setattr("code", issue.code)?;
        value.setattr("message", issue.message)?;
        value.setattr("severity", issue.severity.as_str())?;
        value.setattr("rule_source", issue.rule_source)?;
        value.setattr("path", issue.path)?;
        value.setattr("oz", issue.oz)?;
        value.setattr("line", issue.line.map(u32::from))?;
        value.setattr("column", issue.column.map(u32::from))
    });
    result.err().unwrap_or(error)
}

/// A supported GAEB DA XML identity: version, exchange phase, namespace and
/// document family.
///
/// ``Profile(version='3.3', phase='83')`` looks up the registered profile and
/// raises GaebError (code ``gaeb.unsupported``) for an unknown combination.
/// Profiles are immutable values: they compare equal by content, hash, and
/// pickle.
#[pyclass(eq, hash, frozen, module = "bimrails_gaeb._core", get_all)]
#[derive(PartialEq, Eq, Hash)]
struct Profile {
    /// DA XML version, such as ``'3.3'``.
    version: &'static str,
    /// Exchange phase without the X prefix, such as ``'86ZR'``.
    phase: &'static str,
    /// Exact namespace URI of the entry schema.
    namespace: &'static str,
    /// Direct child of the GAEB root: Award, Invoice, Order, QtyDeterm or
    /// ElementalCosting.
    family: &'static str,
}

impl From<&gaeb::Profile> for Profile {
    fn from(p: &gaeb::Profile) -> Self {
        Self {
            version: p.version.as_str(),
            phase: p.phase.as_str(),
            namespace: p.namespace,
            family: p.family.as_str(),
        }
    }
}

#[pymethods]
impl Profile {
    #[new]
    #[pyo3(signature = (*, version, phase))]
    fn new(version: &str, phase: &str) -> PyResult<Self> {
        let version = version.parse().map_err(failure)?;
        let phase = phase.parse().map_err(failure)?;
        gaeb::Profile::find(version, phase)
            .map(|p| Self::from(&p))
            .ok_or_else(|| {
                failure(
                    gaeb::Diagnostic::unlocated(
                        "gaeb.unsupported",
                        format!("no profile for DA XML {version} phase {phase}"),
                    )
                    .into(),
                )
            })
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        value::repr(slf)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        value::reduce(slf)
    }
}

impl Value for Profile {
    fn fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let fields = PyDict::new(py);
        fields.set_item("version", self.version)?;
        fields.set_item("phase", self.phase)?;
        Ok(fields)
    }
}

/// A finding or failure, located in the document where a location exists.
///
/// ``path`` names the element, such as
/// ``/GAEB/Award/BoQ/BoQBody/Itemlist/Item[3]/Qty``, and ``oz`` the position
/// number inside a bill. Only a file that is not well-formed XML has no
/// elements; its single diagnostic has the parser's one-based ``line`` and
/// ``column`` instead. Diagnostics are immutable values: they compare equal by
/// content, hash, and pickle.
#[pyclass(eq, hash, frozen, module = "bimrails_gaeb._core", get_all)]
#[derive(PartialEq, Eq, Hash)]
struct Diagnostic {
    /// Stable check identifier or XSD constraint.
    code: String,
    /// Human-readable description.
    message: String,
    /// ``"error"`` for a violation of the XSD or of a mandatory rule,
    /// ``"hint"`` for a departure from a recommendation or a tolerated case.
    severity: &'static str,
    /// GAEB or BVBS reference for a registered business rule.
    rule_source: Option<String>,
    /// The element the finding is about.
    path: Option<String>,
    /// The position number of the enclosing bill position.
    oz: Option<String>,
    /// One-based line of a syntax error in a file that is not well-formed XML.
    line: Option<u32>,
    /// One-based column of that syntax error.
    column: Option<u32>,
}

impl From<&gaeb::Diagnostic> for Diagnostic {
    fn from(d: &gaeb::Diagnostic) -> Self {
        Self {
            code: d.code.to_owned(),
            message: d.message.clone(),
            severity: d.severity.as_str(),
            rule_source: d.rule_source.map(str::to_owned),
            path: d.path.clone(),
            oz: d.oz.clone(),
            line: d.line.map(u32::from),
            column: d.column.map(u32::from),
        }
    }
}

#[pymethods]
impl Diagnostic {
    #[new]
    #[expect(clippy::too_many_arguments, reason = "one keyword per field")]
    #[pyo3(signature = (*, code, message, severity="error", rule_source=None, path=None, oz=None, line=None, column=None))]
    fn new(
        code: String,
        message: String,
        severity: &str,
        rule_source: Option<String>,
        path: Option<String>,
        oz: Option<String>,
        line: Option<u32>,
        column: Option<u32>,
    ) -> PyResult<Self> {
        let severity = match severity {
            "error" => "error",
            "hint" => "hint",
            _ => {
                return Err(PyValueError::new_err("severity must be 'error' or 'hint'"));
            }
        };
        Ok(Self {
            code,
            message,
            severity,
            rule_source,
            path,
            oz,
            line,
            column,
        })
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        value::repr(slf)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        value::reduce(slf)
    }
}

impl Value for Diagnostic {
    fn fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let fields = PyDict::new(py);
        fields.set_item("code", &self.code)?;
        fields.set_item("message", &self.message)?;
        fields.set_item("severity", self.severity)?;
        fields.set_item("rule_source", &self.rule_source)?;
        fields.set_item("path", &self.path)?;
        fields.set_item("oz", &self.oz)?;
        fields.set_item("line", self.line)?;
        fields.set_item("column", self.column)?;
        Ok(fields)
    }
}

/// Convert core diagnostics to a list for a method result.
fn diagnostics(issues: &[gaeb::Diagnostic]) -> Vec<Diagnostic> {
    issues.iter().map(Into::into).collect()
}

/// A decimal occurrence paired with its unmodified character data.
///
/// ``value`` converts ``lexical`` to ``decimal.Decimal`` on each access.
/// Fields are immutable values: they compare equal by content, hash, and
/// pickle. The constructor raises ValueError if ``lexical`` is not an
/// ``xs:decimal``.
#[pyclass(eq, hash, frozen, module = "bimrails_gaeb._core", get_all)]
#[derive(PartialEq, Eq, Hash)]
struct Field {
    /// Local name of the GAEB element.
    name: String,
    /// Byte offset of the element in the document.
    offset: usize,
    /// The character data as written, including whitespace.
    lexical: String,
}

#[pymethods]
impl Field {
    #[new]
    #[pyo3(signature = (*, name, offset, lexical))]
    fn new(name: String, offset: usize, lexical: String) -> PyResult<Self> {
        if gaeb::Decimal::parse(&lexical).is_none() {
            return Err(PyValueError::new_err(format!(
                "lexical must be an xs:decimal of at most {} characters, not {lexical:?}",
                gaeb::Decimal::MAX_LENGTH
            )));
        }
        Ok(Self {
            name,
            offset,
            lexical,
        })
    }

    /// The value as ``decimal.Decimal``.
    // Decimal construction requires the GIL. Do it only for the requested field.
    #[getter]
    fn value<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        value::decimal(py)?.call1((self.lexical.as_str(),))
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        value::repr(slf)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        value::reduce(slf)
    }
}

impl Value for Field {
    fn fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let fields = PyDict::new(py);
        fields.set_item("name", &self.name)?;
        fields.set_item("offset", self.offset)?;
        fields.set_item("lexical", &self.lexical)?;
        Ok(fields)
    }
}

/// Net and gross amount of one bill. Amounts are ``decimal.Decimal`` or None.
///
/// An immutable value: compares equal by content (decimals by spelling),
/// hashes, and pickles.
#[pyclass(eq, hash, frozen, module = "bimrails_gaeb._core")]
#[derive(PartialEq, Eq, Hash)]
struct BillTotal {
    id: String,
    net: Option<Amount>,
    gross: Option<Amount>,
}

#[pymethods]
impl BillTotal {
    #[new]
    #[pyo3(signature = (*, id, net=None, gross=None))]
    fn new(
        id: String,
        net: Option<&Bound<'_, PyAny>>,
        gross: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            id,
            net: net.map(|v| Amount::extract(v, "net")).transpose()?,
            gross: gross.map(|v| Amount::extract(v, "gross")).transpose()?,
        })
    }

    /// Bill ID.
    #[getter]
    fn id(&self) -> &str {
        &self.id
    }

    /// Net amount.
    #[getter]
    fn net<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::optional(py, self.net.as_ref())
    }

    /// Gross amount.
    #[getter]
    fn gross<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::optional(py, self.gross.as_ref())
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        value::repr(slf)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        value::reduce(slf)
    }
}

impl Value for BillTotal {
    fn fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let fields = PyDict::new(py);
        fields.set_item("id", &self.id)?;
        fields.set_item("net", self.net(py)?)?;
        fields.set_item("gross", self.gross(py)?)?;
        Ok(fields)
    }
}

/// One cost approach of an item (GAEB tgCostApproach).
///
/// Quantities and values keep the document's spelling; ``unit_cost`` is
/// computed. An immutable value: compares equal by content (decimals by
/// spelling), hashes, and pickles.
#[pyclass(eq, hash, frozen, module = "bimrails_gaeb._core")]
#[derive(PartialEq, Eq, Hash)]
struct CostApproach {
    item_id: String,
    key: String,
    unit: String,
    quantity: Option<Amount>,
    performance: Option<Amount>,
    value: Option<Amount>,
    unit_cost: Option<Amount>,
}

#[pymethods]
impl CostApproach {
    #[new]
    #[pyo3(signature = (*, item_id, key, unit, quantity=None, performance=None, value=None, unit_cost=None))]
    #[expect(clippy::too_many_arguments, reason = "one keyword per field")]
    fn new(
        item_id: String,
        key: String,
        unit: String,
        quantity: Option<&Bound<'_, PyAny>>,
        performance: Option<&Bound<'_, PyAny>>,
        value: Option<&Bound<'_, PyAny>>,
        unit_cost: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let amount = |v: Option<&Bound<'_, PyAny>>, name| v.map(|v| Amount::extract(v, name));
        Ok(Self {
            item_id,
            key,
            unit,
            quantity: amount(quantity, "quantity").transpose()?,
            performance: amount(performance, "performance").transpose()?,
            value: amount(value, "value").transpose()?,
            unit_cost: amount(unit_cost, "unit_cost").transpose()?,
        })
    }

    /// Item ID.
    #[getter]
    fn item_id(&self) -> &str {
        &self.item_id
    }
    /// Cost element key.
    #[getter]
    fn key(&self) -> &str {
        &self.key
    }
    /// Unit of the quantity.
    #[getter]
    fn unit(&self) -> &str {
        &self.unit
    }
    /// Quantity, as written.
    #[getter]
    fn quantity<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::optional(py, self.quantity.as_ref())
    }
    /// Performance factor, as written.
    #[getter]
    fn performance<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::optional(py, self.performance.as_ref())
    }
    /// Value, as written.
    #[getter]
    fn value<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::optional(py, self.value.as_ref())
    }
    /// Computed cost per unit.
    #[getter]
    fn unit_cost<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::optional(py, self.unit_cost.as_ref())
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        value::repr(slf)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        value::reduce(slf)
    }
}

impl Value for CostApproach {
    fn fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let fields = PyDict::new(py);
        fields.set_item("item_id", &self.item_id)?;
        fields.set_item("key", &self.key)?;
        fields.set_item("unit", &self.unit)?;
        fields.set_item("quantity", self.quantity(py)?)?;
        fields.set_item("performance", self.performance(py)?)?;
        fields.set_item("value", self.value(py)?)?;
        fields.set_item("unit_cost", self.unit_cost(py)?)?;
        Ok(fields)
    }
}

/// Item totals of two documents side by side, matched by position number.
///
/// An immutable value: compares equal by content (decimals by spelling),
/// hashes, and pickles.
#[pyclass(eq, hash, frozen, module = "bimrails_gaeb._core")]
#[derive(PartialEq, Eq, Hash)]
struct Reconciliation {
    categories: Vec<String>,
    item: String,
    index: Option<String>,
    left: Option<Amount>,
    right: Option<Amount>,
    difference: Option<Amount>,
    cache: value::Cache,
}

#[pymethods]
impl Reconciliation {
    #[new]
    #[pyo3(signature = (*, categories, item, index=None, left=None, right=None, difference=None))]
    fn new(
        categories: Vec<String>,
        item: String,
        index: Option<String>,
        left: Option<&Bound<'_, PyAny>>,
        right: Option<&Bound<'_, PyAny>>,
        difference: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let amount = |v: Option<&Bound<'_, PyAny>>, name| v.map(|v| Amount::extract(v, name));
        Ok(Self {
            categories,
            item,
            index,
            left: amount(left, "left").transpose()?,
            right: amount(right, "right").transpose()?,
            difference: amount(difference, "difference").transpose()?,
            cache: value::Cache::default(),
        })
    }

    /// Category numbers of the position, outermost first, as a tuple.
    #[getter]
    fn categories<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        self.cache
            .get(py, || PyTuple::new(py, &self.categories).map(Bound::unbind))
    }
    /// Item number within its category.
    #[getter]
    fn item(&self) -> &str {
        &self.item
    }
    /// Item index, if any.
    #[getter]
    fn index(&self) -> Option<&str> {
        self.index.as_deref()
    }
    /// Total in this document.
    #[getter]
    fn left<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::optional(py, self.left.as_ref())
    }
    /// Total in the other document.
    #[getter]
    fn right<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::optional(py, self.right.as_ref())
    }
    /// ``right - left`` where both exist.
    #[getter]
    fn difference<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        value::optional(py, self.difference.as_ref())
    }

    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        value::repr(slf)
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        value::reduce(slf)
    }
}

impl Value for Reconciliation {
    fn fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let fields = PyDict::new(py);
        fields.set_item("categories", &self.categories)?;
        fields.set_item("item", &self.item)?;
        fields.set_item("index", &self.index)?;
        fields.set_item("left", self.left(py)?)?;
        fields.set_item("right", self.right(py)?)?;
        fields.set_item("difference", self.difference(py)?)?;
        Ok(fields)
    }
}

/// Results derived from a document, built once on first access.
struct Derived {
    model: PyOnceLock<Py<PyAny>>,
    diagnostics: PyOnceLock<Py<PyTuple>>,
    decimals: PyOnceLock<Py<PyTuple>>,
    warnings: PyOnceLock<Py<PyTuple>>,
}

impl Default for Derived {
    fn default() -> Self {
        Self {
            model: PyOnceLock::new(),
            diagnostics: PyOnceLock::new(),
            decimals: PyOnceLock::new(),
            warnings: PyOnceLock::new(),
        }
    }
}

/// An immutable GAEB DA XML document.
///
/// ``Document(data)`` accepts ``bytes`` or any other bytes-like object
/// (``bytearray``, ``memoryview``) and never raises for malformed content:
/// parsing and identity problems appear in ``diagnostics``. Operations that
/// need a valid document raise GaebError.
///
/// ``model()``, ``diagnostics`` and ``decimals`` are computed on first use and
/// then return the same objects. Documents pickle as their bytes. They have
/// no value equality; compare ``to_bytes()`` or use ``differences()``.
#[pyclass(frozen, module = "bimrails_gaeb._core")]
struct Document(gaeb::Document, Derived);

fn wrap_amounts(
    py: Python<'_>,
    result: Result<Vec<gaeb::ItemAmount>, gaeb::Error>,
) -> PyResult<Vec<(String, Option<Py<PyAny>>)>> {
    let amounts = result.map_err(failure)?;
    amounts
        .into_iter()
        .map(|item| {
            let total = value::optional(py, item.total.as_ref().map(Amount::plain).as_ref())?;
            Ok((item.id, total.map(Bound::unbind)))
        })
        .collect()
}

#[expect(
    clippy::too_many_arguments,
    reason = "shared X84/X85 Python bid fields"
)]
fn bid_data(
    bidder: Option<&bids::Bidder>,
    prices: Option<&Bound<'_, PyMapping>>,
    quantities: Option<&Bound<'_, PyMapping>>,
    markups: Option<&Bound<'_, PyMapping>>,
    complements: Option<&Bound<'_, PyMapping>>,
    components: Option<&Bound<'_, PyMapping>>,
    vat: Option<&Bound<'_, PyAny>>,
    sustainability: Option<&Bound<'_, PyMapping>>,
    comments: Option<&Bound<'_, PyMapping>>,
    discounts: Option<&Bound<'_, PyMapping>>,
    section_discounts: Option<&Bound<'_, PyMapping>>,
    section_amounts: Option<&Bound<'_, PyMapping>>,
    not_offered: Option<Vec<String>>,
    subitems: Option<&Bound<'_, PyMapping>>,
    sub_complements: Option<&Bound<'_, PyMapping>>,
) -> PyResult<gaeb::BidData> {
    let mut input = gaeb::BidData::default();
    input.not_offered = not_offered.into_iter().flatten().collect();
    input.bidder = bidder.map(Into::into);
    input.prices = pricing::amounts(prices, "prices")?;
    input.quantities = pricing::amounts(quantities, "quantities")?;
    input.markups = pricing::amounts(markups, "markups")?;
    input.complements = value::per_item(complements, "complements", value::element)?;
    input.components = pricing::components(components)?;
    input.subitems = pricing::subitems(subitems)?;
    input.sub_complements = pricing::sub_complements(sub_complements)?;
    input.sustainability = pricing::indicators(sustainability)?;
    input.comments = pricing::comments(comments)?;
    input.discounts = pricing::amounts(discounts, "discounts")?;
    input.section_discounts = pricing::amounts(section_discounts, "section_discounts")?;
    input.section_amounts = pricing::amounts(section_amounts, "section_amounts")?;
    input.vat = vat
        .map(|rate| value::from_decimal(rate, "vat"))
        .transpose()?;
    Ok(input)
}

#[pymethods]
impl Document {
    #[new]
    fn new(data: &Bound<'_, PyAny>) -> PyResult<Self> {
        value::with_bytes(data, "data", gaeb::Document::read)
            .map(|core| Self(core, Derived::default()))
    }

    /// Return the document as Canonical XML 2.0, written from its model.
    ///
    /// A well-formed file that is not a GAEB document is written as
    /// Canonical XML 2.0 as well.
    ///
    /// Raises GaebError (``xml.syntax``, ``xml.encoding`` or ``xml.depth``)
    /// if the input is not well-formed XML: there is no document to write.
    /// ``as_bytes()`` returns the input.
    fn to_bytes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyBytes>> {
        let bytes = self.0.to_bytes().map_err(failure)?;
        Ok(PyBytes::new(py, &bytes))
    }

    /// Return the bytes the document was read from.
    fn as_bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, self.0.as_bytes())
    }

    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        let py = slf.py();
        (slf.get_type(), (slf.get().as_bytes(py),)).into_pyobject(py)
    }

    /// Derive the follow-up document of exchange ``phase`` (such as ``'84'``).
    ///
    /// ``date`` is the issue date (``YYYY-MM-DD``) and ``program`` the name
    /// written as the creating program. Content the target phase cannot carry
    /// is listed in ``Derivation.losses``.
    ///
    /// Raises GaebError if the phase, date or document is unsupported or
    /// invalid.
    #[pyo3(signature=(phase, date, program, *, boq_id=None))]
    fn derive(
        &self,
        py: Python<'_>,
        phase: &str,
        date: &str,
        program: &str,
        boq_id: Option<&str>,
    ) -> PyResult<conversion::Derivation> {
        let result = py
            .detach(|| {
                self.0.derive(
                    phase.parse()?,
                    &gaeb::IssueData::try_new(date, program, boq_id)?,
                )
            })
            .map_err(failure)?;
        conversion::derive(py, result)
    }

    /// Convert to DA XML ``version`` (such as ``'3.2'``) with its current release.
    ///
    /// Raises GaebError for an unsupported version or an invalid document.
    fn convert(&self, py: Python<'_>, version: &str) -> PyResult<conversion::Conversion> {
        conversion::wrap(py, py.detach(|| self.0.convert(version.parse()?)))
    }

    /// Convert to DA XML ``version`` and a specific schema ``release`` date.
    ///
    /// Raises GaebError for an unsupported version or release, or an invalid
    /// document.
    fn convert_release(
        &self,
        py: Python<'_>,
        version: &str,
        release: &str,
    ) -> PyResult<conversion::Conversion> {
        conversion::wrap(
            py,
            py.detach(|| self.0.convert_release(version.parse()?, release)),
        )
    }

    /// DA XML version, such as ``'3.3'``.
    ///
    /// Raises GaebError if the document has no unambiguous identity.
    #[getter]
    fn version(&self) -> PyResult<&'static str> {
        Ok(self.profile()?.version.as_str())
    }
    /// Exchange phase without the X prefix, such as ``'83'``.
    ///
    /// Raises GaebError if the document has no unambiguous identity.
    #[getter]
    fn phase(&self) -> PyResult<&'static str> {
        Ok(self.profile()?.phase.as_str())
    }
    /// Namespace URI of the document's entry schema.
    ///
    /// Raises GaebError if the document has no unambiguous identity.
    #[getter]
    fn namespace(&self) -> PyResult<&'static str> {
        Ok(self.profile()?.namespace)
    }

    /// The typed business model of the document's family.
    ///
    /// Built on the first call; later calls return the same object.
    ///
    /// Raises GaebError if the document cannot be read as its family.
    fn model(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        self.1
            .model
            .get_or_try_init(py, || models::wrap(py, &self.0))
            .map(|model| model.clone_ref(py))
    }

    /// Document family: Award, Invoice, Order, QtyDeterm or ElementalCosting.
    ///
    /// Raises GaebError if the document has no unambiguous identity.
    #[getter]
    fn family(&self) -> PyResult<&'static str> {
        Ok(self.profile()?.family.as_str())
    }

    /// Parsing and identity errors, as a tuple built on first access.
    ///
    /// Empty for a well-formed document with an unambiguous identity. Use
    /// ``Schema.validate`` for XSD errors.
    #[getter]
    fn diagnostics<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        self.1
            .diagnostics
            .get_or_try_init(py, || {
                PyTuple::new(py, diagnostics(self.0.diagnostics())).map(Bound::unbind)
            })
            .map(|tuple| tuple.bind(py).clone())
    }

    /// The parts of the file that do not fit its XSD, as a tuple.
    ///
    /// Each part is kept as written and comes out unchanged when the document
    /// is written in the same XSD; it cannot be edited.
    #[getter]
    fn warnings<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        self.1
            .warnings
            .get_or_try_init(py, || {
                PyTuple::new(py, diagnostics(self.0.warnings())).map(Bound::unbind)
            })
            .map(|tuple| tuple.bind(py).clone())
    }

    /// Re-issue the document with a new ``date`` and ``program``, validated
    /// against ``schema``.
    ///
    /// Raises GaebError if the date is invalid or the result fails validation.
    #[pyo3(signature = (schema, *, date, program))]
    fn reissue(
        &self,
        py: Python<'_>,
        schema: &Schema,
        date: &str,
        program: &str,
    ) -> PyResult<Self> {
        schema.edit(py, |s| self.0.reissue(s, date, program))
    }

    /// List the content differences to ``other``, by element path.
    ///
    /// Raises GaebError if either document cannot be read.
    fn differences(
        &self,
        py: Python<'_>,
        other: &Document,
    ) -> PyResult<Vec<conversion::Difference>> {
        py.detach(|| {
            self.0
                .differences(&other.0)
                .map(|rows| rows.into_iter().map(Into::into).collect())
        })
        .map_err(failure)
    }

    /// Apply registered rules for the document's version and phase.
    ///
    /// Returns the findings; raises GaebError if the document cannot be read.
    fn check_rules(&self, py: Python<'_>) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| self.0.check_rules().map(|issues| diagnostics(&issues)))
            .map_err(failure)
    }

    /// Every decimal of the document in source order, as a tuple built on
    /// first access.
    #[getter]
    fn decimals<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        self.1
            .decimals
            .get_or_try_init(py, || {
                let fields: Vec<Field> = py.detach(|| {
                    self.0
                        .decimals()
                        .iter()
                        .map(|field| Field {
                            name: field.name.to_owned(),
                            offset: field.offset,
                            lexical: field.number.lexical().to_owned(),
                        })
                        .collect()
                });
                PyTuple::new(py, fields).map(Bound::unbind)
            })
            .map(|tuple| tuple.bind(py).clone())
    }
}
impl Document {
    fn from_core(core: gaeb::Document) -> Self {
        Self(core, Derived::default())
    }

    fn profile(&self) -> PyResult<gaeb::Profile> {
        self.0.identity().map_err(failure)
    }
}

/// A reusable validator compiled from a trusted local XSD 1.0 schema.
///
/// ``Schema(path)`` raises OSError if the file cannot be read or compiled:
/// FileNotFoundError for a missing file, PermissionError for an unreadable
/// one, and OSError for a schema libxml2 rejects.
///
/// Validation runs on a thread of the process that compiled the schema. A
/// child process created by ``os.fork()`` (the default start method of
/// ``multiprocessing`` on Linux before Python 3.14) inherits the schema but
/// not that thread: using it there raises GaebError with code
/// ``xsd.forked`` instead of waiting forever. Compile a new Schema in the
/// child, or use the ``spawn`` or ``forkserver`` start method.
#[pyclass(frozen, module = "bimrails_gaeb._core")]
struct Schema(gaeb::Schema);

impl Schema {
    fn apply<T: Send>(
        &self,
        py: Python<'_>,
        operation: impl FnOnce(&gaeb::Schema) -> Result<T, gaeb::Error> + Send,
    ) -> PyResult<T> {
        self.0.available().map_err(failure)?;
        py.detach(|| operation(&self.0)).map_err(failure)
    }

    fn edit(
        &self,
        py: Python<'_>,
        operation: impl FnOnce(&gaeb::Schema) -> Result<gaeb::Document, gaeb::Error> + Send,
    ) -> PyResult<Document> {
        self.apply(py, operation).map(Document::from_core)
    }
}

#[pymethods]
impl Schema {
    #[new]
    fn new(py: Python<'_>, path: PathBuf) -> PyResult<Self> {
        Ok(Self(py.detach(|| gaeb::Schema::compile(path))?))
    }

    /// Return the XSD violations, separately from identity diagnostics.
    ///
    /// An empty list means the document is valid. Raises GaebError (code
    /// ``xsd.forked``) in a process forked after the schema was compiled.
    fn validate(&self, py: Python<'_>, document: &Document) -> PyResult<Vec<Diagnostic>> {
        self.apply(py, |schema| Ok(diagnostics(&schema.validate(&document.0))))
    }
}

/// Python bindings for bimrails-gaeb: lossless GAEB DA XML 3.1–3.4 documents.
///
/// Read a document with ``Document(data)``, inspect ``document.model()``, and
/// derive, convert or edit it. Amounts cross the boundary exactly as
/// ``decimal.Decimal``, never as float. Document operations release the GIL.
///
/// Exceptions:
///
/// - GaebError (a ValueError subclass) for everything the GAEB core rejects:
///   unsupported versions or phases, invalid dates, documents that cannot be
///   read, failed checks. ``code``, ``message``, ``rule_source``, ``line``
///   and ``column`` describe the cause.
/// - OSError subclasses for files: ``Schema(path)`` raises
///   FileNotFoundError, PermissionError or OSError.
/// - TypeError for an argument of the wrong type and ValueError for an
///   unusable argument value (a non-finite decimal, a decimal longer than
///   1024 characters in plain notation, two keys that convert to the same
///   key). The message names the argument, and for a container the entry.
/// - ReferenceError from an ``Element`` whose element was deleted.
///
/// Mappings, sequences and bytes-like objects are accepted wherever the
/// stubs say ``Mapping``, ``Sequence`` or ``Buffer``. Value classes (Profile,
/// Diagnostic, Field, Bidder, Line, Loss, Difference and the amount records)
/// are immutable, compare and hash by content, and pickle; their ``repr``
/// evaluates to an equal object given ``from decimal import Decimal``.
#[pymodule(gil_used = true)]
mod _core {
    #[pymodule_export]
    use super::bids::{BidRow, BidStatistics, Bidder, Offer, bid_subtotal};
    #[pymodule_export]
    use super::conversion::{Conversion, Derivation, Difference, Loss};
    #[pymodule_export]
    use super::editor::{BillEdit, BillEntry, Editor, Element};
    #[pymodule_export]
    use super::measurements::{Measurement, Takeoff};
    #[pymodule_export]
    use super::models::{Award, ElementalCosting, Invoice, Line, Order, QtyDeterm};
    #[pymodule_export]
    use super::pricing::{CallOffLine, Indicator, LineAmounts, OrderPrice, SubBid, line_amounts};
    #[pymodule_export]
    use super::rules::{BusinessRule, business_rules};
    #[pymodule_export]
    use super::{
        BillTotal, CostApproach, Diagnostic, Document, Field, GaebError, Profile, Reconciliation,
        Schema,
    };
    use pyo3::prelude::*;

    /// Return every supported profile.
    #[pyfunction]
    fn profiles() -> Vec<Profile> {
        bimrails_gaeb::profiles().iter().map(Into::into).collect()
    }

    /// Return the version of the underlying Rust crate.
    #[pyfunction]
    fn version() -> &'static str {
        bimrails_gaeb::version()
    }
}

fn wrap_reconciliation(rows: Vec<gaeb::Reconciliation>) -> Vec<Reconciliation> {
    rows.into_iter()
        .map(|row| Reconciliation {
            categories: row.number.categories,
            item: row.number.item,
            index: row.number.index,
            left: row.left.as_ref().map(Amount::plain),
            right: row.right.as_ref().map(Amount::plain),
            difference: row.difference.as_ref().map(Amount::plain),
            cache: value::Cache::default(),
        })
        .collect()
}
