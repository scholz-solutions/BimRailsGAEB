//! Business checks on values projected by the translator.
pub(super) mod contents;
pub(super) mod costs;
pub(super) mod digits;
mod evaluation;
pub(crate) use evaluation::Observations;
pub(super) mod invoice;
pub(super) mod numbering;
pub(super) mod order;
pub(super) mod structure;
pub(super) mod sustainability;
pub(super) mod takeoff;
pub(super) mod text;
use crate::{
    Decimal, Version,
    Version::{V31, V32, V33, V34},
    pricing::PriceTerms,
};
use bigdecimal::BigDecimal;

#[derive(Clone, Debug)]
pub(crate) struct Issue {
    pub code: &'static str,
    pub offset: usize,
    pub message: String,
    pub source: &'static str,
}

impl Issue {
    pub(crate) fn new(
        offset: usize,
        code: &'static str,
        detail: &str,
        source: &'static str,
    ) -> Self {
        Self {
            offset,
            code,
            message: detail.into(),
            source,
        }
    }
}

/// An item observation, including contradictory combinations for diagnostics.
/// Invalid combinations must never be treated as an accepted price.
#[derive(Clone, Default, Debug, Eq, Hash, PartialEq)]
pub(super) struct ItemFacts {
    pub unit_price: Option<Decimal>,
    pub components: Vec<Option<Decimal>>,
    pub free_quantity: bool,
    pub lump_sum: LumpSum,
    pub quantity: Option<Decimal>,
    billed_quantity: Option<Box<Decimal>>,
    pub status: OfferStatus,
    pub discount: Option<Decimal>,
    invalid_discount: bool,
    malformed_quantity: bool,
    pub allocations: Vec<Option<Allocation>>,
    pub content: contents::Content,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(super) enum Allocation {
    Quantity(Decimal),
    Percent(Decimal),
}

#[derive(Clone, Default, Debug, Eq, Hash, PartialEq)]
pub(super) struct LumpSum {
    pub declared: bool,
    pub without_total: bool,
    pub unit: Option<String>,
}

impl ItemFacts {
    pub(crate) fn bid(
        unit_price: Option<Decimal>,
        quantity: Option<Decimal>,
        components: Vec<Option<Decimal>>,
        discount: Option<Decimal>,
    ) -> Self {
        Self {
            unit_price,
            components,
            quantity,
            discount,
            ..Self::default()
        }
    }

    pub(crate) fn observe_quantity(&mut self, quantity: Option<Decimal>) {
        self.malformed_quantity |= quantity.is_none();
        self.quantity = quantity;
    }

    // tgItem allows both Qty (basis for QtySplit) and BillQty (X89/B).
    pub(crate) fn observe_billing(&mut self, quantity: Option<Decimal>) {
        self.malformed_quantity |= quantity.is_none();
        self.billed_quantity = quantity.map(Box::new);
    }

    pub(crate) fn priced_quantity(&self) -> Option<&Decimal> {
        self.billed_quantity.as_deref().or(self.quantity.as_ref())
    }

    pub(crate) fn observe_discount(&mut self, discount: Option<Decimal>) {
        self.invalid_discount = discount.is_none();
        self.discount = discount;
    }

    // Item 6, GAEB 3.3 §11.2.3 and 3.4 §12.2.3.
    pub(crate) fn has_whole_split(&self) -> bool {
        matches!((&self.quantity, self.allocations.as_slice()),
            (Some(qty), [Some(Allocation::Quantity(part))]) if qty.value() == part.value())
    }

    pub(crate) fn stated_price(&self) -> PriceTerms<'_> {
        PriceTerms {
            unit_price: self.unit_price.as_ref(),
            discount: self.discount.as_ref(),
        }
    }

    pub(crate) fn price_terms(&self) -> Option<PriceTerms<'_>> {
        (!self.status.not_offered && !self.invalid_discount).then(|| self.stated_price())
    }

    pub(crate) fn can_carry_total(&self) -> bool {
        !self.malformed_quantity && self.price_terms().is_some()
    }

    // GAEB 3.1 §2.7.5.1, 3.2–3.4 §4.5.1. A missing lump-sum quantity
    // implies one for pricing without adding a Qty element to the source.
    pub(crate) fn implicit_one(&self) -> bool {
        self.lump_sum.declared
            && self.priced_quantity().is_none()
            && !self.malformed_quantity
            && !self.free_quantity
    }
}

