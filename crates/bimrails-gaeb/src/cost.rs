use crate::Decimal;
use bigdecimal::{BigDecimal, Signed, Zero};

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
    /// Cost per unit rounded to cents. Missing operands or a zero quantity or
    /// performance leave the result open.
    pub unit_cost: Option<BigDecimal>,
}

// GAEB 3.2 §10.2, 3.3/3.4 §10.3.2. Each tgDecimal_13_3 operand is an
// integer in thousandths. Divide once in cents, rounding ties away from zero.
pub(crate) fn unit_cost(
    quantity: Option<&Decimal>,
    performance: Option<&Decimal>,
    value: Option<&Decimal>,
) -> Option<BigDecimal> {
    let mills = |n: &Decimal| n.value().with_scale(3).into_bigint_and_scale().0;
    let qty = mills(quantity?);
    let factor = mills(performance?);
    if qty.is_zero() || factor.is_zero() {
        return None;
    }
    let numerator = mills(value?) * factor;
    let denominator = qty.abs() * 10u8;
    let cents = (numerator.abs() + &denominator / 2u8) / denominator;
    let negative = numerator.is_negative() != qty.is_negative();
    Some(BigDecimal::new(if negative { -cents } else { cents }, 2))
}
