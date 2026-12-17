//! Version-independent projection of invitations and bids.
pub(crate) mod acceptance;
pub(crate) mod alternative;
pub(crate) mod bid_amounts;
pub(crate) mod call_off;
pub(crate) mod complements;
pub(crate) mod confirmation;
pub(crate) mod contract;
pub(crate) mod estimate;
pub(crate) mod framework;
pub(crate) mod preparation;
mod subitems;
pub(crate) mod supplement;
pub(crate) mod sustainability;
pub(crate) mod time;
pub(crate) mod totals;
use crate::{
    Decimal, PositionNumber,
    bill::{Markup, MarkupReference},
    pricing::Basis,
    rules::{ItemFacts, MISSING_OFFER, NOT_OFFERED, ObservedItem, RuleContext},
};
use bigdecimal::{BigDecimal, Signed};
use std::collections::{BTreeSet, HashMap, HashSet};
pub(crate) use subitems::SubItem;

pub(crate) type Terms = std::collections::BTreeMap<String, (crate::At, Term)>;

pub(crate) enum Term {
    Text(String),
    Number(Decimal),
}

// XSD decimal equality is numeric. Decimal itself also preserves its spelling.
impl PartialEq for Term {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Number(a), Self::Number(b)) => a.value() == b.value(),
            (Self::Text(a), Self::Text(b)) => a == b,
            _ => false,
        }
    }
}

/// The header of an award document in the central model: the project, the
/// award information and the bill information, and the elements around them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Header<'a> {
    pub(crate) root: crate::model::Origin,
    pub(crate) award: crate::model::Origin,
    pub(crate) project: Option<&'a crate::generated::central::PrjInfo>,
    pub(crate) details: Option<&'a crate::generated::central::AwardInfo>,
    pub(crate) info: Option<&'a crate::generated::central::BoQInfo>,
}

#[derive(Clone, Debug)]
/// The bill of an award document as its calculations read it: the header
/// as the central model holds it, and what the calculations find in the bill.
pub(crate) struct Award<'a> {
    pub(crate) header: Header<'a>,
    pub(crate) breakdown: Option<Vec<crate::bill::Level>>,
    pub(crate) categories: Vec<Vec<String>>,
    pub(crate) positions: Vec<Position<'a>>,
    pub(crate) passages: Vec<complements::Passage>,
    pub(crate) amounts: Vec<Declared>,
    pub(crate) sections: Vec<bid_amounts::Section>,
    pub(crate) omitted: HashSet<String>,
    pub(crate) layout: Layout,
    pub(crate) offset: usize,
}

// A field of an element, or the element where it is missing, or the
// fallback where the element is missing too.
fn field_at<T>(
    element: Option<T>,
    at: impl Fn(&T) -> crate::model::Origin,
    present: impl Fn(&T) -> bool,
    name: &'static str,
    fallback: crate::model::Origin,
) -> crate::At {
    match element {
        Some(e) if present(&e) => crate::At::child(at(&e), name),
        Some(e) => crate::At::of(at(&e)),
        None => crate::At::of(fallback),
    }
}

