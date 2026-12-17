//! Checks the declared totals, VAT amounts and gross sums of each section of a bid.
//! Sums come from rounded item contributions in `totals::Amounts`; a `Section` is what a bill
//! or a category states in its `tgTotals` (GAEB 3.2 §4.6.16, 3.3/3.4 §4.6.17).
use super::{Award, Issue, Offer, totals::Amounts};
use crate::rules::generated as r;
use crate::{
    At, Decimal,
    bill::section,
    generated::central::{self, Element},
    pricing::Adjustment,
};
use bigdecimal::BigDecimal;

#[derive(Clone, Debug)]
pub(crate) struct Part {
    pub rate: Decimal,
    pub net: Decimal,
    pub net_at: crate::At,
    pub amount: Decimal,
    pub at: crate::At,
}

#[derive(Clone, Debug)]
pub(crate) struct Section {
    pub id: Option<String>,
    pub offset: usize,
    pub first: usize,
    pub parent: Option<usize>,
    pub active: bool,
    pub total: Option<(crate::At, Decimal)>,
    pub after: Option<(crate::At, Decimal)>,
    pub net: Option<(crate::At, Decimal)>,
    pub adjustment: Option<Adjustment>,
    pub vat: Option<Decimal>,
    pub tax: Option<(crate::At, Decimal)>,
    pub gross: Option<(crate::At, Decimal)>,
    pub parts: Vec<Option<Part>>,
}

impl Section {
    fn check(&self, sums: &mut Amounts, errors: &mut Vec<Issue>) {
        if sums.incomplete {
            return;
        }
        let amount = sums.net.clone();
        if let Some(adjustment) = &self.adjustment {
            sums.adjust(adjustment);
        }
        let net = &sums.net;
        for (declared, actual) in [(&self.total, &amount), (&self.after, net), (&self.net, net)] {
            if let Some((at, value)) = declared
                && value.value() != actual
            {
                errors.push(Issue::found(
                    *at,
                    &r::BID_TOTAL,
                    "declared sum differs from rounded bid contributions",
                ));
            }
        }
        if self.tax.is_some() || self.gross.is_some() || !self.parts.is_empty() {
            self.check_tax(sums, errors);
        }
    }

    #[expect(
        clippy::arithmetic_side_effects,
        reason = "Net, tax and gross are arbitrary precision decimals with currency scales"
    )]
    fn check_tax(&self, sums: &Amounts, errors: &mut Vec<Issue>) {
        let gross = if self.parts.is_empty() {
            sums.gross()
        } else {
            let split = self.split_gross(sums, errors);
            sums.gross().or(split)
        };
        // §2.1.2: even without a rate, a stated VAT amount fixes the gross.
        let Some(gross) = gross.or_else(|| Some(&sums.net + self.tax.as_ref()?.1.value())) else {
            return;
        };
        if let Some((at, value)) = &self.tax
            && value.value() != &(&gross - &sums.net)
        {
            errors.push(Issue::found(
                *at,
                &r::BID_VAT,
                "VAT amount differs from tax on adjusted net",
            ));
        }
        if let Some((at, value)) = &self.gross
            && value.value() != &gross
        {
            errors.push(Issue::found(
                *at,
                &r::BID_GROSS,
                "gross differs from adjusted net plus VAT",
            ));
        }
    }

    // tgVATPart gives explicit net shares for multiple rates even if no bill rate is stated.
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "Arbitrary precision sums of net amounts and rounded taxes"
    )]
    fn split_gross(&self, sums: &Amounts, errors: &mut Vec<Issue>) -> Option<BigDecimal> {
        let net = &sums.net;
        let mut covered = BigDecimal::from(0);
        let mut gross = net.clone();
        for part in self.parts.iter().flatten() {
            // tgVATPart/TotalNetPart includes every adjusted item at VATPcnt.
            if let Some(base) = sums.vat_basis(&part.rate)
                && &base != part.net.value()
            {
                errors.push(Issue::found(
                    part.net_at,
                    &r::BID_VAT_BASE,
                    "declared tax base differs from the adjusted sum for this VAT rate",
                ));
            }
            let tax = crate::pricing::surcharge(part.net.value(), &part.rate, None);
            if part.amount.value() != &tax {
                errors.push(Issue::found(
                    part.at,
                    &r::BID_VAT,
                    "VAT amount differs from tax on TotalNetPart",
                ));
            }
            covered += part.net.value();
            gross += tax;
        }
        (&covered == net && self.parts.iter().all(Option::is_some)).then_some(gross)
    }
}

pub(crate) struct Check {
    pub issues: Vec<Issue>,
    sums: Vec<Amounts>,
    mixed_markup: bool,
    section: usize,
}

