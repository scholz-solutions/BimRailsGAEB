//! Validates `BidData` against an invitation and computes the `Plan` for an X84 or X85 bid.
//! The plan holds prices, texts, totals and VAT by source offset, and the inputs still missing.
use crate::Phase;
mod sections;
mod subitems;
use super::{Award, Issue, Offer, Position, contract::Prices, priced_offer};
use crate::{
    Decimal,
    pricing::{Basis, PriceTerms},
    rules::{RuleContext, generated as r},
};
use bigdecimal::BigDecimal;
use std::collections::{BTreeMap, BTreeSet, HashMap};
pub use subitems::SubBid;

/// Bidder's address for the X84 contractor block.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Bidder {
    /// Address/Name1.
    pub name: String,
    /// Street and house number.
    pub street: String,
    /// Postal code, including leading zeros.
    pub postal_code: String,
    /// City.
    pub city: String,
}

/// Bidder inputs keyed by the invitation's original XML identifiers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct BidData {
    /// Contractor supplied by the bidder.
    pub bidder: Option<Bidder>,
    /// Uniform VAT percentage for the bill, e.g. 19 for 19 %.
    pub vat: Option<Decimal>,
    /// Item IDs explicitly declined in X84 (GAEB 3.2 §4.6.3, 3.3/3.4 §4.6.4).
    pub not_offered: BTreeSet<String>,
    /// Unit prices.
    pub prices: BTreeMap<String, Decimal>,
    /// Slots 1–6 in order. A gap is distinct from an explicit zero.
    pub components: BTreeMap<String, Vec<Option<Decimal>>>,
    /// Subdescriptions keyed by (item ID, `SubDNo`).
    pub subitems: BTreeMap<(String, u8), SubBid>,
    /// Quantities requested via `QtyTBD`.
    pub quantities: BTreeMap<String, Decimal>,
    /// Surcharge percentages for markup items.
    pub markups: BTreeMap<String, Decimal>,
    /// Signed percentage discounts on items and surcharges. A negative rate adds to the amount.
    pub discounts: BTreeMap<String, Decimal>,
    /// Signed percentage discounts keyed by `BoQCtgy` or `BoQ` ID. Negative rates add a surcharge.
    pub section_discounts: BTreeMap<String, Decimal>,
    /// Absolute discounts in bill currency. Mutually exclusive with `section_discounts` per ID.
    pub section_amounts: BTreeMap<String, Decimal>,
    /// GAEB 3.4 §11.1.2, keyed by (item ID, indicator key).
    pub sustainability: BTreeMap<(String, String), crate::Indicator>,
    /// Ordered plain-text comments per item ID, permitted by X83 `BidCommPerm`.
    pub comments: BTreeMap<String, Vec<String>>,
    /// Bidder text by (item, `Remark` or `PerfDescr` ID, requested `MarkLbl`).
    /// A `Description` ID also identifies a field. An item ID addresses its own
    /// label first, then a unique label in its subdescriptions.
    pub complements: BTreeMap<(String, String), String>,
    /// Bidder text by (item ID, `SubDNo`, requested `MarkLbl`).
    pub sub_complements: BTreeMap<(String, u8, String), String>,
}

pub(crate) struct Line {
    pub offer: Offer,
    pub components: Vec<Option<Decimal>>,
    pub base: Option<BigDecimal>,
    pub discount: Option<Decimal>,
    pub free: bool,
    pub unit_only: bool,
    pub texts: Vec<(String, String)>,
}

pub(crate) struct Vat {
    pub rate: Decimal,
    pub amount: Decimal,
    pub gross: Decimal,
}

#[derive(Default)]
pub(crate) struct Plan {
    pub vat: Option<Vat>,
    pub comments: HashMap<usize, Vec<String>>,
    pub indicators: HashMap<usize, Vec<super::sustainability::Answer>>,
    pub lines: HashMap<usize, Line>,
    pub subitems: HashMap<usize, SubBid>,
    pub descriptions: HashMap<usize, Vec<(String, String)>>,
    pub totals: HashMap<Vec<String>, sections::SectionTotal>,
    pub open: Vec<Issue>,
}

const BID: &str = "GAEB 3.1 §4.3 and DA84, 3.2–3.4 §3.3, X84 Item and MarkupItem";

// The six component slots of a bidder's list.
fn slots(components: &[Option<Decimal>]) -> [Option<&Decimal>; 6] {
    std::array::from_fn(|i| components.get(i).and_then(Option::as_ref))
}