impl<'a> Award<'a> {
    /// Project name.
    #[must_use]
    pub(crate) fn project(&self) -> Option<&'a str> {
        self.header.project?.name_prj.as_deref()
    }

    /// Project identifier.
    #[must_use]
    pub(crate) fn project_id(&self) -> Option<&'a str> {
        self.header.project?.prj_id.as_deref()
    }

    fn project_offset(&self) -> crate::At {
        let h = self.header;
        field_at(h.project, |p| p.at, |p| p.prj_id.is_some(), "PrjID", h.root)
    }

    /// Project label.
    fn label(&self) -> Option<&str> {
        self.header.project?.lbl_prj.as_deref()
    }

    /// Currency of the bill.
    #[must_use]
    pub(crate) fn currency(&self) -> Option<&'a str> {
        self.header.details?.cur.as_deref()
    }

    fn currency_offset(&self) -> crate::At {
        let h = self.header;
        field_at(h.details, |d| d.at, |d| d.cur.is_some(), "Cur", h.award)
    }

    /// The award key, `BoQID`.
    pub(crate) fn key(&self) -> Option<&str> {
        self.header.details?.boq_id.as_deref()
    }

    pub(crate) fn key_offset(&self) -> crate::At {
        let h = self.header;
        field_at(
            h.details,
            |d| d.at,
            |d| d.boq_id.is_some(),
            "BoQID",
            h.award,
        )
    }

    /// Where `NamePrj`, `LblPrj` and `BoQInfo/Name` are, or their parent.
    fn names_offset(&self) -> [crate::At; 3] {
        let h = self.header;
        let info = h.info.map_or(h.award, |i| i.at);
        let project =
            |name: &'static str, present: fn(&crate::generated::central::PrjInfo) -> bool| {
                field_at(h.project, |p| p.at, |p| present(p), name, info)
            };
        [
            project("NamePrj", |p| p.name_prj.is_some()),
            project("LblPrj", |p| p.lbl_prj.is_some()),
            field_at(h.info, |i| i.at, |i| i.name.is_some(), "Name", info),
        ]
    }

    /// Whether X83 lets bidders comment, `BidCommPerm`, and where it says so.
    pub(crate) fn comment_permission(&self) -> Option<crate::At> {
        self.header
            .project
            .filter(|p| p.bid_comm_perm.as_deref() == Some("Yes"))
            .map(|p| crate::At::child(p.at, "BidCommPerm"))
    }

    /// Declared quantities, unit prices and totals in bill order.
    pub(crate) fn lines(&self) -> impl ExactSizeIterator<Item = crate::Line<'a>> + '_ {
        self.positions.iter().map(|p| {
            let item = p.entry.item();
            crate::Line {
                id: p.entry.id(),
                number: Some(p.number.clone()),
                quantity: item.and_then(|i| i.qty.as_ref()),
                unit_price: item.and_then(|i| i.up.as_ref()),
                total: p.entry.total(),
                source: crate::Span(crate::At::of(p.entry.at())),
            }
        })
    }

    /// Name of the bill as supplied by the issuing party.
    #[must_use]
    pub(crate) fn name(&self) -> Option<&'a str> {
        self.header.info?.name.as_deref()
    }

    /// Position numbers, including surcharges, in bill order.
    pub(crate) fn positions(&self) -> impl ExactSizeIterator<Item = &crate::PositionNumber> {
        self.positions.iter().map(|p| &p.number)
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Layout {
    keys: Vec<u8>,
    surcharges: bool,
    price_ids: Vec<usize>,
    prices: usize,
    offer_issues: Vec<Issue>,
    details: BTreeSet<usize>,
    comments: Vec<usize>,
}

impl Layout {
    pub(crate) fn from_positions(positions: &[Position], profile: RuleContext) -> Self {
        let request = profile.phase == "83";
        let mut layout = Self::default();
        for (i, p) in positions.iter().enumerate() {
            layout.surcharges |= p.markup.is_some();
            if profile.phase == "84" && !p.item.is_markup {
                let (rule, code) = if p.item.facts.status.not_offered {
                    (NOT_OFFERED, "bid.not-offered")
                } else {
                    (MISSING_OFFER, "bid.offer-missing")
                };
                if rule.rejects(profile, &p.item.facts) {
                    layout.offer_issues.push(Issue::new(
                        p.item.offset,
                        code,
                        rule.meta.message(),
                        rule.meta.source(),
                    ));
                }
            }
            // 0xfc..=0xff are impossible UTF-8 bytes. Distinct separators
            // keep the OZ sequence unambiguous without relying on a hash.
            for part in &p.number.categories {
                layout.keys.extend_from_slice(part.as_bytes());
                layout.keys.push(0xff);
            }
            layout.keys.extend_from_slice(p.number.item.as_bytes());
            if let Some(index) = &p.number.index {
                layout.keys.push(0xfe);
                layout.keys.extend_from_slice(index.as_bytes());
            }
            layout
                .keys
                .push(if p.markup.is_some() { 0xfd } else { 0xfc });
            if !p.description.labels.is_empty()
                || p.description.id.is_some()
                || !p.indicators.is_empty()
                || !p.subitems.is_empty()
                || (request
                    && (p.item.facts.free_quantity || p.required_components.contains(&true)))
                || (!request && p.item.facts.quantity.is_some())
            {
                layout.details.insert(i);
            }
            layout.comments.extend_from_slice(&p.comments);
        }
        if !layout.surcharges {
            let mut ids = HashMap::new();
            for p in positions {
                let key = (p.unit_only, &p.item.facts);
                let next = ids.len();
                layout.price_ids.push(*ids.entry(key).or_insert(next));
            }
            layout.prices = ids.len();
        }
        layout
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Position<'a> {
    /// The item or markup item in the central model.
    pub entry: crate::translator::boq::Entry<'a>,
    pub number: PositionNumber,
    pub item: ObservedItem,
    pub markup: Option<Markup>,
    pub references: Vec<MarkupReference>,
    pub required_components: [bool; 6],
    pub marked: bool,
    pub percentage: Option<Decimal>,
    pub unit_only: bool,
    pub comments: Vec<usize>,
    pub indicators: Vec<sustainability::Entry>,
    pub description: complements::Description,
    pub subitems: Vec<SubItem>,
}

fn missing_components(required: [bool; 6], input: &ItemFacts) -> bool {
    !input.status.not_offered
        && required
            .into_iter()
            .enumerate()
            .any(|(i, needed)| needed && input.components.get(i).is_none_or(Option::is_none))
}

impl Position<'_> {
    fn missing_components(&self, input: &ItemFacts) -> bool {
        missing_components(self.required_components, input)
    }
}

pub(crate) use crate::rules::Issue;

const STRUCTURE: &str = "GAEB 3.1 §2.7.2.1 and D84, 3.2 §4.6.18, 3.3/3.4 §4.6.19";
const BREAKDOWN: &str = "GAEB 3.1 §2.8.2.1, 3.2 §4.6.4, 3.3/3.4 §4.6.5 and tgItem/UPBkdn";
const COMMENTS: &str = "GAEB 3.1 §2.8.2.10, 3.2 §4.6.12, 3.3/3.4 §4.6.13";
const COMPLEMENTS: &str = "GAEB 3.1 §4.3 and DA84, 3.2 §4.6.15, 3.3/3.4 §4.6.16";
const QUANTITY: &str = "GAEB 3.1 §2.7.5.5 and D84, 3.2–3.4 §4.5.5 and X84";

fn check_quantity(
    request: &ItemFacts,
    bid: &ItemFacts,
    declined: bool,
    at: usize,
    errors: &mut Vec<Issue>,
) {
    let fixed = request.quantity.as_ref().map(Decimal::value);
    let offered = bid.quantity.as_ref().map(Decimal::value);
    if request.free_quantity {
        if offered.is_none() && !declined {
            errors.push(Issue::new(
                at,
                "bid.quantity-missing",
                "free quantity missing",
                QUANTITY,
            ));
        }
    } else if offered.is_some()
        && offered != fixed
        && !(request.implicit_one() && offered.is_some_and(|q| q == 1))
    {
        errors.push(Issue::new(
            at,
            "bid.quantity",
            "fixed quantity changed",
            QUANTITY,
        ));
    }
}

fn check_position(request: &Position, bid: &Position, x84: bool, errors: &mut Vec<Issue>) {
    if request.markup.is_some() != bid.markup.is_some() {
        errors.push(Issue::new(
            bid.item.offset,
            "bid.kind",
            "position kind changed",
            STRUCTURE,
        ));
    }
    if request.missing_components(&bid.item.facts) {
        errors.push(Issue::new(
            bid.item.offset,
            "bid.components",
            "requested unit price breakdown incomplete",
            BREAKDOWN,
        ));
    }
    check_quantity(
        &request.item.facts,
        &bid.item.facts,
        bid.item.facts.status.not_offered,
        bid.item.offset,
        errors,
    );
    if !request.subitems.is_empty() || !bid.subitems.is_empty() {
        subitems::check(request, bid, x84, errors);
    }
    sustainability::check(request, bid, errors);
    request
        .description
        .check(&bid.description, bid.item.offset, x84, errors);
}

// GAEB 3.1 §2.7.2.1 and D84, 3.2 §4.6.18, 3.3/3.4 §4.6.19: names and structure stay.
fn check_structure(
    request: &Award,
    bid: &Award,
    alternative: bool,
    unparsed_change: Option<bool>,
    errors: &mut Vec<Issue>,
) {
    let [name_at, label_at, bill_at] = bid.names_offset();
    for (changed, at, code, detail) in [
        (
            request.project() != bid.project(),
            name_at,
            "bid.project",
            "project name changed",
        ),
        (
            bid.label().is_some() && request.label() != bid.label(),
            label_at,
            "bid.project-label",
            "project label changed",
        ),
        (
            request.name() != bid.name(),
            bill_at,
            "bid.bill",
            "bill name changed",
        ),
        (
            unparsed_change.unwrap_or_else(|| request.breakdown != bid.breakdown),
            bid.offset.into(),
            "bid.breakdown",
            "bill breakdown changed",
        ),
        (
            !alternative && request.categories != bid.categories,
            bid.offset.into(),
            "bid.categories",
            "category structure changed",
        ),
    ] {
        if changed {
            errors.push(Issue::new(at, code, detail, STRUCTURE));
        }
    }
}

fn check_header(
    request: &Award,
    bid: &Award,
    alternative: bool,
    unparsed_change: Option<bool>,
) -> Vec<Issue> {
    let mut errors = Vec::new();
    if !alternative && request.key() != bid.key() {
        errors.push(Issue::new(
            bid.key_offset(),
            "bid.key",
            "award key missing or changed",
            "GAEB 3.2–3.4 §4.6.1",
        ));
    }
    if request.project_id() != bid.project_id() && (!alternative || bid.project_id().is_some()) {
        errors.push(Issue::new(
            bid.project_offset(),
            "bid.project-id",
            "project identifier missing or changed",
            "GAEB 3.3/3.4 §4.6.19 and tgPrjInfo/PrjID",
        ));
    }
    if request.currency().is_some()
        && request.currency() != bid.currency()
        && (!alternative || bid.currency().is_some())
    {
        errors.push(Issue::new(
            bid.currency_offset(),
            "bid.currency",
            "bill currency missing or changed",
            "GAEB 3.1 §5.1 AwardInfo/Cur, 3.2 §§4.6.17–18, 3.3/3.4 §§4.6.18–19",
        ));
    }
    check_structure(request, bid, alternative, unparsed_change, &mut errors);
    if request.comment_permission().is_none() {
        if let Some(at) = bid.comment_permission() {
            errors.push(Issue::new(
                at,
                "bid.comment-permission",
                "only X83 can enable bidder comments",
                COMMENTS,
            ));
        }
        for offset in &bid.layout.comments {
            errors.push(Issue::new(
                *offset,
                "bid.comment",
                "bidder comments were not enabled",
                COMMENTS,
            ));
        }
    }
    errors
}

#[derive(Clone, Debug)]
pub(crate) struct Declared {
    pub vat: Option<Decimal>,
    pub basis: Option<(crate::At, Decimal)>,
    pub total: Option<(crate::At, Decimal)>,
}

impl Declared {
    fn check(
        &self,
        request: &Position,
        bid: &ItemFacts,
        offer: &Offer,
        base: Option<&BigDecimal>,
        issues: &mut Vec<Issue>,
    ) {
        if let Some((at, stated)) = &self.basis
            && base.is_some_and(|v| v != stated.value())
        {
            issues.push(Issue::new(
                *at,
                "bid.basis",
                "surcharge basis differs from the referenced amounts",
                "GAEB 3.1 §2.8.2.11, 3.2–3.4 §4.5.4 and tgMarkupItem",
            ));
        }
        if let Some((at, stated)) = &self.total
            && amount_disagrees(stated, request, bid, offer)
        {
            issues.push(Issue::new(
                *at,
                "bid.amount",
                "declared item total differs from the rounded price",
                "GAEB 3.1 §2.1.2, 3.2 §4.6.16, 3.3/3.4 §4.6.17",
            ));
        }
    }
}

pub(crate) struct IndependentPrices<'a> {
    request: &'a Award<'a>,
    bid: &'a Award<'a>,
}

