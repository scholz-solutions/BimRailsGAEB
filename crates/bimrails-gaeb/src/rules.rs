//! Business checks on values projected by the translator.
use crate::{Decimal, Profile};
use bigdecimal::BigDecimal;

/// An item observation, including contradictory combinations for diagnostics.
/// Invalid combinations must never be treated as an accepted price.
#[derive(Default, Debug)]
pub(super) struct ItemFacts {
    pub unit_price: Option<Decimal>,
    pub components: Vec<Decimal>,
    pub free_quantity: bool,
    pub quantity: Option<Decimal>,
    pub status: OfferStatus,
    pub discount: Option<Decimal>,
    pub invalid_discount: bool,
    pub split_count: usize,
}

#[derive(Default, Debug)]
pub(super) struct OfferStatus {
    pub not_offered: bool,
    pub cancelled: bool,
}

#[derive(Debug)]
pub(crate) struct ObservedItem {
    pub id: Option<String>,
    pub offset: usize,
    pub facts: ItemFacts,
}

pub(super) struct Rule {
    pub code: &'static str,
    pub source: &'static str,
    pub message: &'static str,
    versions: &'static [&'static str],
    phases: &'static [&'static str],
    violated: fn(&ItemFacts) -> bool,
}

fn inconsistent_components(item: &ItemFacts) -> bool {
    item.unit_price.as_ref().is_some_and(|price| {
        !item.components.is_empty()
            && item
                .components
                .iter()
                .map(Decimal::value)
                .sum::<BigDecimal>()
                != *price.value()
    })
}

const AWARD_PHASES: &[&str] = &[
    "80", "81", "82", "83", "84", "85", "86", "87", "83Z", "84Z", "86ZR", "86ZE",
];
const ALL: &[&str] = &["3.1", "3.2", "3.3", "3.4"];
const SINCE_32: &[&str] = &["3.2", "3.3", "3.4"];
const FREE_QUANTITY: &str = "GAEB 3.1 §2.8.2.8, 3.2 §4.6.10, 3.3/3.4 §4.6.11";

static RULES: &[Rule] = &[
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
        source: FREE_QUANTITY,
        message: "a free quantity must not require a split",
        versions: ALL,
        phases: &["83", "83Z"],
        violated: |i| i.free_quantity && i.split_count > 0,
    },
    Rule {
        code: "item.not-offered",
        source: "GAEB 3.2 §4.6.3, 3.3/3.4 §4.6.4",
        message: "a position marked NotOffered cannot carry a unit price, including zero",
        versions: SINCE_32,
        phases: &["84", "84Z"],
        violated: |i| i.status.not_offered && i.unit_price.is_some(),
    },
    // 3.1 §2.8.2.1 explicitly allows a difference here.
    Rule {
        code: "item.price-components",
        source: "GAEB 3.2 §4.6.4, 3.3/3.4 §4.6.5",
        message: "the unit price must equal the sum of its components",
        versions: SINCE_32,
        phases: AWARD_PHASES,
        violated: inconsistent_components,
    },
];

impl Rule {
    pub(super) fn violated_by(&self, item: &ItemFacts) -> bool {
        (self.violated)(item)
    }
}

pub(super) fn applicable(profile: Profile) -> Vec<&'static Rule> {
    RULES
        .iter()
        .filter(|r| r.versions.contains(&profile.version) && r.phases.contains(&profile.phase))
        .collect()
}
