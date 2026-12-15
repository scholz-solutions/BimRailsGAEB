//! `CPython` bindings. Domain operations run without the GIL.
mod bids;
mod conversion;
mod editor;
mod measurements;
mod pricing;
use bimrails_gaeb as gaeb;
use pyo3::{
    exceptions::PyValueError,
    prelude::*,
    types::{PyBytes, PyDict, PyList},
};
use std::path::PathBuf;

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
    result: Result<Vec<gaeb::ItemAmount>, gaeb::Diagnostic>,
) -> PyResult<Vec<(String, Option<Py<PyAny>>)>> {
    let amounts = result.map_err(|e| PyValueError::new_err(e.to_string()))?;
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
    Ok(gaeb::BidData {
        not_offered: not_offered.into_iter().flatten().collect(),
        bidder: bidder.map(Into::into),
        prices: pricing::amounts(&decimal, prices)?,
        quantities: pricing::amounts(&decimal, quantities)?,
        markups: pricing::amounts(&decimal, markups)?,
        complements: pricing::per_item(complements, |value| value.extract())?,
        components: pricing::components(&decimal, components)?,
        subitems: pricing::subitems(subitems)?,
        sub_complements: pricing::sub_complements(sub_complements)?,
        sustainability: pricing::indicators(sustainability)?,
        comments: pricing::comments(comments)?,
        discounts: pricing::amounts(&decimal, discounts)?,
        section_discounts: pricing::amounts(&decimal, section_discounts)?,
        section_amounts: pricing::amounts(&decimal, section_amounts)?,
        vat: vat
            .map(|rate| pricing::from_decimal(&decimal, rate))
            .transpose()?,
    })
}

#[pymethods]
impl Document {
    #[new]
    fn new(py: Python<'_>, data: &Bound<'_, PyBytes>) -> Self {
        let bytes = data.as_bytes();
        let core = py.detach(|| gaeb::Document::read(bytes));
        Self(core, data.clone().unbind())
    }

    fn editor(&self, py: Python<'_>) -> editor::Editor {
        py.detach(|| editor::Editor(self.0.editor()))
    }

    /// Return the immutable serialized document.
    fn to_bytes(&self, py: Python<'_>) -> Py<PyBytes> {
        self.1.clone_ref(py)
    }

    #[pyo3(signature=(date, program, *, boq_id=None))]
    fn export_tender(
        &self,
        py: Python<'_>,
        date: &str,
        program: &str,
        boq_id: Option<&str>,
    ) -> PyResult<(conversion::Derivation, conversion::Derivation)> {
        let (invitation, bid) = py
            .detach(|| {
                self.0.export_tender(&gaeb::IssueData {
                    date,
                    program,
                    boq_id,
                })
            })
            .map_err(|error| PyValueError::new_err(error.to_string()))?;
        Ok((
            conversion::derive(py, invitation)?,
            conversion::derive(py, bid)?,
        ))
    }