fn declined<'a>(
    position: &Position,
    id: &str,
    data: &BidData,
    profile: RuleContext,
) -> Result<PriceTerms<'a>, Issue> {
    if !r::ITEM_OFFER_MISSING.applies(profile)
        || position.markup.is_some()
        || data.prices.contains_key(id)
        || data.components.contains_key(id)
        || data.discounts.contains_key(id)
        || data.markups.contains_key(id)
        || data.quantities.contains_key(id)
    {
        return Err(Issue::new(
            position.offset(),
            "phase.input",
            "NotOffered requires an X84 item without price or quantity inputs",
            r::ITEM_NOT_OFFERED.source(),
        ));
    }
    Ok(PriceTerms {
        not_offered: true,
        ..PriceTerms::default()
    })
}

fn terms<'a>(
    position: &Position,
    id: &str,
    data: &'a BidData,
    profile: RuleContext,
) -> Result<PriceTerms<'a>, Issue> {
    if data.not_offered.contains(id) {
        return declined(position, id, data, profile);
    }
    let unit_price = data.prices.get(id);
    let quantity = data.quantities.get(id);
    let discount = data.discounts.get(id);
    if discount.is_some() && position.markup.is_none() && unit_price.is_none() {
        return Err(Issue::new(
            position.offset(),
            "phase.input",
            "DiscountPcnt requires UP in the same item price sequence",
            "GAEB 3.1–3.4 X84/X85 tgItem",
        ));
    }
    let components = data.components.get(id).map_or(&[][..], Vec::as_slice);
    let bad_kind = position.markup.is_some() && (unit_price.is_some() || !components.is_empty())
        || position.markup.is_none() && data.markups.contains_key(id);
    if bad_kind || (quantity.is_some() && !position.terms.free_quantity()) {
        return Err(Issue::new(
            position.offset(),
            "phase.input",
            "bidder input does not match the requested field",
            BID,
        ));
    }
    let input = PriceTerms {
        quantity,
        unit_price,
        components: slots(components),
        discount,
        ..PriceTerms::default()
    };
    if components.len() > 6 {
        return Err(Issue::new(
            position.offset(),
            "phase.components",
            "at most six unit price components",
            super::BREAKDOWN,
        ));
    }
    if !position.missing_components(&input) && PriceTerms::PRICE_COMPONENTS.rejects(profile, &input)
    {
        return Err(Issue::new(
            position.offset(),
            "phase.components",
            r::ITEM_PRICE_COMPONENTS.message(),
            r::ITEM_PRICE_COMPONENTS.source(),
        ));
    }
    Ok(input)
}

struct Quote<'a> {
    position: &'a Position<'a>,
    input: PriceTerms<'a>,
    components: &'a [Option<Decimal>],
    percentage: Option<&'a Decimal>,
}

impl Plan {
    fn comments(
        &mut self,
        award: &Award,
        data: &BidData,
        ids: &HashMap<&str, usize>,
    ) -> Result<(), Issue> {
        let issue = |at, reason| Issue::new(at, "phase.comment", reason, super::COMMENTS);
        for (id, entries) in &data.comments {
            let item = ids
                .get(id.as_str())
                .and_then(|&i| award.positions.get(i))
                .ok_or_else(|| issue(award.offset, "unknown bidder comment item"))?;
            let at = item.offset();
            if award.comment_permission().is_none() {
                return Err(issue(at, "bidder comments were not enabled by X83"));
            }
            if item.markup.is_some() {
                return Err(issue(at, "tgMarkupItem cannot carry BidComm"));
            }
            if !entries.is_empty() {
                self.comments.insert(at, entries.clone());
            }
        }
        Ok(())
    }

    fn line(
        &mut self,
        quote: &Quote<'_>,
        basis: &mut Basis,
        listed: Option<&BigDecimal>,
        texts: Vec<(String, String)>,
        prices: &mut Prices,
    ) {
        let position = quote.position;
        let percentage = quote.percentage;
        let input = &quote.input;
        let base = position
            .markup
            .as_ref()
            .and_then(|kind| basis.base(kind, listed))
            .cloned();
        let offer = priced_offer(basis, position, input, percentage, listed);
        let offset = position.offset();
        let free = position.terms.free_quantity();
        if free && input.quantity.is_none() && !offer.not_offered {
            self.open.push(Issue::new(
                offset,
                "phase.quantity",
                "missing bidder quantity",
                super::QUANTITY,
            ));
        }
        if position.markup.is_some() {
            if percentage.is_none() {
                self.open.push(Issue::new(
                    offset,
                    "phase.markup",
                    "missing surcharge percentage",
                    BID,
                ));
            }
            if base.is_none() {
                self.open.push(Issue::new(
                    offset,
                    "phase.basis",
                    "unresolved surcharge base",
                    BID,
                ));
            }
        } else if !offer.not_offered && input.unit_price.is_none() && !position.terms.cancelled {
            self.open
                .push(Issue::new(offset, "phase.price", "missing unit price", BID));
        }
        prices.add_line(&position.number.categories, offer.summand());
        self.lines.insert(
            offset,
            Line {
                offer,
                base,
                discount: input.discount.cloned(),
                free,
                unit_only: position.unit_only,
                components: quote.components.to_vec(),
                texts,
            },
        );
    }