impl IndependentPrices<'_> {
    pub(crate) fn len(&self) -> usize {
        self.bid.amounts.len()
    }

    pub(crate) fn distinct(&self) -> usize {
        self.request.layout.prices.max(self.bid.layout.prices)
    }

    #[expect(
        clippy::indexing_slicing,
        reason = "Ranges partition bids with equal layout keys and one position, price ID and amount per item"
    )]
    pub(crate) fn check(&self, range: std::ops::Range<usize>) -> bid_amounts::Check {
        // A price can be reused only when both the X83 and X84 facts match.
        // Declared totals and their locations remain specific to each position.
        let mut checked = bid_amounts::Check::new(self.bid);
        let mut quotes = HashMap::new();
        let unique = self.distinct() == self.len();
        for i in range {
            let line = &self.request.positions[i];
            let facts = &self.bid.positions[i].item.facts;
            let single;
            let priced = if unique {
                single = offer(line, facts);
                &single
            } else {
                let key = (
                    self.request.layout.price_ids[i],
                    self.bid.layout.price_ids[i],
                );
                quotes.entry(key).or_insert_with(|| offer(line, facts))
            };
            self.bid.amounts[i].check(line, facts, priced, None, &mut checked.issues);
            checked.add(self.bid, i, priced);
        }
        checked
    }
}

