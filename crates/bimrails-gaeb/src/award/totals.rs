use super::{Basis, Position};
use crate::{Decimal, ItemAmount, pricing::rounded_amounts};
use bigdecimal::{BigDecimal, RoundingMode, Signed, Zero};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Contract values computed from positions, in the bill currency.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct BillTotal {
    /// Original `BoQ` ID.
    pub id: String,
    /// Net after section and bill adjustments, if all operands are known.
    pub net: Option<BigDecimal>,
    /// Gross if VAT is known and can be allocated.
    pub gross: Option<BigDecimal>,
}

#[derive(Debug)]
pub(crate) enum Adjustment {
    Percent(Decimal),
    Amount(Decimal),
    Lump(Decimal),
}

impl Adjustment {
    pub fn apply(&self, net: &BigDecimal) -> BigDecimal {
        match self {
            Self::Percent(percent) => rounded_amounts(net, Some(percent)).after_discount,
            Self::Amount(value) => net - value.value(),
            Self::Lump(value) => value.value().clone(),
        }
    }
}

#[derive(Debug)]
pub(crate) struct Reference {
    pub id: String,
    pub quantity: Option<Decimal>,
}

pub(crate) struct Line {
    pub position: Position,
    pub vat: Option<Decimal>,
}

pub(crate) struct Section {
    pub id: String,
    pub parent: Option<usize>,
    pub adjustment: Option<Adjustment>,
    pub vat: Option<Decimal>,
    pub lines: Vec<Line>,
}

pub(crate) struct Contract {
    pub id: String,
    pub sections: Vec<Section>,
    pub omitted: HashSet<String>,
}

// GAEB 3.1 §2.8.2.11, 3.2–3.4 §4.5.4, 3.4 §12.2.3 MarkupItem 3–4.
// A reference can point into an earlier category of the same bill.
pub(super) fn referenced<'a>(
    lines: &[Reference],
    omitted: &HashSet<String>,
    lookup: impl Fn(&str) -> Option<(&'a Position, &'a super::ItemFacts)>,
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
            if let Some(qty) = &reference.quantity {
                if facts.invalid_discount {
                    return None;
                }
                return Some(
                    crate::line_amounts(qty, facts.unit_price.as_ref()?, facts.discount.as_ref())
                        .after_discount,
                );
            }
            super::offer(line, facts).contribution
        })
        .sum()
}

type VatBases = BTreeMap<Option<BigDecimal>, BigDecimal>;

// tgVATPart/TotalNetPart (3.2–3.4). Integer cents avoid rounding a
// recurring ratio before distributing the last cent to the largest base.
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

    pub(super) fn add(&mut self, vat: Option<&Decimal>, amount: &BigDecimal) {
        self.net += amount;
        if let Some(parts) = &mut self.bases {
            *parts.entry(vat.map(|v| v.value().clone())).or_default() += amount;
        }
    }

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

impl Contract {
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
                let value = basis
                    .price(p, &p.item.facts, p.percentage.as_ref(), list.as_ref())
                    .contribution;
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

    pub fn amounts(self) -> Vec<ItemAmount> {
        let mut rows = vec![];
        let _ = self.calculate(|id, value| {
            rows.push(ItemAmount {
                id: id.into(),
                total: value.cloned(),
            });
        });
        rows
    }

    pub fn total(self) -> BillTotal {
        let amounts = self.calculate(|_, _| {});
        BillTotal {
            id: self.id,
            gross: amounts.as_ref().and_then(Amounts::gross),
            net: amounts.map(|a| a.net),
        }
    }
}
