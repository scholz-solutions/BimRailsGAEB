//! `CPython` bindings. Domain operations run without the GIL.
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
mod takeoffs;
use bimrails_gaeb as gaeb;
use pyo3::{
    exceptions::PyValueError,
    prelude::*,
    types::{PyBytes, PyDict, PyList},
};
use std::path::PathBuf;

pyo3::create_exception!(
    bimrails_gaeb._core,
    GaebError,
    PyValueError,
    "A GAEB diagnostic; line and column are None without a source location."
);

fn failure(error: gaeb::Error) -> PyErr {
    let issue = error.diagnostic;
    let error = GaebError::new_err(issue.to_string());
    let result: PyResult<()> = Python::attach(|py| {
        let value = error.value(py);
        value.setattr("code", issue.code)?;
        value.setattr("message", issue.message)?;
        value.setattr("rule_source", issue.rule_source)?;
        value.setattr("line", issue.line)?;
        value.setattr("column", issue.column)
    });
    result.err().unwrap_or(error)
}

#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
struct Profile {
    version: &'static str,
    phase: &'static str,
    namespace: &'static str,
    family: &'static str,
}

#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
struct Diagnostic {
    code: &'static str,
    message: String,
    rule_source: Option<&'static str>,
    line: Option<usize>,
    column: Option<usize>,
}

impl From<&gaeb::Diagnostic> for Diagnostic {
    fn from(d: &gaeb::Diagnostic) -> Self {
        Self {
            code: d.code,
            message: d.message.clone(),
            rule_source: d.rule_source,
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
}

#[pymethods]
impl Field {
    // Decimal construction requires the GIL. Do it only for the requested field.
    #[getter]
    fn value(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        py.import("decimal")?
            .call_method1("Decimal", (self.lexical.as_str(),))
            .map(Bound::unbind)
    }
}

#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
struct BillTotal {
    id: String,
    net: Option<Py<PyAny>>,
    gross: Option<Py<PyAny>>,
}

#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
struct CostApproach {
    item_id: String,
    key: String,
    unit: String,
    quantity: Option<Py<PyAny>>,
    performance: Option<Py<PyAny>>,
    value: Option<Py<PyAny>>,
    unit_cost: Option<Py<PyAny>>,
}

#[pyclass(frozen, module = "bimrails_gaeb._core", get_all)]
struct Reconciliation {
    categories: Vec<String>,
    item: String,
    index: Option<String>,
    left: Option<Py<PyAny>>,
    right: Option<Py<PyAny>>,
    difference: Option<Py<PyAny>>,
}

fn amount(decimal: &Bound<'_, PyAny>, value: Option<String>) -> PyResult<Option<Py<PyAny>>> {
    value
        .map(|text| decimal.call1((text,)).map(Bound::unbind))
        .transpose()
}

#[pyclass(frozen, module = "bimrails_gaeb._core")]
// CPython bytes are immutable. Retain the Python owner so to_bytes can
// return an owned reference without allocating another copy under the GIL.
struct Document(gaeb::Document, Py<PyBytes>);

fn wrap_amounts(
    py: Python<'_>,
    result: Result<Vec<gaeb::ItemAmount>, gaeb::Error>,
) -> PyResult<Vec<(String, Option<Py<PyAny>>)>> {
    let amounts = result.map_err(failure)?;
    let decimal = py.import("decimal")?.getattr("Decimal")?;
    amounts
        .into_iter()
        .map(|item| {
            let total = amount(&decimal, item.total.map(|v| v.to_plain_string()))?;
            Ok((item.id, total))
        })
        .collect()
}

#[expect(
    clippy::too_many_arguments,
    reason = "shared X84/X85 Python bid fields"
)]
fn bid_data(
    py: Python<'_>,
    bidder: Option<&bids::Bidder>,
    prices: Option<&Bound<'_, PyDict>>,
    quantities: Option<&Bound<'_, PyDict>>,
    markups: Option<&Bound<'_, PyDict>>,
    complements: Option<&Bound<'_, PyDict>>,
    components: Option<&Bound<'_, PyDict>>,
    vat: Option<&Bound<'_, PyAny>>,
    sustainability: Option<&Bound<'_, PyDict>>,
    comments: Option<&Bound<'_, PyDict>>,
    discounts: Option<&Bound<'_, PyDict>>,
    section_discounts: Option<&Bound<'_, PyDict>>,
    section_amounts: Option<&Bound<'_, PyDict>>,
    not_offered: Option<Vec<String>>,
    subitems: Option<&Bound<'_, PyDict>>,
    sub_complements: Option<&Bound<'_, PyDict>>,
) -> PyResult<gaeb::BidData> {
    let decimal = py.import("decimal")?.getattr("Decimal")?;
    let mut input = gaeb::BidData::default();
    input.not_offered = not_offered.into_iter().flatten().collect();
    input.bidder = bidder.map(Into::into);
    input.prices = pricing::amounts(&decimal, prices)?;
    input.quantities = pricing::amounts(&decimal, quantities)?;
    input.markups = pricing::amounts(&decimal, markups)?;
    input.complements = pricing::per_item(complements, |value| value.extract())?;
    input.components = pricing::components(&decimal, components)?;
    input.subitems = pricing::subitems(subitems)?;
    input.sub_complements = pricing::sub_complements(sub_complements)?;
    input.sustainability = pricing::indicators(sustainability)?;
    input.comments = pricing::comments(comments)?;
    input.discounts = pricing::amounts(&decimal, discounts)?;
    input.section_discounts = pricing::amounts(&decimal, section_discounts)?;
    input.section_amounts = pricing::amounts(&decimal, section_amounts)?;
    input.vat = vat
        .map(|rate| pricing::from_decimal(&decimal, rate))
        .transpose()?;
    Ok(input)
}

