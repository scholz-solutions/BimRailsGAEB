//! Exact unit-price arithmetic, independent of the exchange format.
use crate::{Decimal, bill::Markup};
use bigdecimal::{BigDecimal, RoundingMode};

/// Result of pricing one quantity. The difference is computed after rounding.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct LineAmounts {
    /// Quantity times unit price, rounded to cents.
    pub before_discount: crate::Number,
    /// Difference between the rounded totals. Negative for a surcharge.
    pub discount: crate::Number,
    /// Discounted total, rounded to cents.
    pub after_discount: crate::Number,
}

/// Price a quantity with an optional signed percentage (1.5 means 1.5 percent).
///
/// GAEB Fachdokumentation 3.2 §4.6.16 and 3.3/3.4 §4.6.17, points 1, 2, 6, 7.
/// Both rounding boundaries are significant, including for negative prices.
#[must_use]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "The decimal operands have no exponent, precision grows with the product"
)]
pub fn line_amounts(
    quantity: &Decimal,
    unit_price: &Decimal,
    discount_percent: Option<&Decimal>,
) -> LineAmounts {
    rounded_amounts(&(quantity.value() * unit_price.value()), discount_percent)
}

#[expect(
    clippy::arithmetic_side_effects,
    reason = "Percentage uses a fixed two-place shift and the two amounts have currency scale"
)]
pub(crate) fn rounded_amounts(raw: &BigDecimal, discount_percent: Option<&Decimal>) -> LineAmounts {
    let before_discount = raw.with_scale_round(2, RoundingMode::HalfUp);
    let after_discount = discount_percent.map_or_else(
        || before_discount.clone(),
        |percent| {
            let factor = BigDecimal::from(1) - percent.value() * BigDecimal::new(1.into(), 2);
            (&before_discount * factor).with_scale_round(2, RoundingMode::HalfUp)
        },
    );
    let discount = &before_discount - &after_discount;
    LineAmounts {
        before_discount: crate::Number(before_discount),
        discount: crate::Number(discount),
        after_discount: crate::Number(after_discount),
    }
}

// GAEB tgMarkupItem/IT, 3.2 §4.6.16, 3.3/3.4 §4.6.17.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Arbitrary precision percentage multiplication with a fixed two-place shift"
)]
pub(crate) fn surcharge(
    base: &BigDecimal,
    percent: &Decimal,
    discount: Option<&Decimal>,
) -> BigDecimal {
    let rate = percent.value() * BigDecimal::new(1.into(), 2);
    rounded_amounts(&(base * rate), discount).after_discount.0
}

#[derive(Clone, Debug)]
pub(crate) enum Adjustment {
    Percent(Decimal),
    Amount(Decimal),
    Lump(Decimal),
}

impl Adjustment {
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "Subtracting arbitrary precision amounts preserves the larger scale"
    )]
    pub(crate) fn apply(&self, net: &BigDecimal) -> BigDecimal {
        match self {
            Self::Percent(percent) => rounded_amounts(net, Some(percent)).after_discount.0,
            Self::Amount(value) => net - value.value(),
            Self::Lump(value) => value.value().clone(),
        }
    }
}

// GAEB 3.1 §2.8.2.11 and BVBS AVA X86, 1.30.20.40/50/70. MarkupItem 2
// says "beginning of section", but the published .70 text and amounts
// start a new basis after .50 (100, not 1500). Same interpretation for 3.4.
pub(crate) struct Basis {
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

#[expect(
    clippy::arithmetic_side_effects,
    reason = "Adding arbitrary precision amounts preserves the larger scale"
)]
pub(crate) fn add(total: &mut Option<BigDecimal>, value: Option<&BigDecimal>) {
    if let Some(value) = value {
        if let Some(amount) = total {
            *amount += value;
        }
    } else {
        *total = None;
    }
}

impl Basis {
    pub(crate) fn include(&mut self, marked: bool, value: Option<&BigDecimal>) {
        if self.after_markup {
            *self = Self::default();
        }
        add(&mut self.all, value);
        if marked {
            add(&mut self.marked, value);
        }
    }

