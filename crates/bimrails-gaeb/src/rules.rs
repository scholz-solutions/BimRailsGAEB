//! Business checks on values projected by the translator.
pub(super) mod contents;
pub(super) mod costs;
pub(super) mod digits;
pub(super) mod invoice;
pub(super) mod numbering;
pub(super) mod order;
pub(super) mod structure;
pub(super) mod sustainability;
pub(super) mod takeoff;
pub(super) mod text;
use crate::{Decimal, Profile};
use bigdecimal::BigDecimal;

/// An item observation, including contradictory combinations for diagnostics.
/// Invalid combinations must never be treated as an accepted price.
#[derive(Default, Debug, Eq, Hash, PartialEq)]
pub(super) struct ItemFacts {
    pub unit_price: Option<Decimal>,
    pub components: Vec<Option<Decimal>>,
    pub free_quantity: bool,
    pub lump_sum: LumpSum,
    pub quantity: Option<Decimal>,
    pub status: OfferStatus,
    pub discount: Option<Decimal>,
    pub invalid_discount: bool,
    pub allocations: Vec<Option<Allocation>>,
    pub content: contents::Content,
}

#[derive(Debug, Eq, Hash, PartialEq)]
pub(super) enum Allocation {
    Quantity(Decimal),
    Percent(Decimal),
}

#[derive(Default, Debug, Eq, Hash, PartialEq)]
pub(super) struct LumpSum {
    pub declared: bool,
    pub without_total: bool,
    pub unit: Option<String>,
    pub malformed_quantity: bool,
}

impl ItemFacts {
    // GAEB 3.1 §2.7.5.1, 3.2–3.4 §4.5.1. A missing lump-sum quantity
    // implies one for pricing without adding a Qty element to the source.
    pub fn implicit_one(&self) -> bool {
        self.lump_sum.declared
            && self.quantity.is_none()
            && !self.lump_sum.malformed_quantity
            && !self.free_quantity
    }
}

#[derive(Default, Debug, Eq, Hash, PartialEq)]
pub(super) struct OfferStatus {
    pub not_offered: bool,
    pub cancelled: bool,
    pub full_alternative: bool,
}

#[derive(Debug)]
pub(crate) struct ObservedItem {
    pub is_markup: bool,
    pub id: Option<String>,
    pub offset: usize,
    pub end: usize,
    pub facts: ItemFacts,
    pub sub_prices: Vec<(usize, ItemFacts)>,
}

pub(crate) struct Rule<T> {
    pub code: &'static str,
    pub source: &'static str,
    pub message: &'static str,
    versions: &'static [&'static str],
    phases: &'static [&'static str],
    violated: fn(&T) -> bool,
}

impl<T> Rule<T> {
    pub(super) fn applies(&self, profile: Profile) -> bool {
        self.versions.contains(&profile.version) && self.phases.contains(&profile.phase)
    }

    pub fn rejects(&self, profile: Profile, facts: &T) -> bool {
        self.applies(profile) && (self.violated)(facts)
    }
}

fn inconsistent_components(item: &ItemFacts) -> bool {
    item.unit_price.as_ref().is_some_and(|price| {
        item.components.iter().any(Option::is_some)
            && item
                .components
                .iter()
                .flatten()
                .map(Decimal::value)
                .sum::<BigDecimal>()
                != *price.value()
    })
}

fn inconsistent_split(item: &ItemFacts) -> bool {
    let Some(qty) = item.quantity.as_ref().map(Decimal::value) else {
        return false;
    };
    let mut assigned = BigDecimal::from(0);
    for part in &item.allocations {
        assigned += match part {
            Some(Allocation::Quantity(q)) => q.value() * 100,
            Some(Allocation::Percent(p)) => qty * p.value(),
            None => return false,
        };
    }
    !item.allocations.is_empty() && assigned != qty * 100
}

pub(super) fn exceeds_lump_sum(quantity: &Decimal) -> bool {
    quantity.value() > &BigDecimal::from(1)
}

const AWARD_PHASES: &[&str] = &[
    "80", "81", "82", "83", "84", "85", "86", "87", "88", "83Z", "84Z", "86ZR", "86ZE",
];
const ALL: &[&str] = &["3.1", "3.2", "3.3", "3.4"];
const SINCE_32: &[&str] = &["3.2", "3.3", "3.4"];
const ITEM_RULES_80_86: &str = "GAEB 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3";
pub(super) const ORDINARY_BILLS: &[&str] = &["80", "81", "82", "83", "84", "85", "86"];
const FREE_QUANTITY: &str = "GAEB 3.1 §2.8.2.8, 3.2 §4.6.10, 3.3/3.4 §4.6.11";

