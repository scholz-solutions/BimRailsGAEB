//! Version-independent projection of invitations and bids.
use crate::{Decimal, rules::ItemFacts};
use bigdecimal::BigDecimal;
use std::collections::{HashMap, HashSet};

/// A bill position, distinguished by all category parts and its optional index.
/// The parts retain their original spelling, including leading zeroes.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
#[non_exhaustive]
pub struct PositionNumber {
    /// Category numbers, outermost first.
    pub categories: Vec<String>,
    /// Item number within the category.
    pub item: String,
    /// Optional final character of the OZ.
    pub index: Option<String>,
}

pub(crate) struct Award {
    pub project: String,
    pub label: Option<String>,
    pub bill: String,
    pub breakdown: Vec<Vec<(String, String)>>,
    pub categories: Vec<Vec<String>>,
    pub comments_allowed: bool,
    pub positions: Vec<Position>,
    pub offset: usize,
}

pub(crate) enum Markup {
    All,
    Marked,
    Other,
}

pub(crate) struct Position {
    pub number: PositionNumber,
    pub facts: ItemFacts,
    pub markup: Option<Markup>,
    pub marked: bool,
    pub percentage: Option<Decimal>,
    pub unit_only: bool,
    pub comments: Vec<usize>,
    pub complements: Vec<(String, usize)>,
    pub offset: usize,
}

pub(crate) struct Issue {
    pub code: &'static str,
    pub offset: usize,
    pub message: String,
}

const STRUCTURE: &str = "GAEB 3.1 §2.7.2.1 and D84, 3.2 §4.6.18, 3.3/3.4 §4.6.19";
const COMMENTS: &str = "GAEB 3.1 §2.8.2.10, 3.2 §4.6.12, 3.3/3.4 §4.6.13";
const COMPLEMENTS: &str = "GAEB 3.2 §4.6.15, 3.3/3.4 §4.6.16";
const QUANTITY: &str = "GAEB 3.1 §2.7.5.5 and D84, 3.2–3.4 §4.5.5 and X84";

impl Issue {
    fn new(offset: usize, code: &'static str, detail: &str, source: &str) -> Self {
        Self {
            offset,
            code,
            message: format!("{detail} ({source})"),
        }
    }
}

fn check_position(request: &Position, bid: &Position, labels: bool, errors: &mut Vec<Issue>) {
    if request.markup.is_some() != bid.markup.is_some() {
        errors.push(Issue::new(
            bid.offset,
            "bid.kind",
            "position kind changed",
            STRUCTURE,
        ));
    }
    let fixed = request.facts.quantity.as_ref().map(Decimal::value);
    let offered = bid.facts.quantity.as_ref().map(Decimal::value);
    if request.facts.free_quantity {
        if offered.is_none() && !bid.facts.status.not_offered {
            errors.push(Issue::new(
                bid.offset,
                "bid.quantity-missing",
                "free quantity missing",
                QUANTITY,
            ));
        }
    } else if offered.is_some() && offered != fixed {
        errors.push(Issue::new(
            bid.offset,
            "bid.quantity",
            "fixed quantity changed",
            QUANTITY,
        ));
    }
    if labels {
        let mut expected: HashSet<_> = request.complements.iter().map(|(label, _)| label).collect();
        for (label, offset) in &bid.complements {
            if !expected.remove(label) {
                errors.push(Issue::new(
                    *offset,
                    "bid.complement",
                    &format!("unexpected bidder label {label}"),
                    COMPLEMENTS,
                ));
            }
        }
        for (label, _) in &request.complements {
            if expected.contains(label) {
                errors.push(Issue::new(
                    bid.offset,
                    "bid.complement-missing",
                    &format!("missing bidder label {label}"),
                    COMPLEMENTS,
                ));
            }
        }
    }
}

pub(crate) fn check_bid(request: &Award, bid: &Award, labels: bool) -> Vec<Issue> {
    let mut errors = Vec::new();
    for (changed, code, detail) in [
        (
            request.project != bid.project,
            "bid.project",
            "project name changed",
        ),
        (
            bid.label.is_some() && request.label != bid.label,
            "bid.project-label",
            "project label changed",
        ),
        (request.bill != bid.bill, "bid.bill", "bill name changed"),
        (
            request.breakdown != bid.breakdown,
            "bid.breakdown",
            "bill breakdown changed",
        ),
        (
            request.categories != bid.categories,
            "bid.categories",
            "category structure changed",
        ),
    ] {
        if changed {
            errors.push(Issue::new(bid.offset, code, detail, STRUCTURE));
        }
    }
    let mut remaining: HashMap<_, _> = request
        .positions
        .iter()
        .enumerate()
        .map(|(n, item)| (&item.number, (n, item)))
        .collect();
    let mut last = None;
    for item in &bid.positions {
        if !request.comments_allowed {
            for offset in &item.comments {
                errors.push(Issue::new(
                    *offset,
                    "bid.comment",
                    "bidder comments were not enabled",
                    COMMENTS,
                ));
            }
        }
        let Some((index, original)) = remaining.remove(&item.number) else {
            errors.push(Issue::new(
                item.offset,
                "bid.unexpected",
                "unexpected or duplicate OZ",
                STRUCTURE,
            ));
            continue;
        };
        if last.is_some_and(|previous| index < previous) {
            errors.push(Issue::new(
                item.offset,
                "bid.order",
                "position order changed",
                STRUCTURE,
            ));
        }
        last = Some(index);
        check_position(original, item, labels, &mut errors);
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
    errors
}

/// A price comparison row for a request item or markup.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct BidRow {
    /// Position number in the invitation.
    pub number: PositionNumber,
    /// One column per bid, in the caller's order.
    pub offers: Vec<Offer>,
}

