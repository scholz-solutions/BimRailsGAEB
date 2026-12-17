//! Computes item amounts, section subtotals and net and gross totals of a contract bill.
//! `Amounts` distributes section discounts over the VAT bases (GAEB 3.2 §4.6.16, 3.3/3.4 §4.6.17).
use super::{Position, priced_offer};
use crate::{
    Decimal, ItemAmount,
    bill::{MarkupReference, Portion},
    pricing::{Adjustment, Basis},
};
use bigdecimal::{BigDecimal, RoundingMode, Signed, Zero};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Contract values computed from positions, in the bill currency.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct BillTotal {
    /// Original `BoQ` ID.
    pub id: String,
    /// Net after section and bill adjustments, if all operands are known.
    pub net: Option<crate::Number>,
    /// Gross if VAT is known and can be allocated.
    pub gross: Option<crate::Number>,
}

pub(crate) struct Line<'a> {
    pub position: Position<'a>,
    pub vat: Option<Decimal>,
}

pub(crate) struct Section<'a> {
    pub id: String,
    pub parent: Option<usize>,
    pub adjustment: Option<Adjustment>,
    pub vat: Option<Decimal>,
    pub lines: Vec<Line<'a>>,
}

pub(crate) struct Contract<'a> {
    pub id: String,
    pub sections: Vec<Section<'a>>,
    pub omitted: HashSet<String>,
}

// GAEB 3.1 §2.8.2.11, 3.2–3.4 §4.5.4, 3.4 §12.2.3 MarkupItem 3–4.
// A reference can point into an earlier category of the same bill.
pub(super) fn referenced<'a, 'b: 'a>(
    lines: &[MarkupReference],
    omitted: &HashSet<String>,
    lookup: impl Fn(&str) -> Option<(&'a Position<'b>, &'a super::ItemFacts)>,
) -> Option<BigDecimal> {
    if lines.is_empty() {
        return None;
    }
    lines
        .iter()
        .map(|reference| {
            // GAEB 3.2–3.4 §§4.5.2, 4.5.4 and 3.4 §12.2.3 MarkupItem 3.
            // A rejected section is not a missing ID. Its items contribute zero.
            if omitted.contains(&reference.id) {
                return Some(BigDecimal::from(0));
            }
            let (line, facts) = lookup(&reference.id)?;
            if line.markup.is_some() {
                return None;
            }
            if line.item.facts.status.cancelled || line.unit_only || facts.status.not_offered {
                return Some(BigDecimal::from(0));
            }
            let amount = super::offer(line, facts).contribution.map(|n| n.0);
            match &reference.portion {
                None => amount,
                Some(Portion::Quantity(qty)) => facts.price_terms()?.total(Some(qty), false),
                Some(Portion::Share { sub, contract }) => {
                    share_of(&amount?, sub, contract.as_ref()?)
                }
            }
        })
        .sum()
}

/// The part `sub / contract` of a billed position amount, rounded half away
/// from zero to cents like every amount (GAEB 3.2 §4.6.16, 3.3/3.4 §4.6.17
/// point 1). A zero contract quantity has no share.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "The divisor is checked for zero and all operands have arbitrary precision"
)]
pub(crate) fn share_of(
    amount: &BigDecimal,
    sub: &Decimal,
    contract: &Decimal,
) -> Option<BigDecimal> {
    if contract.value().is_zero() {
        return None;
    }
    let exact = amount * sub.value() / contract.value();
    Some(exact.with_scale_round(2, RoundingMode::HalfUp))
}

type VatBases = BTreeMap<Option<BigDecimal>, BigDecimal>;

// tgVATPart/TotalNetPart (3.2–3.4). Integer cents avoid rounding a
// recurring ratio before distributing the last cent to the largest base.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "The cent denominator is checked for zero and the products use arbitrary precision integers"
)]
fn distribute(parts: &mut VatBases, before: &BigDecimal, after: &BigDecimal) -> Option<()> {
    if before == after {
        return Some(());
    }
    if parts.len() == 1 {
        parts.values_mut().next()?.clone_from(after);
        return Some(());
    }
    let denominator = before.with_scale(2).as_bigint_and_exponent().0;
    if denominator.is_zero() {
        return None;
    }
    // BTreeMap orders equal bases by increasing tax rate, max_by takes the last.
    let largest = parts.iter().max_by(|a, b| a.1.cmp(b.1))?.0.clone();
    let discount = (before - after).with_scale(2).as_bigint_and_exponent().0;
    let mut remaining = discount.clone();
    for base in parts.values_mut() {
        let product = base.with_scale(2).as_bigint_and_exponent().0 * &discount;
        let rounded = (product.abs() * 2u8 + denominator.abs()) / (denominator.abs() * 2u8);
        let share = rounded * product.signum() * denominator.signum();
        remaining -= &share;
        *base -= BigDecimal::new(share, 2);
    }
    *parts.get_mut(&largest)? -= BigDecimal::new(remaining, 2);
    Some(())
}

pub(super) struct Amounts {
    pub(super) incomplete: bool,
    pub(super) net: BigDecimal,
    bases: Option<VatBases>,
}

