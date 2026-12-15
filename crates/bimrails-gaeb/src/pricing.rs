//! Exact unit-price arithmetic, independent of the exchange format.
use crate::Decimal;
use bigdecimal::{BigDecimal, RoundingMode};

/// Result of pricing one quantity. The difference is computed after rounding.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct LineAmounts {
    /// Quantity times unit price, rounded to cents.
    pub before_discount: BigDecimal,
    /// Difference between the rounded totals. Negative for a surcharge.
    pub discount: BigDecimal,
    /// Discounted total, rounded to cents.
    pub after_discount: BigDecimal,
}

/// Price a quantity with an optional signed percentage (1.5 means 1.5 percent).
///
/// GAEB Fachdokumentation 3.2 §4.6.16 and 3.3/3.4 §4.6.17, points 1, 2, 6, 7.
/// Both rounding boundaries are significant, including for negative prices.
#[must_use]
pub fn line_amounts(
    quantity: &Decimal,
    unit_price: &Decimal,
    discount_percent: Option<&Decimal>,
) -> LineAmounts {
    rounded_amounts(&(quantity.value() * unit_price.value()), discount_percent)
}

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
        before_discount,
        discount,
        after_discount,
    }
}

// GAEB tgMarkupItem/IT, 3.2 §4.6.16, 3.3/3.4 §4.6.17.
pub(crate) fn surcharge(
    base: &BigDecimal,
    percent: &Decimal,
    discount: Option<&Decimal>,
) -> BigDecimal {
    let rate = percent.value() * BigDecimal::new(1.into(), 2);
    rounded_amounts(&(base * rate), discount).after_discount
}

/// Computed position total for an Item, without aggregating the bill.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct ItemAmount {
    /// Original XML identifier.
    pub id: String,
    /// The calculated total, or None if operands are missing or invalid.
    pub total: Option<BigDecimal>,
}

/// GAEB tgItem/NotAppl and the X86 reference bills (BVBS AVA 3.3,
/// Item CBNEDCGI). A cancelled position contributes zero even if its
/// historical quantity and price are retained.
pub(super) fn item_total(item: &crate::rules::ItemFacts) -> Option<BigDecimal> {
    if item.status.cancelled {
        return Some(BigDecimal::from(0).with_scale(2));
    }
    if item.status.not_offered || item.invalid_discount {
        return None;
    }
    if item.implicit_one() {
        return Some(
            rounded_amounts(item.unit_price.as_ref()?.value(), item.discount.as_ref())
                .after_discount,
        );
    }
    Some(
        line_amounts(
            item.quantity.as_ref()?,
            item.unit_price.as_ref()?,
            item.discount.as_ref(),
        )
        .after_discount,
    )
}