pub(super) const LUMP_SUM: &str = "GAEB 3.1 §2.7.5.1, 3.2–3.4 §4.5.1";
const BILLS: &[&str] = &[
    "50.1", "50.2", "51.1", "51.2", "52", "80", "81", "82", "83", "84", "85", "86", "87", "88",
    "89", "89B", "83Z", "84Z", "86ZR", "86ZE",
];

// 3.1 §2.8.2.1 explicitly allows a difference here.
pub(super) const PRICE_COMPONENTS: Rule<ItemFacts> = Rule {
    code: "item.price-components",
    source: "GAEB 3.2 §§4.4.2, 4.6.4, 10.2, 3.3/3.4 §§4.4.2, 4.6.5, 10.3.2",
    message: "the unit price must equal the sum of its components",
    versions: SINCE_32,
    phases: structure::CONTRACT_PHASES,
    violated: inconsistent_components,
};

pub(super) const NOT_OFFERED: Rule<ItemFacts> = Rule {
    code: "item.not-offered",
    source: "GAEB 3.2 §4.6.3, 3.3/3.4 §4.6.4",
    message: "a position marked NotOffered cannot carry a unit price, including zero",
    versions: SINCE_32,
    phases: &["84", "84Z"],
    violated: |i| i.status.not_offered && i.unit_price.is_some(),
};

pub(super) const MISSING_OFFER: Rule<ItemFacts> = Rule {
    code: "item.offer-missing",
    source: NOT_OFFERED.source,
    message: "an item requires a unit price or NotOffered=Yes",
    versions: SINCE_32,
    phases: &["84"],
    violated: |i| !i.status.not_offered && i.unit_price.is_none(),
};

pub(super) static ITEM_RULES: &[Rule<ItemFacts>] = &[
    Rule {
        code: "item.free-quantity",
        source: FREE_QUANTITY,
        message: "a free quantity must not be specified by the issuer",
        versions: ALL,
        phases: &["83", "83Z"],
        violated: |i| i.free_quantity && i.quantity.is_some(),
    },
    Rule {
        code: "item.free-split",
        source: ITEM_RULES_80_86,
        message: "a free quantity must not require a split",
        versions: ALL,
        phases: ORDINARY_BILLS,
        violated: |i| i.free_quantity && !i.allocations.is_empty(),
    },
    Rule {
        code: "item.split-total",
        source: ITEM_RULES_80_86,
        message: "allocated quantities must sum to the position quantity",
        versions: ALL,
        phases: ORDINARY_BILLS,
        violated: inconsistent_split,
    },
    Rule {
        code: "item.lump-free",
        source: "GAEB 3.1 §2.7.5.5, 3.2–3.4 §4.5.5",
        message: "a lump sum cannot have a free quantity",
        versions: ALL,
        phases: BILLS,
        violated: |i| i.lump_sum.declared && i.free_quantity,
    },
    Rule {
        code: "item.lump-quantity",
        source: LUMP_SUM,
        message: "an explicit lump-sum quantity must be one",
        versions: ALL,
        phases: AWARD_PHASES,
        violated: |i| i.lump_sum.declared && i.quantity.as_ref().is_some_and(|q| q.value() != 1),
    },
    Rule {
        code: "item.lump-invoice",
        source: LUMP_SUM,
        message: "an invoiced lump-sum quantity must not exceed one",
        versions: ALL,
        phases: &["89", "89B"],
        violated: |i| i.lump_sum.declared && i.quantity.as_ref().is_some_and(exceeds_lump_sum),
    },
    Rule {
        code: "item.lump-unit",
        source: "GAEB 3.1 §2.7.5.1",
        message: "a lump-sum unit must be psch, PSCH or Psch",
        versions: &["3.1"],
        phases: AWARD_PHASES,
        violated: |i| {
            i.lump_sum.declared
                && !matches!(i.lump_sum.unit.as_deref(), Some("psch" | "PSCH" | "Psch"))
        },
    },
    Rule {
        code: "item.lump-provisional",
        source: "GAEB 3.1 §2.7.5.1",
        message: "a provisional lump sum without total requires an explicit quantity",
        versions: &["3.1"],
        phases: AWARD_PHASES,
        violated: |i| i.lump_sum.declared && i.lump_sum.without_total && i.quantity.is_none(),
    },
    NOT_OFFERED,
    MISSING_OFFER,
    PRICE_COMPONENTS,
];

pub(super) fn check<'a, T: 'static>(
    profile: Profile,
    rules: &'static [Rule<T>],
    observations: impl Iterator<Item = (usize, &'a T)>,
    mut report: impl FnMut(usize, &'static str, String),
) {
    let applicable: Vec<_> = rules.iter().filter(|r| r.applies(profile)).collect();
    for (offset, facts) in observations {
        for rule in applicable.iter().filter(|r| (r.violated)(facts)) {
            report(
                offset,
                rule.code,
                format!("{} ({})", rule.message, rule.source),
            );
        }
    }
}