    fn complements(
        &mut self,
        description: &super::complements::Description,
        answers: &HashMap<usize, &str>,
    ) -> Vec<(String, String)> {
        let mut texts = Vec::new();
        for (label, at) in &description.labels {
            if let Some(text) = answers.get(at).filter(|v| !v.trim().is_empty()) {
                texts.push((label.clone(), (*text).to_owned()));
            } else {
                self.open.push(Issue::new(
                    *at,
                    "phase.complement",
                    &format!("missing bidder text {label}"),
                    super::COMPLEMENTS,
                ));
            }
        }
        texts
    }

    // Uniform bill rate: GAEB 3.1 §9.1, 3.2/3.3 §11.4.2, 3.4 §12.4.2.
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "Both operands are arbitrary precision currency amounts"
    )]
    fn bill_vat(&self, rate: Option<&Decimal>, at: usize) -> Result<Option<Vat>, Issue> {
        let Some(rate) = rate else {
            return Ok(None);
        };
        let invalid = |field| Issue::new(at, "phase.vat", field, "GAEB tgTotals");
        if !rate.fits(5, 2) {
            return Err(invalid("VAT outside tgDecimal_5_2"));
        }
        let Some(total) = self.totals.get(&Vec::new()) else {
            return Ok(None);
        };
        let net = &total.net;
        let amount = crate::pricing::surcharge(net, rate, None);
        let money = |value: &BigDecimal| {
            Decimal::parse(&value.to_plain_string())
                .filter(|v| v.fits(13, 2))
                .ok_or_else(|| invalid("VAT amount or gross outside tgDecimal_13_2"))
        };
        Ok(Some(Vat {
            rate: rate.clone(),
            amount: money(&amount)?,
            gross: money(&(net + &amount))?,
        }))
    }

    pub(crate) fn prepare(
        award: &Award,
        data: &BidData,
        profile: RuleContext,
    ) -> Result<Self, Issue> {
        let mut plan = Self::default();
        let bid = profile.phase == Phase::X84;
        let answers = super::complements::answers(award, data, bid)?;
        let mut groups = HashMap::new();
        let mut ids = HashMap::new();
        let mut quotes = Vec::with_capacity(award.positions.len());
        for position in &award.positions {
            let id = position
                .entry
                .id()
                .filter(|id| ids.insert(*id, quotes.len()).is_none())
                .ok_or_else(|| {
                    Issue::new(
                        position.offset(),
                        "phase.id",
                        "missing or ambiguous item ID",
                        BID,
                    )
                })?;
            quotes.push(Quote {
                position,
                input: terms(position, id, data, profile)?,
                components: data.components.get(id).map_or(&[][..], Vec::as_slice),
                percentage: data.markups.get(id),
            });
        }
        let mut prices = Prices::default();
        for quote in &quotes {
            let position = quote.position;
            let basis = groups.entry(&position.number.categories).or_default();
            let list = super::totals::referenced(&position.references, &award.omitted, |key| {
                let item = quotes.get(*ids.get(key)?)?;
                Some((item.position, &item.input))
            });
            if position.missing_components(&quote.input) {
                plan.open.push(Issue::new(
                    position.offset(),
                    "phase.components",
                    "missing requested unit price components",
                    super::BREAKDOWN,
                ));
            }
            let texts = plan.complements(&position.description, &answers);
            plan.line(quote, basis, list.as_ref(), texts, &mut prices);
        }
        for id in data
            .prices
            .keys()
            .chain(data.not_offered.iter())
            .chain(data.components.keys())
            .chain(data.quantities.keys())
            .chain(data.markups.keys())
            .chain(data.discounts.keys())
            .chain(data.sustainability.keys().map(|(id, _)| id))
        {
            if !ids.contains_key(id.as_str()) {
                return Err(Issue::new(
                    award.offset,
                    "phase.id",
                    &format!("unknown item ID {id}"),
                    BID,
                ));
            }
        }
        if bid {
            for part in &award.passages {
                for description in &part.descriptions {
                    let texts = plan.complements(description, &answers);
                    plan.descriptions.insert(description.offset, texts);
                }
            }
        }
        plan.subitems(award, data, profile, &answers)?;
        plan.comments(award, data, &ids)?;
        plan.indicators = super::sustainability::prepare(award, data, bid, &mut plan.open)?;
        plan.totals = sections::totals(award, data, &mut prices)?;
        plan.vat = plan.bill_vat(data.vat.as_ref(), award.offset)?;
        Ok(plan)
    }
}