#[expect(
    clippy::indexing_slicing,
    reason = "Equal layout keys align bid positions and amounts with each request position"
)]
pub(crate) fn check_bid(
    request: &Award,
    bid: &Award,
    unparsed_change: Option<bool>,
    ordinary: impl FnOnce(&IndependentPrices<'_>) -> bid_amounts::Check,
) -> Vec<Issue> {
    let mut errors = check_terms(request, bid, unparsed_change);
    errors.extend_from_slice(&bid.layout.offer_issues);
    if request.layout.keys != bid.layout.keys || bid.amounts.is_empty() {
        return errors;
    }
    let priced = if request.layout.surcharges {
        let mut checked = bid_amounts::Check::new(bid);
        price_bid(request, bid, |i, offer, base| {
            bid.amounts[i].check(
                &request.positions[i],
                &bid.positions[i].item.facts,
                &offer,
                base,
                &mut checked.issues,
            );
            checked.add(bid, i, &offer);
        });
        checked
    } else {
        ordinary(&IndependentPrices { request, bid })
    };
    errors.extend(priced.finish(request, bid));
    errors
}

#[expect(
    clippy::indexing_slicing,
    reason = "Detail indices refer to the same sequence of position keys on both sides"
)]
pub(crate) fn check_terms(
    request: &Award,
    bid: &Award,
    unparsed_change: Option<bool>,
) -> Vec<Issue> {
    let mut errors = check_header(request, bid, false, unparsed_change);
    complements::check(request, bid, &mut errors);
    if request.layout.keys == bid.layout.keys {
        for &i in request.layout.details.union(&bid.layout.details) {
            check_position(&request.positions[i], &bid.positions[i], true, &mut errors);
        }
    } else {
        check_unmatched(request, bid, &mut errors);
    }
    errors
}

