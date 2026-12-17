//! Derivation of a follow-up phase document from its source, with open inputs and losses.
//!
//! `crate::transition` decides which phase may follow which, and the submodules write each route's content.
mod alternative;
mod bid;
mod billing;
mod calculation;
mod call_off;
mod contract;
mod derive;
mod difference;
mod estimate;
mod framework;
mod inquiry;
mod resolution;
mod supplement;
mod supplier;
mod takeoff;
mod tender;
mod time;
use crate::{
    AwardData, BidData, Diagnostic, Document, IssueData, Loss, OrderReply, Purchase,
    transition::{self, Strategy, Transition},
};

/// A document for another exchange phase and outstanding issuer input.
///
/// Most routes build a new document from the source's GAEB content, as
/// [`losses`](Self::losses) reports. Content that a route replaces or omits by
/// its exchange rules, such as prices in a tender, is not a loss.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Derivation {
    /// New document, independent of its source.
    pub document: Document,
    /// Source content the new document does not carry, in source order:
    /// processing instructions and elements and attributes outside the GAEB
    /// namespace or unknown to the target schema. Comments and spelling such
    /// as the encoding, the XML declaration or CDATA sections are not content
    /// (Canonical XML 2.0 without comments) and are never reported.
    pub losses: Vec<Loss>,
    /// Missing fields, with locations in the source.
    pub open: Vec<Diagnostic>,
}

fn calendar(value: &str) -> bool {
    crate::IssueDate::parse(value).is_some()
}

