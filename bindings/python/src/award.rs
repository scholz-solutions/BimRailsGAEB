use super::{
    BillTotal, Diagnostic, Document, PyDict, PyList, amount, bid_data, bids, conversion, failure,
    gaeb, models, pricing, wrap_amounts,
};
use super::{CostApproach, Reconciliation, Schema, editor, measurements, wrap_reconciliation};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
#[pymethods]
impl models::Award {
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
                self.view()?
                    .export_tender(&gaeb::IssueData::try_new(date, program, boq_id)?)
            })
            .map_err(failure)?;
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
        let issue = gaeb::IssueData::try_new(date, program, boq_id).map_err(failure)?;
        let result = py
            .detach(|| {
                let selected = items.into_iter().flatten().collect();
                self.view()?.request_supplement(&issue, &selected)
            })
            .map_err(failure)?;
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
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        let result = py
            .detach(|| self.view()?.prepare_bid(&issue, &bid))
            .map_err(failure)?;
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
        let mut offer = gaeb::AlternativeData::default();
        offer.bid = bid;
        offer.statuses = pricing::per_item(statuses, |value| value.extract())?;
        offer.permitted = permitted;
        offer.reference_name = reference_name;
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        let result = py
            .detach(|| self.view()?.prepare_alternative(&issue, &offer))
            .map_err(failure)?;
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
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        let decimal = py.import("decimal")?.getattr("Decimal")?;
        let mut estimate = gaeb::EstimateData::default();
        estimate.prices = pricing::amounts(&decimal, prices)?;
        estimate.markups = pricing::amounts(&decimal, markups)?;
        estimate.quantities = pricing::amounts(&decimal, quantities)?;
        let result = py
            .detach(|| self.view()?.prepare_estimate(&issue, &estimate))
            .map_err(failure)?;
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
        bid: &Document,
        date: &str,
        program: &str,
        contract_number: Option<String>,
        contract_date: Option<String>,
        owner: Option<&bids::Bidder>,
        alternatives: Option<&Bound<'_, PyDict>>,
        provisional: Option<&Bound<'_, PyDict>>,
        supplements: Option<&Bound<'_, PyDict>>,
        reference: Option<(String, PyRef<'_, Document>)>,
    ) -> PyResult<conversion::Derivation> {
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        let mut award = gaeb::AwardData::default();
        award.contract_number = contract_number;
        award.contract_date = contract_date;
        award.owner = owner.map(Into::into);
        award.alternatives = pricing::per_item(alternatives, |value| value.extract())?;
        award.provisional = pricing::per_item(provisional, |value| value.extract())?;
        award.supplements = pricing::per_item(supplements, |value| value.extract())?;
        let (name, base) = reference.unzip();
        let reference = name.as_deref().zip(base.as_ref().map(|doc| &doc.0));
        let result = py
            .detach(|| match reference {
                None => self.view()?.award_bid(&issue, &bid.0, &award),
                Some(base) => self.view()?.award_difference(&issue, &bid.0, base, &award),
            })
            .map_err(failure)?;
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
        let mut inquiry = gaeb::Inquiry::default();
        inquiry.number = number;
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
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        let result = py
            .detach(|| self.view()?.prepare_inquiry(&issue, &inquiry))
            .map_err(failure)?;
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
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        let result = py
            .detach(|| {
                self.view()?
                    .prepare_invoice(phase.parse()?, &issue, &values, details.map(|d| &d.0))
            })
            .map_err(failure)?;
        conversion::derive(py, result)
    }

    fn bid_totals(
        &self,
        py: Python<'_>,
        bid: &Document,
    ) -> PyResult<Vec<(String, Option<Py<PyAny>>)>> {
        wrap_amounts(py, py.detach(|| self.view()?.bid_totals(&bid.0)))
    }

    fn contract_amounts(&self, py: Python<'_>) -> PyResult<Vec<(String, Option<Py<PyAny>>)>> {
        wrap_amounts(py, py.detach(|| self.view()?.contract_amounts()))
    }

    fn bill_totals(&self, py: Python<'_>) -> PyResult<Vec<BillTotal>> {
        let bills = py.detach(|| self.view()?.bill_totals()).map_err(failure)?;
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

    #[pyo3(signature=(bid,contract,*,reference=None))]
    fn check_award(
        &self,
        py: Python<'_>,
        bid: &Document,
        contract: &Document,
        reference: Option<(String, PyRef<'_, Document>)>,
    ) -> PyResult<Vec<Diagnostic>> {
        let (name, base) = reference.unzip();
        let reference = name.as_deref().zip(base.as_ref().map(|doc| &doc.0));
        py.detach(|| {
            match reference {
                None => self.view()?.check_award(&bid.0, &contract.0),
                Some(base) => self
                    .view()?
                    .check_difference_award(&bid.0, base, &contract.0),
            }
            .map(|v| v.iter().map(Into::into).collect())
        })
        .map_err(failure)
    }

    fn import_calculation(
        &self,
        py: Python<'_>,
        calculation: &Document,
        date: &str,
        program: &str,
    ) -> PyResult<conversion::Derivation> {
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        let result = py
            .detach(|| self.view()?.import_calculation(&issue, &calculation.0))
            .map_err(failure)?;
        conversion::derive(py, result)
    }

    fn check_invoice(&self, py: Python<'_>, reply: &Document) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.view()?
                .check_invoice(&reply.0)
                .map(|v| v.iter().map(Into::into).collect())
        })
        .map_err(failure)
    }

    fn check_confirmation(&self, py: Python<'_>, reply: &Document) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.view()?
                .check_confirmation(&reply.0)
                .map(|v| v.iter().map(Into::into).collect())
        })
        .map_err(failure)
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
        let mut bid = gaeb::TimeBid::default();
        bid.time = time;
        bid.program_name = program_name;
        bid.bid_date = bid_date;
        bid.bidder = bidder.map(Into::into);
        bid.percentages = pricing::amounts(&decimal, percentages)?;
        bid.prices = pricing::amounts(&decimal, prices)?;
        bid.markups = pricing::amounts(&decimal, markups)?;
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        let result = py
            .detach(|| self.view()?.prepare_time_bid(&issue, &bid))
            .map_err(failure)?;
        conversion::derive(py, result)
    }

    fn check_time_bid(&self, py: Python<'_>, bid: &Document) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.view()?
                .check_time_bid(&bid.0)
                .map(|v| v.iter().map(Into::into).collect())
        })
        .map_err(failure)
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
        let mut award = gaeb::TimeAward::default();
        award.time = time;
        award.program_name = program_name;
        award.agreement_date = agreement_date;
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        let result = py
            .detach(|| self.view()?.award_time_bid(&issue, &bid.0, &award))
            .map_err(failure)?;
        conversion::derive(py, result)
    }

    fn check_time_award(
        &self,
        py: Python<'_>,
        bid: &Document,
        contract: &Document,
    ) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.view()?
                .check_time_award(&bid.0, &contract.0)
                .map(|v| v.iter().map(Into::into).collect())
        })
        .map_err(failure)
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
        let mut order = gaeb::CallOff::default();
        order.award_number = award_number;
        order.time = time;
        order.program_name = program_name;
        order.contract_number = contract_number;
        order.contract_date = contract_date;
        order.bill_date = bill_date;
        order.start = start;
        order.end = end;
        order.sites = sites
            .into_iter()
            .flatten()
            .map(|s| Ok(s.cast::<bids::Bidder>()?.get().into()))
            .collect::<PyResult<_>>()?;
        order.lines = lines
            .into_iter()
            .flatten()
            .map(|s| Ok(s.cast::<pricing::CallOffLine>()?.get().0.clone()))
            .collect::<PyResult<_>>()?;
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        let result = py
            .detach(|| self.view()?.prepare_call_off(&issue, &order))
            .map_err(failure)?;
        conversion::derive(py, result)
    }

    fn check_call_off(&self, py: Python<'_>, order: &Document) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.view()?
                .check_call_off(&order.0)
                .map(|v| v.iter().map(Into::into).collect())
        })
        .map_err(failure)
    }

    fn check_alternative(&self, py: Python<'_>, bid: &Document) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.view()?
                .check_alternative(&bid.0)
                .map(|v| v.iter().map(Into::into).collect())
        })
        .map_err(failure)
    }

    fn check_difference_bid(
        &self,
        py: Python<'_>,
        bid: &Document,
        reference_name: &str,
    ) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.view()?
                .check_difference_bid(&bid.0, reference_name)
                .map(|v| v.iter().map(Into::into).collect())
        })
        .map_err(failure)
    }

    fn check_bid(&self, py: Python<'_>, bid: &Document) -> PyResult<Vec<Diagnostic>> {
        bids::check(py, self, bid)
    }

    fn compare_bids(
        &self,
        py: Python<'_>,
        bids: &Bound<'_, pyo3::types::PyList>,
    ) -> PyResult<Vec<bids::BidRow>> {
        bids::compare(py, self, &bids.extract::<Vec<Py<Document>>>()?)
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
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        let result = py
            .detach(|| {
                self.view()?.prepare_invoice_without_items(
                    phase.parse()?,
                    &issue,
                    details.map(|d| &d.0),
                )
            })
            .map_err(failure)?;
        conversion::derive(py, result)
    }

    #[pyo3(signature=(id,number,quantity,unit,short_text,index=None))]
    #[expect(
        clippy::too_many_arguments,
        reason = "Python context plus the six position fields"
    )]
    fn item(
        &self,
        py: Python<'_>,
        id: &str,
        number: &str,
        quantity: &Bound<'_, PyAny>,
        unit: &str,
        short_text: &str,
        index: Option<&str>,
    ) -> PyResult<editor::BillEntry> {
        let decimal = py.import("decimal")?.getattr("Decimal")?;
        let qty = pricing::from_decimal(&decimal, quantity)?;
        let mut data = gaeb::ItemData::new(id, number, &qty, unit, short_text);
        data.index = index;
        py.detach(|| self.view()?.item(data))
            .map(editor::BillEntry)
            .map_err(failure)
    }

    fn category(
        &self,
        py: Python<'_>,
        id: &str,
        number: &str,
        label: &str,
    ) -> PyResult<editor::BillEntry> {
        py.detach(|| self.view()?.category(id, number, label))
            .map(editor::BillEntry)
            .map_err(failure)
    }

    fn editor(&self, schema: &Schema) -> PyResult<editor::Editor> {
        Ok(editor::Editor(
            self.view().map_err(failure)?.editor(schema.0.clone()),
        ))
    }

    fn check_measurements(&self, py: Python<'_>, reply: &Document) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.view()?
                .check_measurements(&reply.0)
                .map(|v| v.iter().map(Into::into).collect())
        })
        .map_err(failure)
    }

    #[pyo3(signature=(date, program, *, method=None))]
    fn prepare_measurements(
        &self,
        py: Python<'_>,
        date: &str,
        program: &str,
        method: Option<&str>,
    ) -> PyResult<conversion::Derivation> {
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        let result = py
            .detach(|| self.view()?.prepare_measurements(&issue, method))
            .map_err(failure)?;
        conversion::derive(py, result)
    }

    fn measurements(&self, py: Python<'_>) -> PyResult<Vec<measurements::Measurement>> {
        let values = py.detach(|| self.view()?.measurements()).map_err(failure)?;
        measurements::wrap(py, values)
    }

    /// Compute the unit-price total per Item ID, in original order.
    fn item_amounts(&self, py: Python<'_>) -> PyResult<Vec<(String, Option<Py<PyAny>>)>> {
        wrap_amounts(py, py.detach(|| self.view()?.item_amounts()))
    }

    fn reconcile_items(&self, py: Python<'_>, other: &Document) -> PyResult<Vec<Reconciliation>> {
        let rows = py
            .detach(|| self.view()?.reconcile_items(&other.0))
            .map_err(failure)?;
        wrap_reconciliation(py, rows)
    }

    fn cost_approaches(&self, py: Python<'_>) -> PyResult<Vec<CostApproach>> {
        let entries = py
            .detach(|| self.view()?.cost_approaches())
            .map_err(failure)?;
        models::costs(py, entries)
    }

    fn check_calculation(
        &self,
        py: Python<'_>,
        calculation: &Document,
    ) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.view()?
                .check_calculation(&calculation.0)
                .map(|v| v.iter().map(Into::into).collect())
        })
        .map_err(failure)
    }
}