fn check_unmatched(request: &Award, bid: &Award, errors: &mut Vec<Issue>) {
    let mut remaining: HashMap<_, _> = request
        .positions
        .iter()
        .enumerate()
        .map(|(n, item)| (&item.number, (n, item)))
        .collect();
    let mut last = None;
    for (i, reply) in bid.positions.iter().enumerate() {
        let Some((index, original)) = remaining.remove(&reply.number) else {
            errors.push(Issue::new(
                reply.item.offset,
                "bid.unexpected",
                "unexpected or duplicate OZ",
                STRUCTURE,
            ));
            continue;
        };
        if last.is_some_and(|previous| index < previous) {
            errors.push(Issue::new(
                reply.item.offset,
                "bid.order",
                "position order changed",
                STRUCTURE,
            ));
        }
        last = Some(index);
        check_position(original, reply, true, errors);
        if original.markup.is_none()
            && let Some(declared) = bid.amounts.get(i)
        {
            declared.check(
                original,
                &reply.item.facts,
                &offer(original, &reply.item.facts),
                None,
                errors,
            );
        }
    }
    for item in &request.positions {
        if remaining.contains_key(&item.number) {
            errors.push(Issue::new(
                bid.offset,
                "bid.missing",
                &format!("missing OZ {:?}", item.number),
                STRUCTURE,
            ));
        }
    }
}

