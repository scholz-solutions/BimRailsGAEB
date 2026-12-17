//! Cost approaches and the unit cost of each approach (GAEB 3.2 §10.2, 3.3/3.4 §10.3.2).

use crate::{
    At, Decimal, Diagnostic,
    bill::entry,
    generated::central::{self, Element},
    locations::Source,
    rules::costs::definitions,
};
use bigdecimal::{BigDecimal, Signed, Zero};
use std::{borrow::Cow, collections::HashMap};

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

fn blank(value: &str) -> bool {
    value.trim().is_empty()
}

// The items of a bill, in document order.
fn items(bill: &central::BoQ) -> impl Iterator<Item = &central::Item> {
    entry::entries("BoQ", Element::BoQ(bill))
        .into_iter()
        .filter_map(|(_, entry)| entry.item())
}

fn units(bill: &central::BoQ) -> HashMap<Cow<'_, str>, Option<String>> {
    let mut units = HashMap::new();
    for kind in definitions(bill) {
        if let Some(key) = cost_key(kind.key.as_deref()) {
            units
                .entry(key)
                .and_modify(|unit| *unit = None)
                .or_insert_with(|| kind.cost_type_unit.clone());
        }
    }
    units
}

fn approach(
    item: &central::Item,
    node: &central::CostApproach,
    catalog: &HashMap<Cow<'_, str>, Option<String>>,
    src: Source<'_>,
) -> Result<CostApproach, Diagnostic> {
    let id = item
        .id
        .as_deref()
        .ok_or_else(|| src.error(At::of(item.at), "gaeb.missing", "missing Item/@ID"))?;
    let normalized = cost_key(node.key.as_deref())
        .ok_or_else(|| src.error(At::of(node.at), "gaeb.missing", "missing CostApproach/@Key"))?;
    let key = normalized.as_ref();
    // GAEB 3.2 §10.2, 3.3/3.4 §10.3.2. Keys are local to the containing BoQ.
    // A blank unit is no unit transferred, so the cost type's unit applies.
    let unit = node
        .cost_approach_qu
        .clone()
        .filter(|s| !blank(s))
        .or_else(|| catalog.get(key)?.clone())
        .filter(|s| !blank(s))
        .ok_or_else(|| {
            src.error(
                At::of(node.at),
                "cost.unit",
                "missing or ambiguous unit (GAEB 3.2 §10.2, 3.3/3.4 §10.3.2)",
            )
        })?;
    let number = |value: Option<&Decimal>, name| match value {
        Some(v) if !v.fits(13, 3) => Err(src.error(
            At::child(node.at, name),
            "gaeb.number",
            "expected tgDecimal_13_3",
        )),
        _ => Ok(value.cloned()),
    };
    let quantity = number(node.cost_approach_qty.as_ref(), "CostApproachQty")?;
    let performance = number(node.performance.as_ref(), "Performance")?;
    let value = number(node.value_.as_ref(), "Value")?;
    Ok(CostApproach {
        item_id: id.to_owned(),
        key: normalized.into_owned(),
        unit,
        unit_cost: unit_cost(quantity.as_ref(), performance.as_ref(), value.as_ref())
            .map(crate::Number),
        quantity,
        performance,
        value,
    })
}

/// The cost approaches of a bill in document order, each resolved or refused.
pub(crate) fn approaches(
    bill: &central::BoQ,
    src: Source<'_>,
) -> Vec<Result<CostApproach, Diagnostic>> {
    let catalog = units(bill);
    items(bill)
        .flat_map(|item| item.cost_approach.iter().map(move |node| (item, node)))
        .map(|(item, node)| approach(item, node, &catalog, src))
        .collect()
}
