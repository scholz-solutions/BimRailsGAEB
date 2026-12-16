//! Elemental costing: cost elements, their cost approaches and the unit cost of each approach.
//! For comparison with an external bill, elements resolve to an OZ through
//! their project bill reference (GAEB 3.3/3.4 §§10.1–2).

use crate::{
    Decimal, PositionNumber,
    reconcile::{Bill, CostElement, Project},
};
use bigdecimal::{BigDecimal, Signed, Zero};
use std::collections::BTreeMap;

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

#[derive(Debug)]
/// Construction elements and the corresponding cost approaches.
pub struct ElementalCosting {
    pub(crate) offset: usize,
    pub(crate) currency: Option<String>,
    pub(crate) elements: Option<Vec<Element>>,
    pub(crate) bills: BTreeMap<BillId, EmbeddedBill>,
}

// Lib5x tgElementalCosting/BoQ. Retain document order even for absent or duplicate IDs.
#[derive(Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) struct BillId {
    pub offset: usize,
    pub id: Option<String>,
}

#[derive(Debug)]
pub(crate) struct EmbeddedBill {
    pub prices: Option<Bill>,
    pub approaches: Vec<CostApproach>,
}

#[derive(Debug)]
pub(crate) struct Element {
    pub offset: usize,
    pub number: Option<PositionNumber>,
    pub value: CostElement,
    pub references: Vec<ProjectReference>,
}

#[derive(Debug)]
pub(crate) struct ProjectReference {
    pub offset: usize,
    pub bill: String,
    pub number: String,
}

pub(crate) struct Fault(pub usize, pub &'static str, pub &'static str);

impl Element {
    // GAEB 3.3/3.4 §§10.1–2 and Lib5x tgProjectBoQItemRef.
    fn referenced(&self, project: &Project<'_>) -> Result<PositionNumber, Fault> {
        match self.references.as_slice() {
            [] => Err(Fault(
                self.offset,
                "bill.reference",
                "missing project bill reference",
            )),
            [item] => project.resolve(&item.bill, &item.number).ok_or(Fault(
                item.offset,
                "bill.reference",
                "invalid project bill reference",
            )),
            [_, extra, ..] => Err(Fault(
                extra.offset,
                "bill.ambiguous",
                "multiple project references for one amount",
            )),
        }
    }
}

impl ElementalCosting {
    /// Currency shared by the embedded bills.
    #[must_use]
    pub fn currency(&self) -> Option<&str> {
        self.currency.as_deref()
    }

    /// Cost approaches in element order.
    pub fn approaches(&self) -> impl Iterator<Item = &CostApproach> {
        self.bills.values().flat_map(|bill| &bill.approaches)
    }

    pub(crate) fn for_comparison(
        &self,
        other: Option<&Self>,
    ) -> Result<Option<&EmbeddedBill>, Fault> {
        let mut bills = self.bills.iter();
        let first = bills.next();
        if let Some((extra, _)) = bills.next() {
            return Err(Fault(
                extra.offset,
                "bill.ambiguous",
                "expected a single BoQ",
            ));
        }
        if other.is_some_and(|costs| costs.bills.is_empty()) {
            return Ok(None);
        }
        Ok(first.map(|(_, bill)| bill))
    }

    // GAEB 3.3/3.4 §§10.1–2. Native comparisons use element numbers independently
    // of project references; only comparison with an external bill resolves them.
    pub(crate) fn catalog(&self, project: Option<&Project<'_>>) -> Result<Bill, Fault> {
        let elements =
            self.elements
                .as_ref()
                .ok_or(Fault(self.offset, "gaeb.missing", "missing ECBody"))?;
        let mut items = Vec::with_capacity(elements.len());
        for element in elements {
            let number = match project {
                Some(bill) => element.referenced(bill)?,
                None => element.number.clone().ok_or(Fault(
                    element.offset,
                    "bill.number",
                    "missing cost element identifier",
                ))?,
            };
            items.push((number, element.value.total(), element.offset));
        }
        Ok(Bill {
            currency: self.currency.clone(),
            name: None,
            items,
        })
    }
}
