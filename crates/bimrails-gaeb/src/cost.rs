//! Cost approaches and the unit cost of each approach (GAEB 3.2 §10.2, 3.3/3.4 §10.3.2).

use crate::Decimal;
use bigdecimal::{BigDecimal, Signed, Zero};
use std::borrow::Cow;

/// One cost entry in an LV, with its effective unit and value in the LV currency.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct CostApproach {
    /// ID of the containing item.
    pub item_id: String,
    /// Reference to the bill's main cost type.
    pub key: String,
    /// Local unit or the referenced cost type's unit.
    pub unit: String,
    /// Original cost quantity.
    pub quantity: Option<Decimal>,
    /// Original performance factor.
    pub performance: Option<Decimal>,
    /// Original calculation value.
    pub value: Option<Decimal>,
    /// Cost per unit rounded to cents. A missing performance divides by one;
    /// a missing value or quantity, or a zero quantity or performance, leaves
    /// the result open.
    pub unit_cost: Option<crate::Number>,
}

// GAEB 3.2 §10.2, 3.3/3.4 §10.3.2: K/E = KW × Leistung / Kostenansatz-Menge.
// The performance "kann als Divisor ... verwendet werden": without it the
// value is not divided, a factor of one. Each tgDecimal_13_3 operand is an
// integer in thousandths. Divide once in cents, rounding ties away from zero.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Nonzero quantity yields a positive denominator and all mill products use arbitrary precision integers"
)]
pub(crate) fn unit_cost(
    quantity: Option<&Decimal>,
    performance: Option<&Decimal>,
    value: Option<&Decimal>,
) -> Option<BigDecimal> {
    let mills = |n: &Decimal| n.value().with_scale(3).into_bigint_and_scale().0;
    let qty = mills(quantity?);
    let factor = performance.map_or_else(|| 1000.into(), mills);
    if qty.is_zero() || factor.is_zero() {
        return None;
    }
    let numerator = mills(value?) * factor;
    let denominator = qty.abs() * 10u8;
    let cents = (numerator.abs() + &denominator / 2u8) / denominator;
    let negative = numerator.is_negative() != qty.is_negative();
    Some(BigDecimal::new(if negative { -cents } else { cents }, 2))
}

// GAEB Lib tgCostType/@Key and tgCostApproach/@Key use xs:normalizedString.
pub(crate) fn cost_key(key: Option<&str>) -> Option<Cow<'_, str>> {
    key.map(normalized_key)
}

// XSD 1.0 §3.3.1 replaces whitespace left by character references without collapsing it.
pub(crate) fn normalized_key(key: &str) -> Cow<'_, str> {
    let whitespace = ['\t', '\r', '\n'];
    if key.contains(whitespace) {
        Cow::Owned(key.replace(whitespace, " "))
    } else {
        Cow::Borrowed(key)
    }
}