impl Default for Amounts {
    fn default() -> Self {
        Self {
            incomplete: false,
            net: BigDecimal::from(0).with_scale(2),
            bases: Some(BTreeMap::new()),
        }
    }
}

impl Amounts {
    pub(super) fn net_only() -> Self {
        Self {
            bases: None,
            ..Self::default()
        }
    }

    #[expect(
        clippy::arithmetic_side_effects,
        reason = "Each addend is an arbitrary precision amount at currency scale"
    )]
    pub(super) fn add(&mut self, vat: Option<&Decimal>, amount: &BigDecimal) {
        self.net += amount;
        if let Some(parts) = &mut self.bases {
            *parts.entry(vat.map(|v| v.value().clone())).or_default() += amount;
        }
    }

    #[expect(
        clippy::arithmetic_side_effects,
        reason = "Merging currency sums preserves scale and uses arbitrary precision coefficients"
    )]
    pub(super) fn merge(&mut self, other: Self) {
        self.incomplete |= other.incomplete;
        self.net += other.net;
        if let (Some(parts), Some(extra)) = (&mut self.bases, other.bases) {
            for (key, value) in extra {
                *parts.entry(key).or_default() += value;
            }
        } else {
            self.bases = None;
        }
    }

    // GAEB 3.2 §4.6.16, 3.3/3.4 §4.6.17 points 3–7 and tgTotals.
    pub(super) fn adjust(&mut self, change: &Adjustment) {
        let adjusted = change.apply(&self.net);
        if let Some(parts) = &mut self.bases
            && distribute(parts, &self.net, &adjusted).is_none()
        {
            self.bases = None;
        }
        self.net = adjusted;
    }

    pub(super) fn vat_basis(&self, rate: &Decimal) -> Option<BigDecimal> {
        let bases = self.bases.as_ref()?;
        if bases.is_empty() || bases.contains_key(&None) {
            return None;
        }
        Some(
            bases
                .get(&Some(rate.value().clone()))
                .cloned()
                .unwrap_or_default(),
        )
    }

    // GAEB 3.1 §9.1, 3.2/3.3 §11.4.2, 3.4 §12.4.2. Round VAT once per rate.
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "Currency and percentage scales add, coefficients are arbitrary precision"
    )]
    pub(super) fn gross(&self) -> Option<BigDecimal> {
        let bases = self.bases.as_ref()?;
        if bases.is_empty() {
            return None;
        }
        let mut gross = self.net.clone();
        for (rate, base) in bases {
            gross += (base * rate.as_ref()? * BigDecimal::new(1.into(), 2))
                .with_scale_round(2, RoundingMode::HalfUp);
        }
        Some(gross)
    }
}

impl Contract<'_> {
    fn calculate(&self, mut record: impl FnMut(&str, Option<&BigDecimal>)) -> Option<Amounts> {
        let items: HashMap<_, _> = self
            .sections
            .iter()
            .flat_map(|s| &s.lines)
            .filter_map(|line| Some((line.position.item.id.as_deref()?, &line.position)))
            .collect();
        let mut totals: Vec<_> = self.sections.iter().map(|_| Amounts::default()).collect();
        for (index, section) in self.sections.iter().enumerate().rev() {
            let mut subtotal = totals.pop()?;
            let mut basis = Basis::default();
            for line in &section.lines {
                let p = &line.position;
                let list = referenced(&p.references, &self.omitted, |id| {
                    items.get(id).map(|&item| (item, &item.item.facts))
                });
                let value = priced_offer(
                    &mut basis,
                    p,
                    &p.item.facts,
                    p.percentage.as_ref(),
                    list.as_ref(),
                )
                .contribution
                .map(|n| n.0);
                // BVBS AVA 3.3 §4.5: the XML retains nominal prices even for unselected alternatives.
                if !p.unit_only && !p.item.facts.status.cancelled {
                    record(p.item.id.as_deref()?, value.as_ref());
                }
                if let Some(value) = value {
                    subtotal.add(line.vat.as_ref().or(section.vat.as_ref()), &value);
                } else {
                    subtotal.incomplete = true;
                }
            }
            if let Some(change) = &section.adjustment {
                subtotal.adjust(change);
            }
            if let Some(parent) = section.parent {
                record(&section.id, (!subtotal.incomplete).then_some(&subtotal.net));
                totals.get_mut(parent)?.merge(subtotal);
            } else if index == 0 {
                return (!subtotal.incomplete).then_some(subtotal);
            }
        }
        None
    }

    pub(crate) fn amounts(self) -> Vec<ItemAmount> {
        let mut rows = vec![];
        let _ = self.calculate(|id, value| {
            rows.push(ItemAmount {
                id: id.into(),
                total: value.cloned().map(crate::Number),
            });
        });
        rows
    }

    pub(crate) fn total(self) -> BillTotal {
        let amounts = self.calculate(|_, _| {});
        BillTotal {
            id: self.id,
            gross: amounts.as_ref().and_then(Amounts::gross).map(crate::Number),
            net: amounts.map(|a| crate::Number(a.net)),
        }
    }
}