#[pymethods]
impl Document {
    #[new]
    fn new(py: Python<'_>, data: &Bound<'_, PyBytes>) -> Self {
        let bytes = data.as_bytes();
        let core = py.detach(|| gaeb::Document::read(bytes));
        Self(core, data.clone().unbind())
    }

    /// Return the immutable serialized document.
    fn to_bytes(&self, py: Python<'_>) -> Py<PyBytes> {
        self.1.clone_ref(py)
    }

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

    fn convert(&self, py: Python<'_>, version: &str) -> PyResult<conversion::Conversion> {
        conversion::wrap(py, py.detach(|| self.0.convert(version.parse()?)))
    }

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

    #[getter]
    fn version(&self) -> PyResult<&'static str> {
        Ok(self.profile()?.version.as_str())
    }
    #[getter]
    fn phase(&self) -> PyResult<&'static str> {
        Ok(self.profile()?.phase.as_str())
    }
    #[getter]
    fn namespace(&self) -> PyResult<&'static str> {
        Ok(self.profile()?.namespace)
    }
    fn model(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        models::wrap(py, &self.0)
    }

    #[getter]
    fn family(&self) -> PyResult<&'static str> {
        Ok(self.profile()?.family.as_str())
    }
    #[getter]
    fn diagnostics(&self) -> Vec<Diagnostic> {
        self.0.diagnostics().iter().map(Into::into).collect()
    }

    fn reissue(
        &self,
        py: Python<'_>,
        schema: &Schema,
        date: &str,
        program: &str,
    ) -> PyResult<Self> {
        schema.edit(py, |s| self.0.reissue(s, date, program))
    }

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
    fn check_rules(&self, py: Python<'_>) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.0
                .check_rules()
                .map(|issues| issues.iter().map(Into::into).collect())
        })
        .map_err(failure)
    }

    #[getter]
    fn decimals(&self, py: Python<'_>) -> Vec<Field> {
        py.detach(|| {
            self.0
                .decimals()
                .iter()
                .map(|field| Field {
                    name: field.name,
                    offset: field.offset,
                    lexical: field.number.lexical().to_owned(),
                })
                .collect()
        })
    }
}
impl Document {
    fn from_core(py: Python<'_>, core: gaeb::Document) -> Self {
        let data = PyBytes::new(py, core.as_bytes()).unbind();
        Self(core, data)
    }

    fn profile(&self) -> PyResult<gaeb::Profile> {
        self.0.profile().ok_or_else(|| {
            self.0.diagnostics().first().cloned().map_or_else(
                || PyValueError::new_err("missing document profile"),
                |d| failure(d.into()),
            )
        })
    }
}

/// A reusable validator compiled from a trusted local schema.
#[pyclass(frozen, module = "bimrails_gaeb._core")]
struct Schema(gaeb::Schema);

impl Schema {
    fn apply<T: Send>(
        &self,
        py: Python<'_>,
        operation: impl FnOnce(&gaeb::Schema) -> Result<T, gaeb::Error> + Send,
    ) -> PyResult<T> {
        py.detach(|| operation(&self.0)).map_err(failure)
    }

    fn edit(
        &self,
        py: Python<'_>,
        operation: impl FnOnce(&gaeb::Schema) -> Result<gaeb::Document, gaeb::Error> + Send,
    ) -> PyResult<Document> {
        self.apply(py, operation)
            .map(|doc| Document::from_core(py, doc))
    }
}

#[pymethods]
impl Schema {
    #[new]
    fn new(py: Python<'_>, path: PathBuf) -> PyResult<Self> {
        py.detach(|| gaeb::Schema::compile(path))
            .map(Self)
            .map_err(|e| PyValueError::new_err(e.to_string()))
    }
    /// Return the XSD violations, separately from identity diagnostics.
    fn validate(&self, py: Python<'_>, document: &Document) -> Vec<Diagnostic> {
        py.detach(|| {
            self.0
                .validate(&document.0)
                .iter()
                .map(Into::into)
                .collect()
        })
    }
}

#[pymodule]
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
    use super::{
        BillTotal, CostApproach, Diagnostic, Document, Field, GaebError, Profile, Reconciliation,
        Schema,
    };
    use pyo3::prelude::*;

    #[pyfunction]
    fn profiles() -> Vec<Profile> {
        bimrails_gaeb::profiles()
            .iter()
            .map(|p| Profile {
                version: p.version.as_str(),
                phase: p.phase.as_str(),
                namespace: p.namespace,
                family: p.family.as_str(),
            })
            .collect()
    }

    #[pyfunction]
    fn version() -> &'static str {
        bimrails_gaeb::version()
    }
}

fn wrap_reconciliation(
    py: Python<'_>,
    rows: Vec<gaeb::Reconciliation>,
) -> PyResult<Vec<Reconciliation>> {
    let decimal = py.import("decimal")?.getattr("Decimal")?;
    rows.into_iter()
        .map(|row| {
            Ok(Reconciliation {
                categories: row.number.categories,
                item: row.number.item,
                index: row.number.index,
                left: amount(&decimal, row.left.map(|v| v.to_plain_string()))?,
                right: amount(&decimal, row.right.map(|v| v.to_plain_string()))?,
                difference: amount(&decimal, row.difference.map(|v| v.to_plain_string()))?,
            })
        })
        .collect()
}