    pub(crate) fn surcharge_base<'a>(
        &'a mut self,
        kind: &Markup,
        listed: Option<&'a BigDecimal>,
    ) -> Option<&'a BigDecimal> {
        self.after_markup = true;
        self.base(kind, listed)
    }

    pub(crate) fn base<'a>(
        &'a self,
        kind: &Markup,
        listed: Option<&'a BigDecimal>,
    ) -> Option<&'a BigDecimal> {
        match kind {
            Markup::All => self.all.as_ref(),
            Markup::Marked => self.marked.as_ref(),
            Markup::Listed => listed,
            Markup::Other => None,
        }
    }
}

/// Net amount of a position, surcharge or section.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct ItemAmount {
    /// Original XML identifier.
    pub id: String,
    /// The calculated total, or None if operands are missing or invalid.
    pub total: Option<crate::Number>,
}

/// How the quantity a position is priced with is fixed.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub(crate) enum Measure {
    /// The bill states the quantity.
    #[default]
    Stated,
    /// The bidder states it (`QtyTBD`).
    Free,
    /// A lump sum (`LumpSumItem`): one, where the bill states none.
    LumpSum,
}

impl Measure {
    /// A free quantity is never implied, so it comes first where an item
    /// declares both.
    pub(crate) const fn of(free: bool, lump_sum: bool) -> Self {
        match (free, lump_sum) {
            (true, _) => Self::Free,
            (false, true) => Self::LumpSum,
            (false, false) => Self::Stated,
        }
    }
}

/// What a position states to be priced, borrowed from where it is stated:
/// an item of a bill, a sub-description, or the values the caller of an
/// operation supplies in their place. Contradictory combinations are kept
/// for the rules to report and are never treated as an accepted price.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub(crate) struct PriceTerms<'a> {
    pub quantity: Option<&'a Decimal>,
    // tgItem allows both Qty (basis for QtySplit) and BillQty (X89/B).
    pub billed: Option<&'a Decimal>,
    pub unit_price: Option<&'a Decimal>,
    pub components: [Option<&'a Decimal>; 6],
    pub discount: Option<&'a Decimal>,
    pub measure: Measure,
    pub not_offered: bool,
    pub cancelled: bool,
}

impl<'a> PriceTerms<'a> {
    pub(crate) fn priced_quantity(&self) -> Option<&'a Decimal> {
        self.billed.or(self.quantity)
    }

    /// The terms, unless the position is declined.
    pub(crate) fn offered(self) -> Option<Self> {
        (!self.not_offered).then_some(self)
    }

    // GAEB 3.1 §2.7.5.1, 3.2–3.4 §4.5.1. A missing lump-sum quantity
    // implies one for pricing without adding a Qty element to the source.
    pub(crate) fn implicit_one(&self) -> bool {
        self.measure == Measure::LumpSum && self.priced_quantity().is_none()
    }

    pub(crate) fn free_quantity(&self) -> bool {
        self.measure == Measure::Free
    }

    pub(crate) fn total(
        self,
        quantity: Option<&Decimal>,
        implicit_one: bool,
    ) -> Option<BigDecimal> {
        let price = self.unit_price?;
        let amounts = if implicit_one {
            rounded_amounts(price.value(), self.discount)
        } else {
            line_amounts(quantity?, price, self.discount)
        };
        Some(amounts.after_discount.0)
    }

    /// GAEB tgItem/NotAppl and the X86 reference bills (BVBS AVA 3.3,
    /// Item CBNEDCGI). A cancelled position contributes zero even if its
    /// historical quantity and price are retained.
    pub(crate) fn item_total(self) -> Option<BigDecimal> {
        if self.cancelled {
            return Some(BigDecimal::from(0).with_scale(2));
        }
        self.nominal_total()
    }

    pub(crate) fn nominal_total(self) -> Option<BigDecimal> {
        self.offered()?
            .total(self.priced_quantity(), self.implicit_one())
    }
}
