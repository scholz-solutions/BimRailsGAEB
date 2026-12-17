//! The operations `Translated<Award>` offers on invitations and bids: each
//! reads the bills with `award::read`, runs the checks and calculations of
//! `crate::award` and says where in the document their findings are.
mod acceptance;
pub(in crate::translator) mod confirmation;
use crate::{
    BidRow, Diagnostic, Document, Phase,
    award::{self, Award, Term, read::ambiguous},
    generated::central,
};

// A decimal field of the XSDs is a number; any other field is text.
fn term(name: &str, value: String) -> Term {
    crate::generated::central::DECIMALS
        .iter()
        .any(|&(_, field)| field == name)
        .then(|| crate::Decimal::parse(&value))
        .flatten()
        .map_or(Term::Text(value), Term::Number)
}

fn check_prices(lines: &award::IndependentPrices<'_>) -> award::bid_amounts::Check {
    if lines.distinct() < 1024 {
        return lines.check(0..lines.len());
    }
    let middle = lines.len() / 2;
    let (tail, mut issues) = super::parallel::both(
        || lines.check(middle..lines.len()),
        || lines.check(0..middle),
    );
    issues.merge(tail);
    issues
}

fn matching<'a>(request: &Award<'_>, bid: &'a Document) -> Result<Award<'a>, Diagnostic> {
    let response = bid.bid_model(Phase::X84)?;
    if let Some(issue) = award::check_terms(request, &response).into_iter().next() {
        return Err(bid.diagnostic(issue));
    }
    Ok(response)
}

impl crate::Translated<'_, crate::central::Award> {
    /// Compare an X84 with this X83. Diagnostics refer to the response.
    /// Check schema validity and single-document rules separately.
    ///
    /// # Errors
    /// Returns an error for an incompatible profile or an ambiguous source bill.
    pub fn check_bid(&self, bid: &Document) -> Result<Vec<Diagnostic>, crate::Error> {
        let request = &self.source.bid_model(Phase::X83)?;
        let response = &bid.bid_model(Phase::X84)?;
        let issues = bid.report(award::check_bid(request, response, check_prices));
        Ok(Document::with_header(issues, bid, &[self.source]))
    }

    /// Compare item prices across X84 bids using this X83 as the basis.
    /// Columns follow input order. Category discounts and taxes are excluded.
    ///
    /// # Errors
    /// Returns the first mismatch in the bid terms or a projection error.
    /// Prices are recalculated. Use [`Self::check_bid`] to check declared amounts.
    pub fn compare_bids(&self, bids: &[&Document]) -> Result<Vec<BidRow>, crate::Error> {
        let request = &self.source.bid_model(Phase::X83)?;
        let responses = bids
            .iter()
            .map(|bid| matching(request, bid))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(award::comparison(request, &responses))
    }
}

impl Document {
    pub(super) fn bid_model(&self, phase: Phase) -> Result<Award<'_>, Diagnostic> {
        if matches!(phase, Phase::X83 | Phase::X84 | Phase::X85)
            && self.profile().is_some_and(|p| p.phase == phase)
        {
            let model = self.award_model()?;
            if phase == Phase::X83
                && let Some((at, message)) = ambiguous(&model)
            {
                return Err(self.at(at, "gaeb.duplicate", message.into()));
            }
            return Ok(model);
        }
        Err(Diagnostic::unlocated(
            "gaeb.phase",
            format!("expected X{phase}"),
        ))
    }
}

pub(super) mod totals;

impl<'a> crate::Translated<'a, central::Award> {
    /// Project name, from `PrjInfo/NamePrj`.
    ///
    /// # Errors
    /// Returns the projection error of a bill that cannot be read.
    pub fn project(&self) -> Result<Option<&'a str>, crate::Error> {
        Ok(self.source.award_model()?.project())
    }

    /// Project identifier, from `PrjInfo/PrjID`.
    ///
    /// # Errors
    /// Returns the projection error of a bill that cannot be read.
    pub fn project_id(&self) -> Result<Option<&'a str>, crate::Error> {
        Ok(self.source.award_model()?.project_id())
    }

    /// Currency of the bill, from `AwardInfo/Cur`.
    ///
    /// # Errors
    /// Returns the projection error of a bill that cannot be read.
    pub fn currency(&self) -> Result<Option<&'a str>, crate::Error> {
        Ok(self.source.award_model()?.currency())
    }

    /// Name of the bill as supplied by the issuing party.
    ///
    /// # Errors
    /// Returns the projection error of a bill that cannot be read.
    pub fn name(&self) -> Result<Option<&'a str>, crate::Error> {
        Ok(self.source.award_model()?.name())
    }

    /// Declared quantities, unit prices and totals in bill order.
    ///
    /// # Errors
    /// Returns the projection error of a bill that cannot be read.
    pub fn lines(&self) -> Result<Vec<crate::Line<'a>>, crate::Error> {
        Ok(self.source.award_model()?.lines().collect())
    }

    /// Position numbers, including surcharges, in bill order.
    ///
    /// # Errors
    /// Returns the projection error of a bill that cannot be read.
    pub fn positions(&self) -> Result<Vec<crate::PositionNumber>, crate::Error> {
        Ok(self.source.award_model()?.positions().cloned().collect())
    }
}
