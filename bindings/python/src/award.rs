use super::{
    BillTotal, Diagnostic, Document, PyMapping, bid_data, bids, conversion, diagnostics, failure,
    gaeb, models, pricing, wrap_amounts,
};
use super::{CostApproach, Reconciliation, Schema, editor, measurements, wrap_reconciliation};
use crate::value::{self, Amount};
use pyo3::prelude::*;
#[pymethods]
impl models::Award {
    /// Export the X83 invitation and X84 prices represented by this X86.
    ///
    /// Returns ``(invitation, prices)``. Raises GaebError unless the contract is
    /// identifiable and the issuer data is consistent.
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

    /// Request prices for selected X86 supplement positions by ID.
    ///
    /// An empty selection leaves the X83 invitation open. Raises GaebError for
    /// other phases, unknown IDs, main contract items and broken references.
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

    /// Derive an X84 bid from this X83, keeping the invitation's award key.
    ///
    /// Mappings are keyed by item ID; amounts are ``decimal.Decimal``. Raises
    /// GaebError for invalid item IDs, changed fixed quantities and invalid
    /// headers; TypeError or ValueError naming the entry for unusable arguments.
    #[expect(clippy::too_many_arguments, reason = "keyword-only Python bid inputs")]
    #[pyo3(signature=(date, program, *, bidder=None, prices=None, quantities=None, markups=None, complements=None, components=None, vat=None, sustainability=None, comments=None, discounts=None, section_discounts=None, section_amounts=None, not_offered=None, subitems=None, sub_complements=None))]
    fn prepare_bid(
        &self,
        py: Python<'_>,
        date: &str,
        program: &str,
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
    ) -> PyResult<conversion::Derivation> {
        let bid = bid_data(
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

    /// Prepare an X85 alternative bid from this X83 with new and modified items.
    ///
    /// Raises GaebError for inconsistent bid data, unknown item IDs and invalid
    /// statuses; TypeError or ValueError naming the entry for unusable arguments.
    #[expect(clippy::too_many_arguments, reason = "keyword-only Python bid inputs")]
    #[pyo3(signature=(date, program, *, statuses=None, permitted=false, reference_name=None, bidder=None, prices=None, quantities=None, markups=None, complements=None, components=None, vat=None, sustainability=None, comments=None, discounts=None, section_discounts=None, section_amounts=None, subitems=None, sub_complements=None))]
    fn prepare_alternative(
        &self,
        py: Python<'_>,
        date: &str,
        program: &str,
        statuses: Option<&Bound<'_, PyMapping>>,
        permitted: bool,
        reference_name: Option<String>,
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
        subitems: Option<&Bound<'_, PyMapping>>,
        sub_complements: Option<&Bound<'_, PyMapping>>,
    ) -> PyResult<conversion::Derivation> {
        let bid = bid_data(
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
        offer.statuses = value::per_item(statuses, "statuses", value::element)?;
        offer.permitted = permitted;
        offer.reference_name = reference_name;
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        let result = py
            .detach(|| self.view()?.prepare_alternative(&issue, &offer))
            .map_err(failure)?;
        conversion::derive(py, result)
    }

    /// Supply X82 estimates for this X81. Missing inputs remain open.
    ///
    /// Raises GaebError for ambiguous IDs, prices for the wrong item type and
    /// changed fixed quantities.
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
        prices: Option<&Bound<'_, PyMapping>>,
        markups: Option<&Bound<'_, PyMapping>>,
        quantities: Option<&Bound<'_, PyMapping>>,
    ) -> PyResult<conversion::Derivation> {
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        let mut estimate = gaeb::EstimateData::default();
        estimate.prices = pricing::amounts(prices, "prices")?;
        estimate.markups = pricing::amounts(markups, "markups")?;
        estimate.quantities = pricing::amounts(quantities, "quantities")?;
        let result = py
            .detach(|| self.view()?.prepare_estimate(&issue, &estimate))
            .map_err(failure)?;
        conversion::derive(py, result)
    }

    /// Award this X83 to the selected X84 or full X85 bid, issuing an X86.
    ///
    /// With ``reference=(name, main_bid)``, award a 3.1/3.2 difference X85
    /// against the named main X84. Raises GaebError for inconsistent bids and
    /// decisions unrelated to the invitation.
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
        alternatives: Option<&Bound<'_, PyMapping>>,
        provisional: Option<&Bound<'_, PyMapping>>,
        supplements: Option<&Bound<'_, PyMapping>>,
        reference: Option<(String, PyRef<'_, Document>)>,
    ) -> PyResult<conversion::Derivation> {
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        let mut award = gaeb::AwardData::default();
        award.contract_number = contract_number;
        award.contract_date = contract_date;
        award.owner = owner.map(Into::into);
        award.alternatives = value::per_item(alternatives, "alternatives", value::element)?;
        award.provisional = value::per_item(provisional, "provisional", value::element)?;
        award.supplements = value::per_item(supplements, "supplements", value::element)?;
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

    /// Request prices for selected X83 supplier articles in an X93.
    ///
    /// ``articles`` maps ``(item ID, article index)`` to a quantity or None.
    /// Raises GaebError for ambiguous or unknown articles and invalid issuer data.
    #[pyo3(signature=(date, program, *, number=None, articles=None))]
    fn prepare_inquiry(
        &self,
        py: Python<'_>,
        date: &str,
        program: &str,
        number: Option<String>,
        articles: Option<&Bound<'_, PyMapping>>,
    ) -> PyResult<conversion::Derivation> {
        let mut inquiry = gaeb::Inquiry::default();
        inquiry.number = number;
        // Extracting the article index can call Python's __index__.
        inquiry.articles = value::per_item(articles, "articles", |quantity, name| {
            if quantity.is_none() {
                Ok(None)
            } else {
                value::from_decimal(quantity, name).map(Some)
            }
        })?;
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        let result = py
            .detach(|| self.view()?.prepare_inquiry(&issue, &inquiry))
            .map_err(failure)?;
        conversion::derive(py, result)
    }

    /// Derive an X89 or X89B invoice (``phase``) from this X86.
    ///
    /// ``quantities`` maps contract item IDs to billed quantities; ``details``
    /// is an optional target-phase document supplying invoice details. Raises
    /// GaebError for invalid quantities, ambiguous or excluded IDs and
    /// incompatible details.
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
        quantities: Option<&Bound<'_, PyMapping>>,
        details: Option<&Document>,
    ) -> PyResult<conversion::Derivation> {
        let values = pricing::amounts(quantities, "quantities")?;
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        let result = py
            .detach(|| {
                self.view()?
                    .prepare_invoice(phase.parse()?, &issue, &values, details.map(|d| &d.0))
            })
            .map_err(failure)?;
        conversion::derive(py, result)
    }

    /// Recalculate an X84's net totals after discounts and lump sums.
    ///
    /// Returns ``(id, total)`` pairs: the X83 bill first, then its active
    /// categories in document order. Raises GaebError unless the X83/X84 pair
    /// matches with unique IDs and unambiguous adjustments.
    fn bid_totals(
        &self,
        py: Python<'_>,
        bid: &Document,
    ) -> PyResult<Vec<(String, Option<Py<PyAny>>)>> {
        wrap_amounts(py, py.detach(|| self.view()?.bid_totals(&bid.0)))
    }

    /// Recalculate X86 net amounts for selected items, surcharges and sections.
    ///
    /// Unselected alternatives and cancelled entries have no row. Raises
    /// GaebError unless amounts and identifiers are unambiguous.
    fn contract_amounts(&self, py: Python<'_>) -> PyResult<Vec<(String, Option<Py<PyAny>>)>> {
        wrap_amounts(py, py.detach(|| self.view()?.contract_amounts()))
    }

    /// Recalculate X86 net and gross values for each bill in document order.
    ///
    /// Raises GaebError unless amounts and identifiers are unambiguous.
    fn bill_totals(&self, py: Python<'_>) -> PyResult<Vec<BillTotal>> {
        let bills = py.detach(|| self.view()?.bill_totals()).map_err(failure)?;
        Ok(bills
            .into_iter()
            .map(|bill| BillTotal {
                id: bill.id,
                net: bill.net.as_ref().map(Amount::plain),
                gross: bill.gross.as_ref().map(Amount::plain),
            })
            .collect())
    }

    /// Compare an X86 ``contract`` with this X83 and the selected bid.
    ///
    /// With ``reference=(name, main_bid)``, check an award of a difference X85.
    /// Returns the findings; raises GaebError if the documents cannot be compared.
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
            .map(|v| diagnostics(&v))
        })
        .map_err(failure)
    }

    /// Import X52 calculation data into this X80.
    ///
    /// Replaces approaches per position and cost key, keeping unmentioned costs.
    /// Raises GaebError for inconsistent calculations, conflicting cost types
    /// and invalid headers.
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

    /// Check an X89 or X89B against this X86.
    ///
    /// Returns the findings; raises GaebError if the documents cannot be compared.
    fn check_invoice(&self, py: Python<'_>, reply: &Document) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.view()?
                .check_invoice(&reply.0)
                .map(|v| diagnostics(&v))
        })
        .map_err(failure)
    }

    /// Check X87 project and main-contract positions against this X86.
    ///
    /// Returns the findings; raises GaebError if the documents cannot be compared.
    fn check_confirmation(&self, py: Python<'_>, reply: &Document) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.view()?
                .check_confirmation(&reply.0)
                .map(|v| diagnostics(&v))
        })
        .map_err(failure)
    }

    /// Prepare a time-contract percentage bid X84Z for this X83Z.
    ///
    /// Raises GaebError for unrequested IDs, conflicting pricing levels and
    /// invalid bid values.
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
        percentages: Option<&Bound<'_, PyMapping>>,
        prices: Option<&Bound<'_, PyMapping>>,
        markups: Option<&Bound<'_, PyMapping>>,
    ) -> PyResult<conversion::Derivation> {
        let mut bid = gaeb::TimeBid::default();
        bid.time = time;
        bid.program_name = program_name;
        bid.bid_date = bid_date;
        bid.bidder = bidder.map(Into::into);
        bid.percentages = pricing::amounts(percentages, "percentages")?;
        bid.prices = pricing::amounts(prices, "prices")?;
        bid.markups = pricing::amounts(markups, "markups")?;
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        let result = py
            .detach(|| self.view()?.prepare_time_bid(&issue, &bid))
            .map_err(failure)?;
        conversion::derive(py, result)
    }

    /// Check an X84Z against this X83Z.
    ///
    /// Returns the findings; raises GaebError if the documents cannot be compared.
    fn check_time_bid(&self, py: Python<'_>, bid: &Document) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| self.view()?.check_time_bid(&bid.0).map(|v| diagnostics(&v)))
            .map_err(failure)
    }

    /// Combine this X83Z with the selected X84Z into the framework agreement X86ZR.
    ///
    /// Raises GaebError for inconsistent offers and invalid dates or metadata.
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

    /// Check an X86ZR against this X83Z and the successful X84Z.
    ///
    /// Returns the findings; raises GaebError if the documents cannot be compared.
    fn check_time_award(
        &self,
        py: Python<'_>,
        bid: &Document,
        contract: &Document,
    ) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.view()?
                .check_time_award(&bid.0, &contract.0)
                .map(|v| diagnostics(&v))
        })
        .map_err(failure)
    }

    /// Issue an X86ZE call-off for selected services under this framework.
    ///
    /// Raises GaebError for inconsistent service IDs, references, values and
    /// dates; TypeError naming the entry for wrong ``sites`` or ``lines``.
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
        sites: Option<Vec<Bound<'_, PyAny>>>,
        lines: Option<Vec<Bound<'_, PyAny>>>,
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
            .enumerate()
            .map(|(n, site)| {
                Ok(value::instance::<bids::Bidder>(&site, &format!("sites[{n}]"))?.into())
            })
            .collect::<PyResult<_>>()?;
        order.lines = lines
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(n, line)| {
                Ok(
                    value::instance::<pricing::CallOffLine>(&line, &format!("lines[{n}]"))?
                        .0
                        .clone(),
                )
            })
            .collect::<PyResult<_>>()?;
        let issue = gaeb::IssueData::try_new(date, program, None).map_err(failure)?;
        let result = py
            .detach(|| self.view()?.prepare_call_off(&issue, &order))
            .map_err(failure)?;
        conversion::derive(py, result)
    }

    /// Check an X86ZE call-off against this X86 or X86ZR framework.
    ///
    /// Returns the findings; raises GaebError if the documents cannot be compared.
    fn check_call_off(&self, py: Python<'_>, order: &Document) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.view()?
                .check_call_off(&order.0)
                .map(|v| diagnostics(&v))
        })
        .map_err(failure)
    }

    /// Check a full or difference X85 against this X83 by position number.
    ///
    /// Returns the findings; raises GaebError if the documents cannot be compared.
    fn check_alternative(&self, py: Python<'_>, bid: &Document) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.view()?
                .check_alternative(&bid.0)
                .map(|v| diagnostics(&v))
        })
        .map_err(failure)
    }

    /// Check a difference X85 and its expected main bid name against this X83.
    ///
    /// Returns the findings; raises GaebError if the documents cannot be compared.
    fn check_difference_bid(
        &self,
        py: Python<'_>,
        bid: &Document,
        reference_name: &str,
    ) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.view()?
                .check_difference_bid(&bid.0, reference_name)
                .map(|v| diagnostics(&v))
        })
        .map_err(failure)
    }

    /// Compare an X84 with this X83; findings refer to the bid.
    ///
    /// Schema validity is checked separately. Raises GaebError for an
    /// incompatible profile or an ambiguous bill.
    fn check_bid(&self, py: Python<'_>, bid: &Document) -> PyResult<Vec<Diagnostic>> {
        bids::check(py, self, bid)
    }

    /// Compare item prices across X84 bids, one column per bid in input order.
    ///
    /// Prices are recalculated; category discounts and taxes are excluded.
    /// Raises GaebError for the first mismatch in the bid terms.
    fn compare_bids(&self, py: Python<'_>, bids: Vec<Py<Document>>) -> PyResult<Vec<bids::BidRow>> {
        bids::compare(py, self, bids)
    }

    /// Issue an invoice (``phase``) without positions.
    ///
    /// ``details`` supplies the invoice details and amounts. Raises GaebError
    /// for incompatible details and for X89B if the contract has a bill.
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

    /// Create an ordinary position with a short description for this profile.
    ///
    /// Raises GaebError for unsupported fields and invalid identifiers,
    /// quantities or units.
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
        let qty = value::from_decimal(quantity, "quantity")?;
        let mut data = gaeb::ItemData::new(id, number, &qty, unit, short_text);
        data.index = index;
        py.detach(|| self.view()?.item(data))
            .map(editor::BillEntry)
            .map_err(failure)
    }

    /// Create an empty category with its local OZ part and label.
    ///
    /// Raises GaebError for invalid IDs or OZ parts.
    #[pyo3(signature = (id, *, number, label))]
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

    /// Start an independent working copy validated against ``schema``.
    ///
    /// Raises GaebError if the document cannot be edited.
    fn editor(&self, py: Python<'_>, schema: &Schema) -> PyResult<editor::Editor> {
        py.detach(|| Ok(self.view()?.editor(schema.0.clone())))
            .map(editor::Editor::new)
            .map_err(failure)
    }

    /// Check an X31 against this bill and any embedded takeoffs by position.
    ///
    /// Returns the findings; raises GaebError if the documents cannot be compared.
    fn check_measurements(&self, py: Python<'_>, reply: &Document) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.view()?
                .check_measurements(&reply.0)
                .map(|v| diagnostics(&v))
        })
        .map_err(failure)
    }

    /// Extract an X31 from embedded measurements.
    ///
    /// Supply the REB ``method`` (such as ``'REB23003-2009'``) only when the
    /// source lacks it. Raises GaebError for incompatible phases, conflicting
    /// methods and unreadable bills.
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

    /// Evaluate REB 23.003 takeoffs, without resolving image paths.
    ///
    /// Raises GaebError for unsupported methods, invalid rows, undefined
    /// calculations and circular references.
    fn measurements(&self, py: Python<'_>) -> PyResult<Vec<measurements::Measurement>> {
        let values = py.detach(|| self.view()?.measurements()).map_err(failure)?;
        Ok(measurements::wrap(values))
    }

    /// Compute the unit-price total per item ID, in source order.
    ///
    /// Categories are not summed. Raises GaebError if the identity is ambiguous
    /// or an item lacks its ID.
    fn item_amounts(&self, py: Python<'_>) -> PyResult<Vec<(String, Option<Py<PyAny>>)>> {
        wrap_amounts(py, py.detach(|| self.view()?.item_amounts()))
    }

    /// Match the items of this document and ``other`` and compare their totals.
    ///
    /// Raises GaebError for duplicate keys, ambiguous references and
    /// conflicting currencies.
    fn reconcile_items(&self, py: Python<'_>, other: &Document) -> PyResult<Vec<Reconciliation>> {
        let rows = py
            .detach(|| self.view()?.reconcile_items(&other.0))
            .map_err(failure)?;
        Ok(wrap_reconciliation(rows))
    }

    /// Resolve the cost approaches in document order.
    ///
    /// Raises GaebError for missing identifiers, unresolved units and malformed
    /// numbers.
    fn cost_approaches(&self, py: Python<'_>) -> PyResult<Vec<CostApproach>> {
        let entries = py
            .detach(|| self.view()?.cost_approaches())
            .map_err(failure)?;
        Ok(models::costs(entries))
    }

    /// Check an X52 calculation against this bill; findings refer to the X52.
    ///
    /// Raises GaebError if the documents cannot be compared.
    fn check_calculation(
        &self,
        py: Python<'_>,
        calculation: &Document,
    ) -> PyResult<Vec<Diagnostic>> {
        py.detach(|| {
            self.view()?
                .check_calculation(&calculation.0)
                .map(|v| diagnostics(&v))
        })
        .map_err(failure)
    }
}
