//! Rules on the digit limits of quantities, unit prices and totals.
//! GAEB §2.1.2 limits the integer part apart from the XSD `totalDigits` facet.
use super::{Rule, generated};
use crate::Decimal;

#[derive(Debug)]
pub(crate) enum Width {
    Quantity(usize),
    UnitPrice(usize),
    Total(usize),
    /// Significant fraction digits of a unit price and the PrjInfo/UPFracDig limit.
    PriceFraction {
        digits: usize,
        allowed: usize,
    },
}

// XSD totalDigits also counts the fractional part. §2.1.2 limits the integer part separately.
pub(crate) fn integer_digits(amount: &Decimal) -> usize {
    let value = amount.lexical().trim().trim_start_matches(['+', '-']);
    let integral = value.split_once('.').map_or(value, |(whole, _)| whole);
    integral.trim_start_matches('0').len()
}

// Fraction digits after removing trailing zeros: "1.250" has two.
pub(crate) fn fraction_digits(amount: &Decimal) -> usize {
    let value = amount.lexical().trim();
    value
        .split_once('.')
        .map_or(0, |(_, fraction)| fraction.trim_end_matches('0').len())
}

pub(crate) const QUANTITY_DIGITS: usize = 8;

pub(crate) static RULES: &[Rule<Width>] = &[
    Rule {
        meta: &generated::ITEM_QUANTITY_DIGITS,
        violated: |v| matches!(v, Width::Quantity(n) if *n > QUANTITY_DIGITS),
    },
    Rule {
        meta: &generated::ITEM_PRICE_DIGITS,
        violated: |v| matches!(v, Width::UnitPrice(n) if *n > 10),
    },
    Rule {
        meta: &generated::ITEM_TOTAL_DIGITS,
        violated: |v| matches!(v, Width::Total(n) if *n > 11),
    },
    Rule {
        meta: &generated::ITEM_PRICE_DECIMALS,
        violated: |v| matches!(v, Width::PriceFraction { digits, allowed } if digits > allowed),
    },
];