/// A single bid's figures. Missing prices remain distinct from zero.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct Offer {
    /// Quantity from the request or the bidder for a free quantity.
    pub quantity: Option<Decimal>,
    /// Bidder's unit price before discount.
    pub unit_price: Option<Decimal>,
    /// Markup percentage for a surcharge position.
    pub markup_percent: Option<Decimal>,
    /// Calculated contribution to the base offer before category discounts.
    pub contribution: Option<BigDecimal>,
}

fn offer(request: &Position, bid: &Position) -> Offer {
    let quantity = if request.facts.free_quantity {
        &bid.facts.quantity
    } else {
        &request.facts.quantity
    };
    let price = &bid.facts.unit_price;
    let contribution = if bid.facts.status.not_offered || bid.facts.invalid_discount {
        None
    } else if request.unit_only {
        // GAEB 3.1 §2.7.5.2–3, 3.2–3.4 §4.5.2–3. An alternative or a
        // provisional item without a total contributes zero to the base bid.
        price.as_ref().map(|_| BigDecimal::from(0).with_scale(2))
    } else {
        quantity.as_ref().zip(price.as_ref()).map(|(qty, up)| {
            crate::line_amounts(qty, up, bid.facts.discount.as_ref()).after_discount
        })
    };
    Offer {
        quantity: quantity.clone(),
        unit_price: price.clone(),
        markup_percent: None,
        contribution,
    }
}

// GAEB 3.1 §2.8.2.11, 3.2–3.4 §4.5.4 and BVBS Bauausführung
// 3.3, criterion 1.14. Consecutive surcharges share the same base.
struct Basis {
    all: Option<BigDecimal>,
    marked: Option<BigDecimal>,
    after_markup: bool,
}

impl Default for Basis {
    fn default() -> Self {
        Self {
            all: Some(BigDecimal::from(0)),
            marked: Some(BigDecimal::from(0)),
            after_markup: false,
        }
    }
}

fn add(total: &mut Option<BigDecimal>, value: Option<&BigDecimal>) {
    if let Some(value) = value {
        if let Some(amount) = total {
            *amount += value;
        }
    } else {
        *total = None;
    }
}

impl Basis {
    fn price(&mut self, request: &Position, bid: &Position) -> Offer {
        if let Some(kind) = &request.markup {
            self.after_markup = true;
            let base = match kind {
                Markup::All => self.all.as_ref(),
                Markup::Marked => self.marked.as_ref(),
                Markup::Other => None,
            };
            let contribution = base
                .zip(bid.percentage.as_ref())
                .and_then(|(base, percent)| {
                    if bid.facts.invalid_discount || bid.facts.status.not_offered {
                        return None;
                    }
                    let rate = percent.value() * BigDecimal::new(1.into(), 2);
                    Some(
                        crate::pricing::rounded_amounts(
                            &(base * rate),
                            bid.facts.discount.as_ref(),
                        )
                        .after_discount,
                    )
                });
            return Offer {
                quantity: None,
                unit_price: None,
                markup_percent: bid.percentage.clone(),
                contribution,
            };
        }
        if self.after_markup {
            *self = Self::default();
        }
        let result = offer(request, bid);
        add(&mut self.all, result.contribution.as_ref());
        if request.marked {
            add(&mut self.marked, result.contribution.as_ref());
        }
        result
    }
}

// Caller has checked one-to-one correspondence and order via check_bid.
pub(crate) fn comparison(request: &Award, bids: &[Award]) -> Vec<BidRow> {
    let mut rows: Vec<_> = request
        .positions
        .iter()
        .map(|p| BidRow {
            number: p.number.clone(),
            offers: Vec::with_capacity(bids.len()),
        })
        .collect();
    for bid in bids {
        let mut categories = HashMap::new();
        for ((request, response), row) in
            request.positions.iter().zip(&bid.positions).zip(&mut rows)
        {
            let basis: &mut Basis = categories.entry(&request.number.categories).or_default();
            row.offers.push(basis.price(request, response));
        }
    }
    rows
}

/// Sum one bid's contributions under a category path (empty for the whole bill).
/// GAEB 3.2 §4.6.16 and 3.3/3.4 §4.6.17 points 3 and 5. Excludes category
/// discounts, bill discounts and VAT. Missing figures yield no subtotal.
#[must_use]
pub fn bid_subtotal<'a>(
    rows: impl IntoIterator<Item = &'a BidRow>,
    column: usize,
    categories: &[String],
) -> Option<BigDecimal> {
    let mut matched = rows
        .into_iter()
        .filter(|row| row.number.categories.starts_with(categories))
        .peekable();
    matched.peek()?;
    matched
        .map(|row| row.offers.get(column)?.contribution.clone())
        .sum()
}