#[derive(Clone, Default, Debug, Eq, Hash, PartialEq)]
pub(super) struct OfferStatus {
    pub not_offered: bool,
    pub cancelled: bool,
    pub full_alternative: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct ObservedItem {
    pub is_markup: bool,
    pub id: Option<String>,
    pub offset: usize,
    pub end: usize,
    pub facts: ItemFacts,
    pub total: Option<Box<ReportedTotal>>,
    pub sub_prices: Vec<(usize, ItemFacts)>,
}

#[derive(Clone, Debug)]
pub(crate) struct ReportedTotal {
    pub offset: usize,
    pub amount: Decimal,
    pub unit_only: bool,
}

const ALL: &[Version] = &Version::ALL;

#[derive(Clone, Copy)]
pub(crate) struct RuleContext {
    pub phase: &'static str,
    version: Version,
}

impl RuleContext {
    pub(crate) const fn new(phase: &'static str, version: Version) -> Self {
        Self { phase, version }
    }
}

/// A registered business rule: identifier, GAEB or BVBS reference and scope.
///
/// [`Document::check_rules`](crate::Document::check_rules) reports a
/// violation with [`code`](Self::code) and [`source`](Self::source). Pair
/// checks such as `Award::check_bid` apply further rules that are listed here
/// too. Several entries may share a code when the scope or the reference
/// differs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BusinessRule {
    code: &'static str,
    source: &'static str,
    message: &'static str,
    versions: &'static [Version],
    phases: &'static [&'static str],
}

impl BusinessRule {
    /// Diagnostic code reported for a violation.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        self.code
    }

    /// GAEB or BVBS reference (Fundstelle) of the rule.
    #[must_use]
    pub const fn source(&self) -> &'static str {
        self.source
    }

    /// Description of a violation.
    #[must_use]
    pub const fn message(&self) -> &'static str {
        self.message
    }

    /// DA XML versions the rule applies to.
    #[must_use]
    pub const fn versions(&self) -> &'static [Version] {
        self.versions
    }

    /// Exchange phases the rule applies to.
    pub fn phases(&self) -> impl ExactSizeIterator<Item = crate::Phase> + use<> {
        self.phases.iter().map(|&phase| crate::Phase(phase))
    }
}

/// Returns every registered business rule.
#[must_use]
pub fn business_rules() -> Vec<BusinessRule> {
    evaluation::registry()
}

pub(crate) struct Rule<T> {
    pub code: &'static str,
    pub source: &'static str,
    pub message: &'static str,
    versions: &'static [Version],
    phases: &'static [&'static str],
    violated: fn(&T) -> bool,
}

impl<T> Rule<T> {
    pub(super) fn applies(&self, profile: RuleContext) -> bool {
        self.phases.contains(&profile.phase) && self.versions.contains(&profile.version)
    }

    pub(crate) fn rejects(&self, profile: RuleContext, facts: &T) -> bool {
        self.applies(profile) && (self.violated)(facts)
    }

    pub(super) const fn describe(&self) -> BusinessRule {
        BusinessRule {
            code: self.code,
            source: self.source,
            message: self.message,
            versions: self.versions,
            phases: self.phases,
        }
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

#[expect(
    clippy::arithmetic_side_effects,
    reason = "Scale is bounded by the two decimal inputs and percentages use a fixed factor of 100"
)]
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
const ITEM_RULES_80_86: &str = "GAEB 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3";
pub(super) const ORDINARY_BILLS: &[&str] = &["80", "81", "82", "83", "84", "85", "86"];
const FREE_QUANTITY: &str = "GAEB 3.1 §2.8.2.8, 3.2 §4.6.10, 3.3/3.4 §4.6.11, 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3 Item 3";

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
    versions: &[V32, V33, V34],
    phases: structure::CONTRACT_PHASES,
    violated: inconsistent_components,
};

pub(super) const ITEM_TOTAL: Rule<ObservedItem> = Rule {
    code: "item.total",
    source: "GAEB 3.1 §§2.1.2, 2.7.5.2–3, 3.2 §§4.5.2–3, 4.6.16, 3.3/3.4 §§4.5.2–3, 4.6.17",
    message: "IT differs from the rounded position amount after discount",
    versions: ALL,
    phases: &["80", "81", "82", "85", "86", "87", "88"],
    violated: |item| {
        let Some(total) = &item.total else {
            return false;
        };
        if (total.unit_only || item.facts.status.cancelled) && total.amount.value() == 0 {
            return false;
        }
        crate::pricing::nominal_total(&item.facts)
            .is_some_and(|expected| &expected != total.amount.value())
    },
};

pub(super) const NOT_OFFERED: Rule<ItemFacts> = Rule {
    code: "item.not-offered",
    source: "GAEB 3.2 §4.6.3, 3.3/3.4 §4.6.4",
    message: "a position marked NotOffered cannot carry a unit price, including zero",
    versions: &[V32, V33, V34],
    phases: &["84", "84Z"],
    violated: |i| i.status.not_offered && i.unit_price.is_some(),
};

pub(super) const MISSING_OFFER: Rule<ItemFacts> = Rule {
    code: "item.offer-missing",
    source: NOT_OFFERED.source,
    message: "an item requires a unit price or NotOffered=Yes",
    versions: &[V32, V33, V34],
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
        violated: |i| i.lump_sum.declared && i.priced_quantity().is_some_and(exceeds_lump_sum),
    },
    Rule {
        code: "item.lump-unit",
        source: "GAEB 3.1 §2.7.5.1",
        message: "a lump-sum unit must be psch, PSCH or Psch",
        versions: &[V31],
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
        versions: &[V31],
        phases: AWARD_PHASES,
        violated: |i| i.lump_sum.declared && i.lump_sum.without_total && i.quantity.is_none(),
    },
    NOT_OFFERED,
    MISSING_OFFER,
    PRICE_COMPONENTS,
];