    #[pyo3(signature=(date, program, *, items=None, boq_id=None))]
    fn request_supplement(
        &self,
        py: Python<'_>,
        date: &str,
        program: &str,
        items: Option<Vec<String>>,
        boq_id: Option<&str>,
    ) -> PyResult<conversion::Derivation> {
        let issue = gaeb::IssueData {
            date,
            program,
            boq_id,
        };
        let result = py
            .detach(|| {
                let selected = items.into_iter().flatten().collect();
                self.0.request_supplement(&issue, &selected)
            })
            .map_err(|error| PyValueError::new_err(error.to_string()))?;
        conversion::derive(py, result)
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
                    phase,
                    &gaeb::IssueData {
                        date,
                        program,
                        boq_id,
                    },
                )
            })
            .map_err(|error| PyValueError::new_err(error.to_string()))?;
        conversion::derive(py, result)
    }

    #[expect(clippy::too_many_arguments, reason = "keyword-only Python bid inputs")]
    #[pyo3(signature=(date, program, *, bidder=None, prices=None, quantities=None, markups=None, complements=None, components=None, vat=None, sustainability=None, comments=None, discounts=None, section_discounts=None, section_amounts=None, not_offered=None, subitems=None, sub_complements=None))]
    fn prepare_bid(
        &self,
        py: Python<'_>,
        date: &str,
        program: &str,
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
    ) -> PyResult<conversion::Derivation> {
        let bid = bid_data(
            py,
            bidder,
            prices,
            quantities,
            markups,
            complements,
            components,
            vat,
            sustainability,
            comments,
            discounts,
            section_discounts,
            section_amounts,
            not_offered,
            subitems,
            sub_complements,
        )?;
        let issue = gaeb::IssueData {
            date,
            program,
            boq_id: None,
        };
        let result = py
            .detach(|| self.0.prepare_bid(&issue, &bid))
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        conversion::derive(py, result)
    }

    #[expect(clippy::too_many_arguments, reason = "keyword-only Python bid inputs")]
    #[pyo3(signature=(date, program, *, statuses=None, permitted=false, reference_name=None, bidder=None, prices=None, quantities=None, markups=None, complements=None, components=None, vat=None, sustainability=None, comments=None, discounts=None, section_discounts=None, section_amounts=None, subitems=None, sub_complements=None))]
    fn prepare_alternative(
        &self,
        py: Python<'_>,
        date: &str,
        program: &str,
        statuses: Option<&Bound<'_, PyDict>>,
        permitted: bool,
        reference_name: Option<String>,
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
        subitems: Option<&Bound<'_, PyDict>>,
        sub_complements: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<conversion::Derivation> {
        let bid = bid_data(
            py,
            bidder,
            prices,
            quantities,
            markups,
            complements,
            components,
            vat,
            sustainability,
            comments,
            discounts,
            section_discounts,
            section_amounts,
            None,
            subitems,
            sub_complements,
        )?;
        let offer = gaeb::AlternativeData {
            bid,
            statuses: pricing::per_item(statuses, |value| value.extract())?,
            permitted,
            reference_name,
        };
        let issue = gaeb::IssueData {
            date,
            program,
            boq_id: None,
        };
        let result = py
            .detach(|| self.0.prepare_alternative(&issue, &offer))
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        conversion::derive(py, result)
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "keyword-only Python estimate inputs"
    )]
    #[pyo3(signature=(date, program, *, prices=None, markups=None, quantities=None))]
    fn prepare_estimate(
        &self,
        py: Python<'_>,
        date: &str,
        program: &str,
        prices: Option<&Bound<'_, PyDict>>,
        markups: Option<&Bound<'_, PyDict>>,
        quantities: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<conversion::Derivation> {
        let issue = gaeb::IssueData {
            date,
            program,
            boq_id: None,
        };
        let decimal = py.import("decimal")?.getattr("Decimal")?;
        let estimate = gaeb::EstimateData {
            prices: pricing::amounts(&decimal, prices)?,
            markups: pricing::amounts(&decimal, markups)?,
            quantities: pricing::amounts(&decimal, quantities)?,
        };
        let result = py
            .detach(|| self.0.prepare_estimate(&issue, &estimate))
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        conversion::derive(py, result)
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "keyword-only Python contract inputs"
    )]
    #[pyo3(signature=(bid, date, program, *, contract_number=None, contract_date=None, owner=None, alternatives=None, provisional=None, supplements=None, reference=None))]
    fn award_bid(
        &self,
        py: Python<'_>,
        bid: &Self,
        date: &str,
        program: &str,
        contract_number: Option<String>,
        contract_date: Option<String>,
        owner: Option<&bids::Bidder>,
        alternatives: Option<&Bound<'_, PyDict>>,
        provisional: Option<&Bound<'_, PyDict>>,
        supplements: Option<&Bound<'_, PyDict>>,
        reference: Option<(String, PyRef<'_, Self>)>,
    ) -> PyResult<conversion::Derivation> {
        let issue = gaeb::IssueData {
            date,
            program,
            boq_id: None,
        };
        let award = gaeb::AwardData {
            contract_number,
            contract_date,
            owner: owner.map(Into::into),
            alternatives: pricing::per_item(alternatives, |value| value.extract())?,
            provisional: pricing::per_item(provisional, |value| value.extract())?,
            supplements: pricing::per_item(supplements, |value| value.extract())?,
        };
        let (name, base) = reference.unzip();
        let reference = name.as_deref().zip(base.as_ref().map(|doc| &doc.0));
        let result = py
            .detach(|| match reference {
                None => self.0.award_bid(&issue, &bid.0, &award),
                Some(base) => self.0.award_difference(&issue, &bid.0, base, &award),
            })
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        conversion::derive(py, result)
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "keyword-only Python order inputs"
    )]
    #[pyo3(signature=(date, program, *, number=None, prices=None, unavailable=None))]
    fn prepare_order_reply(
        &self,
        py: Python<'_>,
        date: &str,
        program: &str,
        number: Option<String>,
        prices: Option<&Bound<'_, PyDict>>,
        unavailable: Option<&Bound<'_, PyList>>,
    ) -> PyResult<conversion::Derivation> {
        let reply = gaeb::OrderReply {
            number,
            prices: pricing::order_prices(prices)?,
            unavailable: unavailable
                .into_iter()
                .flatten()
                .map(|id| id.extract())
                .collect::<PyResult<_>>()?,
        };
        let issue = gaeb::IssueData {
            date,
            program,
            boq_id: None,
        };
        let result = py
            .detach(|| self.0.prepare_order_reply(&issue, &reply))
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        conversion::derive(py, result)
    }

    #[pyo3(signature=(date, program, *, number=None, articles=None))]
    fn prepare_inquiry(
        &self,
        py: Python<'_>,
        date: &str,
        program: &str,
        number: Option<String>,
        articles: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<conversion::Derivation> {
        let mut inquiry = gaeb::Inquiry {
            number,
            ..gaeb::Inquiry::default()
        };
        if let Some(selected) = articles {
            let decimal = py.import("decimal")?.getattr("Decimal")?;
            // Extracting the article index can call Python's __index__.
            for (key, value) in selected.copy()? {
                let quantity = if value.is_none() {
                    None
                } else {
                    Some(pricing::from_decimal(&decimal, &value)?)
                };
                if inquiry.articles.insert(key.extract()?, quantity).is_some() {
                    return Err(PyValueError::new_err(
                        "duplicate article after index conversion",
                    ));
                }
            }
        }
        let issue = gaeb::IssueData {
            date,
            program,
            boq_id: None,
        };
        let result = py
            .detach(|| self.0.prepare_inquiry(&issue, &inquiry))
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        conversion::derive(py, result)
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "keyword-only Python purchase inputs"
    )]
    #[pyo3(signature=(date, program, *, number=None, call_order=None, quantities=None))]
    fn prepare_purchase(
        &self,
        py: Python<'_>,
        date: &str,
        program: &str,
        number: Option<String>,
        call_order: Option<String>,
        quantities: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<conversion::Derivation> {
        let decimal = py.import("decimal")?.getattr("Decimal")?;
        let purchase = gaeb::Purchase {
            number,
            call_order,
            quantities: quantities
                .map(|q| pricing::amounts(&decimal, Some(q)))
                .transpose()?,
        };
        let issue = gaeb::IssueData {
            date,
            program,
            boq_id: None,
        };
        let result = py
            .detach(|| self.0.prepare_purchase(&issue, &purchase))
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        conversion::derive(py, result)
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "keyword-only Python invoice inputs"
    )]
    #[pyo3(signature = (phase, date, program, *, quantities=None, details=None))]
    fn prepare_invoice(
        &self,
        py: Python<'_>,
        phase: &str,
        date: &str,
        program: &str,
        quantities: Option<&Bound<'_, PyDict>>,
        details: Option<&Document>,
    ) -> PyResult<conversion::Derivation> {
        let decimal = py.import("decimal")?.getattr("Decimal")?;
        let values = pricing::amounts(&decimal, quantities)?;
        let issue = gaeb::IssueData {
            date,
            program,
            boq_id: None,
        };
        let result = py
            .detach(|| {
                self.0
                    .prepare_invoice(phase, &issue, &values, details.map(|d| &d.0))
            })
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        conversion::derive(py, result)
    }

    #[pyo3(signature = (phase, date, program, *, details=None))]
    fn prepare_invoice_without_items(
        &self,
        py: Python<'_>,
        phase: &str,
        date: &str,
        program: &str,
        details: Option<&Document>,
    ) -> PyResult<conversion::Derivation> {
        let issue = gaeb::IssueData {
            date,
            program,
            boq_id: None,
        };
        let result = py
            .detach(|| {
                self.0
                    .prepare_invoice_without_items(phase, &issue, details.map(|d| &d.0))
            })
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        conversion::derive(py, result)
    }

    fn convert(&self, py: Python<'_>, version: &str) -> PyResult<conversion::Conversion> {
        conversion::wrap(py, py.detach(|| self.0.convert(version)))
    }

    fn convert_release(
        &self,
        py: Python<'_>,
        version: &str,
        release: &str,
    ) -> PyResult<conversion::Conversion> {
        conversion::wrap(py, py.detach(|| self.0.convert_release(version, release)))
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
    fn namespace(&self) -> PyResult<&'static str> {
        Ok(self.profile()?.namespace)
    }
    #[getter]
    fn family(&self) -> PyResult<&'static str> {
        Ok(self.profile()?.family)
    }
    #[getter]
    fn diagnostics(&self) -> Vec<Diagnostic> {
        self.0.diagnostics().iter().map(Into::into).collect()
    }

    /// Compute the unit-price total per Item ID, in original order.
    fn item_amounts(&self, py: Python<'_>) -> PyResult<Vec<(String, Option<Py<PyAny>>)>> {
        wrap_amounts(py, py.detach(|| self.0.item_amounts()))
    }

    fn bid_totals(
        &self,
        py: Python<'_>,
        bid: &Document,
    ) -> PyResult<Vec<(String, Option<Py<PyAny>>)>> {
        wrap_amounts(py, py.detach(|| self.0.bid_totals(&bid.0)))
    }

    fn contract_amounts(&self, py: Python<'_>) -> PyResult<Vec<(String, Option<Py<PyAny>>)>> {
        wrap_amounts(py, py.detach(|| self.0.contract_amounts()))
    }

    fn measurements(&self, py: Python<'_>) -> PyResult<Vec<measurements::Measurement>> {
        let values = py
            .detach(|| self.0.measurements())
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        measurements::wrap(py, values)
    }

    #[pyo3(signature=(date, program, *, method=None))]
    fn prepare_measurements(
        &self,
        py: Python<'_>,
        date: &str,
        program: &str,
        method: Option<&str>,
    ) -> PyResult<conversion::Derivation> {
        let issue = gaeb::IssueData {
            date,
            program,
            boq_id: None,
        };
        let result = py
            .detach(|| self.0.prepare_measurements(&issue, method))
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        conversion::derive(py, result)
    }

    fn check_measurements(&self, py: Python<'_>, reply: &Document) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.0
                .check_measurements(&reply.0)
                .map(|v| v.iter().map(Into::into).collect())
        })
        .map_err(|e| PyValueError::new_err(e.to_string()))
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

    fn add_takeoffs(
        &self,
        py: Python<'_>,
        schema: &Schema,
        date: &str,
        program: &str,
        rows: &Bound<'_, PyDict>,
    ) -> PyResult<Self> {
        let rows = pricing::per_item(Some(rows), |lines| lines.cast::<PyList>()?.extract())?;
        let issue = gaeb::IssueData {
            date,
            program,
            boq_id: None,
        };
        schema.edit(py, |s| self.0.add_takeoffs(s, &issue, &rows))
    }

    fn bill_totals(&self, py: Python<'_>) -> PyResult<Vec<BillTotal>> {
        let bills = py
            .detach(|| self.0.bill_totals())
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        let decimal = py.import("decimal")?.getattr("Decimal")?;
        bills
            .into_iter()
            .map(|bill| {
                Ok(BillTotal {
                    id: bill.id,
                    net: amount(&decimal, bill.net.map(|v| v.to_plain_string()))?,
                    gross: amount(&decimal, bill.gross.map(|v| v.to_plain_string()))?,
                })
            })
            .collect()
    }

    #[pyo3(signature=(schema,id,number,index=None))]
    fn renumber(
        &self,
        py: Python<'_>,
        schema: &Schema,
        id: &str,
        number: &str,
        index: Option<&str>,
    ) -> PyResult<Self> {
        schema.edit(py, |s| self.0.renumber(s, id, number, index))
    }

    fn remove(&self, py: Python<'_>, schema: &Schema, id: &str) -> PyResult<Self> {
        schema.edit(py, |s| self.0.remove(s, id))
    }

    fn replace(
        &self,
        py: Python<'_>,
        schema: &Schema,
        id: &str,
        fragment: &[u8],
    ) -> PyResult<Self> {
        schema.edit(py, |s| self.0.replace(s, id, fragment))
    }

    fn insert_before(
        &self,
        py: Python<'_>,
        schema: &Schema,
        id: &str,
        fragment: &[u8],
    ) -> PyResult<Self> {
        schema.edit(py, |s| self.0.insert_before(s, id, fragment))
    }

    fn append(
        &self,
        py: Python<'_>,
        schema: &Schema,
        parent_id: &str,
        fragment: &[u8],
    ) -> PyResult<Self> {
        schema.edit(py, |s| self.0.append(s, parent_id, fragment))
    }

    fn move_to(
        &self,
        py: Python<'_>,
        schema: &Schema,
        id: &str,
        parent_id: &str,
    ) -> PyResult<Self> {
        schema.edit(py, |s| self.0.move_to(s, id, parent_id))
    }

    fn move_before(
        &self,
        py: Python<'_>,
        schema: &Schema,
        id: &str,
        anchor_id: &str,
    ) -> PyResult<Self> {
        schema.edit(py, |s| self.0.move_before(s, id, anchor_id))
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
        .map_err(|error| PyValueError::new_err(error.to_string()))
    }

    #[pyo3(signature=(bid,contract,*,reference=None))]
    fn check_award(
        &self,
        py: Python<'_>,
        bid: &Document,
        contract: &Document,
        reference: Option<(String, PyRef<'_, Self>)>,
    ) -> PyResult<Vec<Diagnostic>> {
        let (name, base) = reference.unzip();
        let reference = name.as_deref().zip(base.as_ref().map(|doc| &doc.0));
        py.detach(|| {
            match reference {
                None => self.0.check_award(&bid.0, &contract.0),
                Some(base) => self.0.check_difference_award(&bid.0, base, &contract.0),
            }
            .map(|v| v.iter().map(Into::into).collect())
        })
        .map_err(|error| PyValueError::new_err(error.to_string()))
    }

    fn import_calculation(
        &self,
        py: Python<'_>,
        calculation: &Document,
        date: &str,
        program: &str,
    ) -> PyResult<conversion::Derivation> {
        let issue = gaeb::IssueData {
            date,
            program,
            boq_id: None,
        };
        let result = py
            .detach(|| self.0.import_calculation(&issue, &calculation.0))
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        conversion::derive(py, result)
    }

    fn check_calculation(
        &self,
        py: Python<'_>,
        calculation: &Document,
    ) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.0
                .check_calculation(&calculation.0)
                .map(|v| v.iter().map(Into::into).collect())
        })
        .map_err(|error| PyValueError::new_err(error.to_string()))
    }

    fn check_invoice(&self, py: Python<'_>, reply: &Document) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.0
                .check_invoice(&reply.0)
                .map(|v| v.iter().map(Into::into).collect())
        })
        .map_err(|error| PyValueError::new_err(error.to_string()))
    }

    fn check_confirmation(&self, py: Python<'_>, reply: &Document) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.0
                .check_confirmation(&reply.0)
                .map(|v| v.iter().map(Into::into).collect())
        })
        .map_err(|error| PyValueError::new_err(error.to_string()))
    }

    fn check_order(&self, py: Python<'_>, reply: &Document) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.0
                .check_order(&reply.0)
                .map(|v| v.iter().map(Into::into).collect())
        })
        .map_err(|error| PyValueError::new_err(error.to_string()))
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "keyword-only Python time-contract bid inputs"
    )]
    #[pyo3(signature=(date, program, *, time=None, program_name=None, bid_date=None, bidder=None, percentages=None, prices=None, markups=None))]
    fn prepare_time_bid(
        &self,
        py: Python<'_>,
        date: &str,
        program: &str,
        time: Option<String>,
        program_name: Option<String>,
        bid_date: Option<String>,
        bidder: Option<&bids::Bidder>,
        percentages: Option<&Bound<'_, PyDict>>,
        prices: Option<&Bound<'_, PyDict>>,
        markups: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<conversion::Derivation> {
        let decimal = py.import("decimal")?.getattr("Decimal")?;
        let bid = gaeb::TimeBid {
            time,
            program_name,
            bid_date,
            bidder: bidder.map(Into::into),
            percentages: pricing::amounts(&decimal, percentages)?,
            prices: pricing::amounts(&decimal, prices)?,
            markups: pricing::amounts(&decimal, markups)?,
        };
        let issue = gaeb::IssueData {
            date,
            program,
            boq_id: None,
        };
        let result = py
            .detach(|| self.0.prepare_time_bid(&issue, &bid))
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        conversion::derive(py, result)
    }

    fn check_time_bid(&self, py: Python<'_>, bid: &Document) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.0
                .check_time_bid(&bid.0)
                .map(|v| v.iter().map(Into::into).collect())
        })
        .map_err(|e| PyValueError::new_err(e.to_string()))
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "keyword-only Python framework inputs"
    )]
    #[pyo3(signature=(bid,date,program,*,time=None,program_name=None,agreement_date=None))]
    fn award_time_bid(
        &self,
        py: Python<'_>,
        bid: &Document,
        date: &str,
        program: &str,
        time: Option<String>,
        program_name: Option<String>,
        agreement_date: Option<String>,
    ) -> PyResult<conversion::Derivation> {
        let award = gaeb::TimeAward {
            time,
            program_name,
            agreement_date,
        };
        let issue = gaeb::IssueData {
            date,
            program,
            boq_id: None,
        };
        let result = py
            .detach(|| self.0.award_time_bid(&issue, &bid.0, &award))
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        conversion::derive(py, result)
    }

    fn check_time_award(
        &self,
        py: Python<'_>,
        bid: &Document,
        contract: &Document,
    ) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.0
                .check_time_award(&bid.0, &contract.0)
                .map(|v| v.iter().map(Into::into).collect())
        })
        .map_err(|e| PyValueError::new_err(e.to_string()))
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "keyword-only Python individual order inputs"
    )]
    #[pyo3(signature=(date,program,*,time=None,program_name=None,contract_number=None,contract_date=None,bill_date=None,start=None,end=None,sites=None,lines=None,award_number=None))]
    fn prepare_call_off(
        &self,
        py: Python<'_>,
        date: &str,
        program: &str,
        time: Option<String>,
        program_name: Option<String>,
        contract_number: Option<String>,
        contract_date: Option<String>,
        bill_date: Option<String>,
        start: Option<String>,
        end: Option<String>,
        sites: Option<&Bound<'_, PyList>>,
        lines: Option<&Bound<'_, PyList>>,
        award_number: Option<String>,
    ) -> PyResult<conversion::Derivation> {
        let order = gaeb::CallOff {
            award_number,
            time,
            program_name,
            contract_number,
            contract_date,
            bill_date,
            start,
            end,
            sites: sites
                .into_iter()
                .flatten()
                .map(|s| Ok(s.cast::<bids::Bidder>()?.get().into()))
                .collect::<PyResult<_>>()?,
            lines: lines
                .into_iter()
                .flatten()
                .map(|s| Ok(s.cast::<pricing::CallOffLine>()?.get().0.clone()))
                .collect::<PyResult<_>>()?,
        };
        let issue = gaeb::IssueData {
            date,
            program,
            boq_id: None,
        };
        let result = py
            .detach(|| self.0.prepare_call_off(&issue, &order))
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        conversion::derive(py, result)
    }

    fn check_call_off(&self, py: Python<'_>, order: &Document) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.0
                .check_call_off(&order.0)
                .map(|v| v.iter().map(Into::into).collect())
        })
        .map_err(|e| PyValueError::new_err(e.to_string()))
    }

    fn check_alternative(&self, py: Python<'_>, bid: &Document) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.0
                .check_alternative(&bid.0)
                .map(|v| v.iter().map(Into::into).collect())
        })
        .map_err(|e| PyValueError::new_err(e.to_string()))
    }

    fn check_difference_bid(
        &self,
        py: Python<'_>,
        bid: &Document,
        reference_name: &str,
    ) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.0
                .check_difference_bid(&bid.0, reference_name)
                .map(|v| v.iter().map(Into::into).collect())
        })
        .map_err(|e| PyValueError::new_err(e.to_string()))
    }

    fn check_bid(&self, py: Python<'_>, bid: &Document) -> PyResult<Vec<Diagnostic>> {
        bids::check(py, self, bid)
    }

    /// Compare item prices across X84 responses in input order.
    fn cost_approaches(&self, py: Python<'_>) -> PyResult<Vec<CostApproach>> {
        let entries = py
            .detach(|| self.0.cost_approaches())
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        let decimal = py.import("decimal")?.getattr("Decimal")?;
        let original =
            |value: Option<gaeb::Decimal>| amount(&decimal, value.map(|v| v.lexical().to_owned()));
        entries
            .into_iter()
            .map(|entry| {
                Ok(CostApproach {
                    item_id: entry.item_id,
                    key: entry.key,
                    unit: entry.unit,
                    quantity: original(entry.quantity)?,
                    performance: original(entry.performance)?,
                    value: original(entry.value)?,
                    unit_cost: amount(&decimal, entry.unit_cost.map(|v| v.to_plain_string()))?,
                })
            })
            .collect()
    }

    fn reconcile_items(&self, py: Python<'_>, other: &Document) -> PyResult<Vec<Reconciliation>> {
        let rows = py
            .detach(|| self.0.reconcile_items(&other.0))
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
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

    fn compare_bids(
        &self,
        py: Python<'_>,
        bids: &Bound<'_, pyo3::types::PyList>,
    ) -> PyResult<Vec<bids::BidRow>> {
        bids::compare(py, self, &bids.extract::<Vec<Py<Document>>>()?)
    }

    /// Apply registered rules for the document's version and phase.
    fn check_rules(&self, py: Python<'_>) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.0
                .check_rules()
                .map(|issues| issues.iter().map(Into::into).collect())
        })
        .map_err(|error| PyValueError::new_err(error.to_string()))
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