/// A price comparison row for a request item or markup.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub struct BidRow {
    /// Position number in the invitation.
    pub number: PositionNumber,
    /// One column per bid, in the caller's order.
    pub offers: Vec<Offer>,
}

/// Statistics for one price comparison row, before category discounts and taxes.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct BidStatistics {
    /// Number of known contributions, including zero.
    pub count: usize,
    /// Lowest contribution.
    pub minimum: crate::Number,
    /// Highest contribution.
    pub maximum: crate::Number,
    /// Arithmetic mean rounded to cents, ties away from zero.
    pub mean: crate::Number,
}

impl BidRow {
    /// Summarize known contributions. Returns None if every contribution is missing.
    #[must_use]
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "The count is in 1..=offers.len() and the numerator is an arbitrary precision integer"
    )]
    pub fn statistics(&self) -> Option<BidStatistics> {
        let mut values = self
            .offers
            .iter()
            .filter_map(|o| o.contribution.as_ref().map(|n| &n.0));
        let first = values.next()?;
        let (mut minimum, mut maximum) = (first, first);
        let mut count = 1_usize;
        let mut sum = first.clone();
        for amount in values {
            minimum = minimum.min(amount);
            maximum = maximum.max(amount);
            sum += amount;
            count += 1;
        }
        // GAEB 3.2–3.4 §6 leaves statistics open. Divide integer cents once
        // to avoid rounding a recurring decimal twice.
        let (cents, _) = sum.with_scale(2).into_bigint_and_scale();
        let adjusted = if cents.is_negative() {
            cents - count / 2
        } else {
            cents + count / 2
        };
        Some(BidStatistics {
            count,
            minimum: crate::Number(minimum.clone()),
            maximum: crate::Number(maximum.clone()),
            mean: crate::Number(BigDecimal::new(adjusted / count, 2)),
        })
    }
}

/// A single bid's figures. Missing prices remain distinct from zero.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub struct Offer {
    /// Explicit non-offer, distinct from an unanswered position.
    pub not_offered: bool,
    /// Quantity from the request or the bidder for a free quantity.
    pub quantity: Option<Decimal>,
    /// Bidder's unit price before discount.
    pub unit_price: Option<Decimal>,
    /// Markup percentage for a surcharge position.
    pub markup_percent: Option<Decimal>,
    /// Calculated contribution to the base offer before category discounts.
    pub contribution: Option<crate::Number>,
}

impl Offer {
    // GAEB 3.2 §§4.6.3, 4.6.16, 3.3/3.4 §§4.6.4, 4.6.17.
    // An explicit non-offer adds nothing to totals and has no price for statistics.
    fn summand(&self) -> Option<&BigDecimal> {
        static ZERO: std::sync::LazyLock<BigDecimal> =
            std::sync::LazyLock::new(BigDecimal::default);
        if self.not_offered {
            Some(&ZERO)
        } else {
            self.contribution.as_ref().map(|n| &n.0)
        }
    }
}

fn amount_disagrees(stated: &Decimal, request: &Position, bid: &ItemFacts, offer: &Offer) -> bool {
    let Some(total) = &offer.contribution else {
        return false;
    };
    if total == stated.number() {
        return false;
    }
    // GAEB 3.1 Muster 2008-001 X83/X84, OZ 1.10.40.10–30, and §§2.7.5.2–3:
    // alternatives may declare the full line price despite a zero contribution.
    if request.markup.is_none() && (request.unit_only || request.item.facts.status.cancelled) {
        return bid
            .stated_price()
            .total(offer.quantity.as_ref(), request.item.facts.implicit_one())
            .is_some_and(|v| &v != stated.value());
    }
    true
}