impl Check {
    pub(super) fn new(bid: &Award) -> Self {
        let taxes = bid
            .sections
            .iter()
            .any(|s| s.tax.is_some() || s.gross.is_some() || !s.parts.is_empty());
        let default = bid
            .sections
            .first()
            .and_then(|s| s.vat.as_ref())
            .map(Decimal::value);
        let mixed_markup = taxes
            && bid.layout.surcharges
            && (bid
                .sections
                .iter()
                .any(|s| s.vat.as_ref().map(Decimal::value) != default)
                || bid
                    .amounts
                    .iter()
                    .filter_map(|line| line.vat.as_ref())
                    .any(|v| Some(v.value()) != default));
        Self {
            issues: Vec::new(),
            mixed_markup,
            sums: bid
                .sections
                .iter()
                .map(|_| {
                    if taxes {
                        Amounts::default()
                    } else {
                        Amounts::net_only()
                    }
                })
                .collect(),
            section: 0,
        }
    }

    // X84 tgBoQBody selects subcategories or an item list. Every line therefore
    // belongs to the last section that started at or before its position.
    #[expect(
        clippy::arithmetic_side_effects,
        clippy::indexing_slicing,
        reason = "One sum per section including root, cursor advances only to existing sections and item indices come from the aligned bid"
    )]
    pub(super) fn add(&mut self, bid: &Award, index: usize, offer: &Offer) {
        while bid
            .sections
            .get(self.section + 1)
            .is_some_and(|s| s.first <= index)
        {
            self.section += 1;
        }
        let sum = &mut self.sums[self.section];
        let Some(value) = offer.summand() else {
            sum.incomplete = true;
            return;
        };
        // tgItem/VAT inherits the enclosing rate. tgMarkupItem has no VAT
        // field, so the rate of a cross-category surcharge may be ambiguous.
        let rate = if self.mixed_markup && bid.positions[index].markup.is_some() {
            None
        } else {
            bid.amounts[index]
                .vat
                .as_ref()
                .or(bid.sections[self.section].vat.as_ref())
        };
        sum.add(rate, value);
    }

    pub(crate) fn merge(&mut self, other: Self) {
        self.issues.extend(other.issues);
        for (sum, part) in self.sums.iter_mut().zip(other.sums) {
            sum.merge(part);
        }
    }

    #[expect(
        clippy::indexing_slicing,
        reason = "Section sums mirror the tree and parents are recorded before their children"
    )]
    pub(super) fn finish(mut self, request: &Award, bid: &Award) -> Vec<Issue> {
        if request.categories == bid.categories {
            for (i, (source, reply)) in request.sections.iter().zip(&bid.sections).enumerate().rev()
            {
                if !source.active {
                    continue;
                }
                let mut sums = std::mem::take(&mut self.sums[i]);
                reply.check(&mut sums, &mut self.issues);
                if let Some(parent) = source.parent {
                    self.sums[parent].merge(sums);
                }
            }
        }
        self.issues
    }
}

fn vat_part(part: &central::VATPart) -> Option<Part> {
    Some(Part {
        rate: part.vat_pcnt.clone()?,
        net: part.total_net_part.clone()?,
        net_at: At::child(part.at, "TotalNetPart"),
        amount: part.vat_amount.clone()?,
        at: At::child(part.at, "VATAmount"),
    })
}

/// What a bill or a category of a bid states on its totals.
pub(super) fn section(
    element: Element<'_>,
    first: usize,
    parent: Option<usize>,
    inherited: Option<&Decimal>,
    dropped: bool,
) -> Section {
    let header = section::totals(element);
    let value = |name: &'static str, field: fn(&central::Totals) -> Option<&Decimal>| {
        let totals = header?;
        Some((At::child(totals.at, name), field(totals)?.clone()))
    };
    Section {
        id: section::id(element).map(str::to_owned),
        offset: element.at().start(),
        first,
        parent,
        active: !dropped,
        total: value("Total", |t| t.total.as_ref()),
        after: value("TotAfterDisc", |t| t.tot_after_disc.as_ref()),
        net: value("TotalNet", |t| t.total_net.as_ref()),
        vat: header
            .and_then(|t| t.vat.clone())
            .or_else(|| inherited.cloned()),
        tax: value("VATAmount", |t| t.vat_amount.as_ref()),
        gross: value("TotalGross", |t| t.total_gross.as_ref()),
        parts: header
            .into_iter()
            .flat_map(|t| &t.vat_part)
            .map(vat_part)
            .collect(),
        adjustment: header.and_then(|t| section::adjustment(t).ok().flatten()),
    }
}