enum Input<'a> {
    None,
    Invoice(billing::Inputs<'a>),
    Bid(&'a BidData),
    Alternative(&'a crate::AlternativeData),
    TimeBid(&'a crate::TimeBid),
    Order(&'a OrderReply),
    Inquiry(&'a crate::Inquiry),
    Purchase(&'a Purchase),
    Supplement(&'a std::collections::BTreeSet<String>),
    Contract(&'a Document, &'a AwardData),
    Framework(&'a Document, &'a crate::TimeAward),
    CallOff(&'a crate::CallOff),
    Estimate(&'a crate::EstimateData),
    Takeoff(Option<&'a str>),
}

impl crate::Translated<'_, crate::central::Order> {
    /// Prepare an X94 quotation or X97 confirmation from an X93 or X96.
    ///
    /// # Errors
    /// Rejects unknown item IDs, conflicting terms and invalid headers or prices.
    pub fn prepare_order_reply(
        &self,
        data: &IssueData<'_>,
        reply: &OrderReply,
    ) -> Result<Derivation, crate::Error> {
        let (target, _) = transition::supplier(self.source.identified()?.phase.as_str())
            .ok_or_else(|| {
                Diagnostic::unlocated(
                    "phase.transition",
                    "expected an inquiry or order (GAEB 3.1 §7.1, 3.2–3.4 §9.1)",
                )
            })?;
        self.source
            .project(self.source.route(target)?, data, Input::Order(reply))
            .map_err(Into::into)
    }

    /// Order X94 items or request a delivery from an X96 call order.
    /// A delivery requires explicit quantities and retains the agreed prices.
    ///
    /// # Errors
    /// Rejects unavailable items, unknown IDs, invalid quantities and invalid headers.
    pub fn prepare_purchase(
        &self,
        data: &IssueData<'_>,
        purchase: &Purchase,
    ) -> Result<Derivation, crate::Error> {
        self.source
            .transfer(transition::PURCHASE, data, Input::Purchase(purchase))
    }
}

impl crate::Translated<'_, crate::central::Award> {
    /// Derive an X84 from this X83, retaining the invitation's award key.
    ///
    /// # Errors
    /// Rejects invalid item IDs, attempts to change fixed quantities and invalid headers.
    pub fn prepare_bid(
        &self,
        data: &IssueData<'_>,
        bid: &BidData,
    ) -> Result<Derivation, crate::Error> {
        self.source.transfer(transition::BID, data, Input::Bid(bid))
    }

    /// Award this X83 to the selected X84 or full X85 (GAEB 3.1 §4.3, 3.2–3.4 §3.3).
    ///
    /// # Errors
    /// Rejects inconsistent bids and decisions unrelated to the invitation.
    pub fn award_bid(
        &self,
        data: &IssueData<'_>,
        bid: &Document,
        award: &AwardData,
    ) -> Result<Derivation, crate::Error> {
        let route = self.source.authorize(transition::CONTRACT)?;
        if let Some(issue) = self.source.check_selected(bid)?.into_iter().next() {
            return Err(issue.into());
        }
        self.source
            .contract_terms(bid)?
            .project(route, data, Input::Contract(bid, award))
            .map_err(Into::into)
    }
}

impl Document {
    /// Derive a follow-up document and report outstanding inputs.
    ///
    /// # Errors
    /// Rejects unsupported routes, ambiguous editions and invalid issuer data.
    pub fn derive(
        &self,
        phase: crate::Phase,
        data: &IssueData<'_>,
    ) -> Result<Derivation, crate::Error> {
        let route = self.route(phase.as_str())?;
        let input = match route.strategy {
            Strategy::Bid => Input::Bid(&BidData::default()),
            Strategy::Alternative => Input::Alternative(&crate::AlternativeData::default()),
            Strategy::TimeBid => Input::TimeBid(&crate::TimeBid::default()),
            Strategy::Supplier(_) => Input::Order(&OrderReply::default()),
            Strategy::Purchase => Input::Purchase(&Purchase::default()),
            Strategy::Invoice => Input::Invoice(billing::Inputs::default()),
            Strategy::Inquiry => Input::Inquiry(&crate::Inquiry::default()),
            Strategy::CallOff => Input::CallOff(&crate::CallOff::default()),
            Strategy::Estimate => Input::Estimate(&crate::EstimateData::default()),
            Strategy::Takeoff => Input::Takeoff(None),
            Strategy::Invitation { supplement: true } => {
                Input::Supplement(&std::collections::BTreeSet::new())
            }
            Strategy::Calculation => return Err(calculation::missing_bill().into()),
            Strategy::TimeAward(_)
            | Strategy::Contract(_)
            | Strategy::Invitation { supplement: false }
            | Strategy::ContractBid
            | Strategy::Confirmation => Input::None,
        };
        self.project(route, data, input).map_err(Into::into)
    }

    fn route(&self, phase: &str) -> Result<&'static Transition, Diagnostic> {
        let profile = self.identified()?;
        transition::find(profile.phase.as_str(), phase).ok_or_else(|| {
            Diagnostic::unlocated(
                "phase.transition",
                transition::rejection(profile.phase.as_str(), phase),
            )
        })
    }

    fn authorize(&self, route: &'static Transition) -> Result<&'static Transition, Diagnostic> {
        let source = self.identified()?.phase.as_str();
        if !route.accepts(source) {
            return Err(Diagnostic::unlocated(
                "phase.transition",
                route.rejection(source),
            ));
        }
        Ok(route)
    }

    fn transfer(
        &self,
        route: &'static Transition,
        data: &IssueData<'_>,
        input: Input<'_>,
    ) -> Result<Derivation, crate::Error> {
        self.project(self.authorize(route)?, data, input)
            .map_err(Into::into)
    }

    fn project(
        &self,
        route: &'static Transition,
        data: &IssueData<'_>,
        input: Input<'_>,
    ) -> Result<Derivation, Diagnostic> {
        if matches!(
            route.strategy,
            Strategy::Invitation { supplement: false } | Strategy::ContractBid
        ) && matches!(input, Input::None)
        {
            return self.invitation(route, data);
        }
        match (&route.strategy, input) {
            (Strategy::Confirmation, Input::None) => self.confirmation(route, data),
            (Strategy::Estimate, Input::Estimate(estimate)) => self.estimate(route, data, estimate),
            (Strategy::Bid, Input::Bid(bid)) => self.bid(route, data, bid),
            (Strategy::Purchase, Input::Purchase(purchase)) => self.purchase(route, data, purchase),
            (Strategy::Supplier(exchange), Input::Order(reply)) => {
                self.supplier(route, data, *exchange, reply)
            }
            (Strategy::Inquiry, Input::Inquiry(inquiry)) => self.inquiry(route, data, inquiry),
            (Strategy::Invoice, Input::Invoice(billing)) => self.invoice(route, data, billing),
            (Strategy::Takeoff, Input::Takeoff(method)) => self.takeoff(route, data, method),
            (Strategy::CallOff, Input::CallOff(order)) => self.call_off(route, data, order),
            (Strategy::TimeAward(selection), Input::Framework(bid, terms)) => {
                self.time_award(route, data, selection.missing, Some((bid, terms)))
            }
            (Strategy::TimeAward(selection), Input::None) => {
                self.time_award(route, data, selection.missing, None)
            }
            (Strategy::TimeBid, Input::TimeBid(bid)) => self.time_bid(route, data, bid),
            (Strategy::Invitation { supplement: true }, Input::Supplement(items)) => {
                self.supplement(route, data, items)
            }
            (Strategy::Alternative, Input::Alternative(offer)) => {
                self.alternative(route, data, offer)
            }
            (Strategy::Contract(_), Input::Contract(bid, award)) => {
                self.contract(route, data, bid, award)
            }
            (Strategy::Contract(selection), Input::None) => {
                self.unselected(route, data, selection.missing)
            }
            _ => Err(Diagnostic::unlocated(
                "phase.input",
                "inputs do not match transition",
            )),
        }
    }
}

impl Document {
    // GAEB 3.1 §4.3, 3.2–3.4 §3.3: the X83 invitation of an X81 or X82, and
    // BVBS AVA 3.3 §§3.3–3.4 the X83 and X84 an X86 represents.
    fn invitation(
        &self,
        route: &'static Transition,
        data: &IssueData<'_>,
    ) -> Result<Derivation, Diagnostic> {
        let mut derive = derive::Derive::new(self, route, data)?;
        // Which categories are unselected is read before the transfer drops
        // the fields that tell.
        derive.zero_unselected();
        derive.transfer();
        derive.clear_answers();
        derive.header(None, None)?;
        derive.award_phase()?;
        derive.finish()
    }
}

impl Document {
    // GAEB 3.1 §4.3, 3.2–3.4 §3.3: the X87 confirmation of an X86 contract.
    fn confirmation(
        &self,
        route: &'static Transition,
        data: &IssueData<'_>,
    ) -> Result<Derivation, Diagnostic> {
        let mut derive = derive::Derive::new(self, route, data)?;
        derive.keep_key()?;
        derive.transfer();
        derive.header(None, None)?;
        derive.complete_surcharges();
        derive.award_phase()?;
        derive.finish()
    }

    // An X86 before an offer is selected: the contract to be, with the
    // selection open.
    fn unselected(
        &self,
        route: &'static Transition,
        data: &IssueData<'_>,
        missing: &str,
    ) -> Result<Derivation, Diagnostic> {
        let mut derive = derive::Derive::new(self, route, data)?;
        derive.keep_key()?;
        let root = self
            .central()
            .map_or_else(Default::default, |r| r.element().1.at());
        let selection = self.at(crate::At::of(root), "phase.bid", missing.into());
        derive.open.push(selection);
        derive.transfer();
        derive.header(None, None)?;
        derive.award_phase()?;
        derive.finish()
    }
}