fn offer(request: &Position, bid: &ItemFacts) -> Offer {
    let quantity = if request.item.facts.free_quantity {
        &bid.quantity
    } else {
        &request.item.facts.quantity
    };
    let contribution = if request.item.facts.status.cancelled {
        Some(BigDecimal::from(0).with_scale(2))
    } else {
        bid.price_terms().and_then(|terms| {
            if request.unit_only {
                // GAEB 3.1 §2.7.5.2–3, 3.2–3.4 §4.5.2–3. An alternative or a
                // provisional item without a total contributes zero to the base bid.
                terms.unit_price.map(|_| BigDecimal::from(0).with_scale(2))
            } else {
                terms.total(quantity.as_ref(), request.item.facts.implicit_one())
            }
        })
    };
    Offer {
        not_offered: bid.status.not_offered,
        quantity: quantity.clone(),
        unit_price: bid.unit_price.clone(),
        markup_percent: None,
        contribution: contribution.map(crate::Number),
    }
}

fn priced_offer(
    basis: &mut Basis,
    request: &Position,
    bid: &ItemFacts,
    percentage: Option<&Decimal>,
    listed: Option<&BigDecimal>,
) -> Offer {
    if let Some(kind) = &request.markup {
        let base = basis.surcharge_base(kind, listed);
        let contribution = base.zip(percentage).and_then(|(base, percent)| {
            Some(crate::pricing::surcharge(
                base,
                percent,
                bid.price_terms()?.discount,
            ))
        });
        return Offer {
            not_offered: false,
            quantity: None,
            unit_price: None,
            markup_percent: percentage.cloned(),
            contribution: contribution.map(crate::Number),
        };
    }
    let result = offer(request, bid);
    basis.include(request.marked, result.summand());
    result
}

// Caller has checked one-to-one correspondence and order via check_bid.
#[expect(
    clippy::indexing_slicing,
    reason = "Each request position creates one row before price_bid enumerates it"
)]
pub(crate) fn comparison(request: &Award, bids: &[Award<'_>]) -> Vec<BidRow> {
    let mut rows: Vec<_> = request
        .positions
        .iter()
        .map(|p| BidRow {
            number: p.number.clone(),
            offers: Vec::with_capacity(bids.len()),
        })
        .collect();
    for bid in bids {
        price_bid(request, bid, |i, offer, _| rows[i].offers.push(offer));
    }
    rows
}

fn price_bid(
    request: &Award,
    bid: &Award,
    mut accept: impl FnMut(usize, Offer, Option<&BigDecimal>),
) {
    if !request.layout.surcharges {
        for (i, (line, reply)) in request.positions.iter().zip(&bid.positions).enumerate() {
            accept(i, offer(line, &reply.item.facts), None);
        }
        return;
    }
    let mut categories = HashMap::new();
    let items: HashMap<_, _> = request
        .positions
        .iter()
        .zip(&bid.positions)
        .filter_map(|(req, reply)| Some((req.item.id.as_deref()?, (req, &reply.item.facts))))
        .collect();
    for (i, (line, response)) in request.positions.iter().zip(&bid.positions).enumerate() {
        let basis: &mut Basis = categories.entry(&line.number.categories).or_default();
        let list = totals::referenced(&line.references, &request.omitted, |id| {
            items.get(id).copied()
        });
        let price = priced_offer(
            basis,
            line,
            &response.item.facts,
            response.percentage.as_ref(),
            list.as_ref(),
        );
        let base = line
            .markup
            .as_ref()
            .and_then(|kind| basis.base(kind, list.as_ref()));
        accept(i, price, base);
    }
}

/// Sum one bid's contributions under a category path (empty for the whole bill).
/// GAEB 3.2 §4.6.16 and 3.3/3.4 §4.6.17 points 3 and 5. Excludes category
/// discounts, bill discounts and VAT. Missing figures yield no subtotal.
#[must_use]
pub fn bid_subtotal<'a>(
    rows: impl IntoIterator<Item = &'a BidRow>,
    column: usize,
    categories: &[String],
) -> Option<crate::Number> {
    let mut matched = rows
        .into_iter()
        .filter(|row| row.number.categories.starts_with(categories))
        .peekable();
    matched.peek()?;
    matched
        .map(|row| row.offers.get(column)?.summand().cloned())
        .sum::<Option<BigDecimal>>()
        .map(crate::Number)
}