impl Schema {
    fn apply<T: Send>(
        &self,
        py: Python<'_>,
        operation: impl FnOnce(&gaeb::Schema) -> Result<T, gaeb::Diagnostic> + Send,
    ) -> PyResult<T> {
        py.detach(|| {
            let validator = self
                .0
                .lock()
                .map_err(|_| PyValueError::new_err("schema unavailable"))?;
            operation(&validator).map_err(|e| PyValueError::new_err(e.to_string()))
        })
    }

    fn edit(
        &self,
        py: Python<'_>,
        operation: impl FnOnce(&gaeb::Schema) -> Result<gaeb::Document, gaeb::Diagnostic> + Send,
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
            .map(|schema| Self(std::sync::Mutex::new(schema)))
            .map_err(pyo3::exceptions::PyNotImplementedError::new_err)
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

#[pymodule]
mod _core {
    #[pymodule_export]
    use super::bids::{BidRow, BidStatistics, Bidder, Offer, bid_subtotal};
    #[pymodule_export]
    use super::conversion::{Conversion, Derivation, Difference, Loss};
    #[pymodule_export]
    use super::editor::{Editor, Element};
    #[pymodule_export]
    use super::measurements::{Measurement, Takeoff};
    #[pymodule_export]
    use super::pricing::{CallOffLine, Indicator, LineAmounts, OrderPrice, SubBid, line_amounts};
    #[pymodule_export]
    use super::{
        BillTotal, CostApproach, Diagnostic, Document, Field, Profile, Reconciliation, Schema,
    };
    use pyo3::prelude::*;

    #[pyfunction]
    fn profiles() -> Vec<Profile> {
        bimrails_gaeb::profiles()
            .iter()
            .map(|p| Profile {
                version: p.version,
                phase: p.phase,
                namespace: p.namespace,
                family: p.family,
            })
            .collect()
    }

    #[pyfunction]
    fn version() -> &'static str {
        bimrails_gaeb::version()
    }
}
