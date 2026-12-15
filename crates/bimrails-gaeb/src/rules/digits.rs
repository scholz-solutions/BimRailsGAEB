use super::{ALL, BILLS, Rule};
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

const SOURCE: &str = "GAEB 3.1–3.4 §2.1.2";

pub(crate) const QUANTITY_DIGITS: usize = 8;

pub(crate) static RULES: &[Rule<Width>] = &[
    Rule {
        code: "item.quantity-digits",
        source: SOURCE,
        message: "an item quantity permits at most 8 integer digits",
        versions: ALL,
        phases: BILLS,
        violated: |v| matches!(v, Width::Quantity(n) if *n > QUANTITY_DIGITS),
    },
    Rule {
        code: "item.price-digits",
        source: SOURCE,
        message: "a unit price or component permits at most 10 integer digits",
        versions: ALL,
        phases: BILLS,
        violated: |v| matches!(v, Width::UnitPrice(n) if *n > 10),
    },
    Rule {
        code: "item.total-digits",
        source: SOURCE,
        message: "an item total permits at most 11 integer digits",
        versions: ALL,
        phases: BILLS,
        violated: |v| matches!(v, Width::Total(n) if *n > 11),
    },
    Rule {
        code: "item.price-decimals",
        source: "GAEB 3.1–3.4 §2.1.2 and tgPrjInfo/UPFracDig",
        message: "a unit price or component has more decimals than PrjInfo/UPFracDig requests",
        versions: ALL,
        phases: BILLS,
        violated: |v| matches!(v, Width::PriceFraction { digits, allowed } if digits > allowed),
    },
];
