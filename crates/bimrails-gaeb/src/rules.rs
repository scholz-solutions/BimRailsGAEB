//! Business rules of the Fachdokumentation, checked on the central model.
//!
//! Every rule is one row of `rules/rules.tsv`, which `build.rs` turns into a
//! constant of [`generated`], and it is judged in exactly one place of the
//! module of its group. A group has a function `check` that walks the
//! central model once when a document is checked and writes what it finds
//! into [`Findings`]; nothing of the walk is kept. A rule takes one of two
//! forms:
//!
//! - Where several rules judge the same subject, each is a row of a table
//!   of [`Rule<T>`], and the walk hands every subject to the table with
//!   [`Findings::check`]. `T` is a type of the central model or a view that
//!   borrows from it, such as an item with the item it refers to.
//! - Where a finding belongs to one rule and the walk itself knows it, such
//!   as a key that occurs twice or a sum that differs, the walk reports the
//!   rule with [`Findings::report`].
//!
//! Both leave out a rule that does not apply to the version and phase of
//! the document. A new rule is a new row of `rules.tsv` and a new row of a
//! table or a new report; no other rule changes.
//!
//! The rules on single positions still read `ItemFacts`, which the
//! translator fills from each position, and the pair checks such as
//! `Award::check_bid` compare two documents in the modules of their family.
pub(super) mod contents;
pub(super) mod costs;
pub(super) mod digits;
mod evaluation;
pub(crate) use evaluation::{Subject, check, check_edit};
pub(super) mod invoice;
pub(super) mod numbering;
pub(super) mod order;
pub(super) mod structure;
pub(super) mod sustainability;
pub(super) mod takeoff;
pub(super) mod text;
use crate::{At, Decimal, Version, pricing::PriceTerms};
use bigdecimal::BigDecimal;

#[derive(Clone, Debug)]
pub(crate) struct Issue {
    pub code: &'static str,
    pub offset: crate::At,
    pub message: String,
    pub source: &'static str,
    pub severity: crate::Severity,
}

impl Issue {
    pub(crate) fn new(
        offset: impl Into<crate::At>,
        code: &'static str,
        detail: &str,
        source: &'static str,
    ) -> Self {
        Self {
            offset: offset.into(),
            code,
            message: detail.into(),
            source,
            severity: crate::Severity::Error,
        }
    }

    // A violation of a registered rule found in a comparison; `detail` names
    // what differs.
    pub(crate) fn found(offset: impl Into<crate::At>, rule: &BusinessRule, detail: &str) -> Self {
        Self {
            severity: rule.severity,
            ..Self::new(offset, rule.code, detail, rule.source)
        }
    }

    // A violation of a registered rule, with the severity of its source.
    pub(crate) fn of(offset: impl Into<crate::At>, rule: &BusinessRule) -> Self {
        Self {
            severity: rule.severity,
            ..Self::new(offset, rule.code, rule.message, rule.source)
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
    pub facts: ItemFacts,
    pub total: Option<Box<ReportedTotal>>,
    pub sub_prices: Vec<(usize, ItemFacts)>,
}

#[derive(Clone, Debug)]
pub(crate) struct ReportedTotal {
    pub offset: crate::At,
    pub amount: Decimal,
    pub unit_only: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct RuleContext {
    pub phase: crate::Phase,
    version: Version,
}

impl RuleContext {
    pub(crate) const fn new(phase: crate::Phase, version: Version) -> Self {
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
    severity: crate::Severity,
    versions: &'static [Version],
    phases: &'static [crate::Phase],
}

impl BusinessRule {
    /// Whether the rule covers the version and phase of a document.
    pub(crate) fn applies(&self, context: RuleContext) -> bool {
        self.phases.contains(&context.phase) && self.versions.contains(&context.version)
    }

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

    /// Error for a mandatory rule, hint for a recommendation, as the
    /// reference states it.
    #[must_use]
    pub const fn severity(&self) -> crate::Severity {
        self.severity
    }

    /// DA XML versions the rule applies to.
    #[must_use]
    pub const fn versions(&self) -> &'static [Version] {
        self.versions
    }

    /// Exchange phases the rule applies to.
    pub fn phases(&self) -> impl ExactSizeIterator<Item = crate::Phase> + use<> {
        self.phases.iter().copied()
    }
}

/// Returns every registered business rule.
#[must_use]
pub fn business_rules() -> Vec<BusinessRule> {
    evaluation::registry()
}

/// Rule metadata generated by `build.rs` from `rules/rules.tsv` and `rules/phases.tsv`.
pub(crate) mod generated {
    include!(concat!(env!("OUT_DIR"), "/rules.rs"));
}

pub(crate) struct Rule<T> {
    pub meta: &'static BusinessRule,
    violated: fn(&T) -> bool,
}

impl<T> Rule<T> {
    pub(super) fn applies(&self, profile: RuleContext) -> bool {
        self.meta.applies(profile)
    }

    pub(crate) fn rejects(&self, profile: RuleContext, facts: &T) -> bool {
        self.applies(profile) && (self.violated)(facts)
    }
}

/// A violation a comparison of two documents found: where, and of which rule.
pub(crate) type Finding = (At, &'static BusinessRule);

/// The violations found in one document, in the order they are found.
pub(crate) struct Findings {
    context: RuleContext,
    issues: Vec<Issue>,
}

impl Findings {
    pub(crate) const fn new(context: RuleContext) -> Self {
        Self {
            context,
            issues: Vec::new(),
        }
    }

    /// Note a violation of `rule`, unless the rule does not apply to the document.
    pub(crate) fn report(&mut self, at: impl Into<At>, rule: &BusinessRule) {
        if rule.applies(self.context) {
            self.issues.push(Issue::of(at, rule));
        }
    }

    /// Note every rule of a table that applies to the document and that `subject` violates.
    pub(crate) fn check<T>(&mut self, rules: &[Rule<T>], at: impl Into<At> + Copy, subject: &T) {
        for rule in rules.iter().filter(|r| r.rejects(self.context, subject)) {
            self.issues.push(Issue::of(at, rule.meta));
        }
    }

    /// The number of violations so far, to name a range of them later.
    pub(crate) const fn len(&self) -> usize {
        self.issues.len()
    }

    /// Put the violations found since `start` in document order. Those of
    /// one place keep the order they were found in.
    pub(crate) fn sort_from(&mut self, start: usize) {
        if let Some(found) = self.issues.get_mut(start..) {
            found.sort_by_key(|issue| issue.offset);
        }
    }

    /// An empty collection for the same document, to add with [`Self::append`]
    /// once its place in the order is reached.
    pub(crate) const fn fresh(&self) -> Self {
        Self::new(self.context)
    }

    pub(crate) fn append(&mut self, mut later: Self) {
        self.issues.append(&mut later.issues);
    }

    pub(crate) fn into_issues(self) -> Vec<Issue> {
        self.issues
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

pub(super) use generated::ORDINARY_BILLS;

pub(super) const LUMP_SUM: &str = "GAEB 3.1 §2.7.5.1, 3.2–3.4 §4.5.1";

// 3.1 §2.8.2.1 explicitly allows a difference here.
pub(super) const PRICE_COMPONENTS: Rule<ItemFacts> = Rule {
    meta: &generated::ITEM_PRICE_COMPONENTS,
    violated: inconsistent_components,
};

pub(super) const ITEM_TOTAL: Rule<ObservedItem> = Rule {
    meta: &generated::ITEM_TOTAL,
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
    meta: &generated::ITEM_NOT_OFFERED,
    violated: |i| i.status.not_offered && i.unit_price.is_some(),
};

pub(super) const MISSING_OFFER: Rule<ItemFacts> = Rule {
    meta: &generated::ITEM_OFFER_MISSING,
    violated: |i| !i.status.not_offered && i.unit_price.is_none(),
};

pub(super) static ITEM_RULES: &[Rule<ItemFacts>] = &[
    Rule {
        meta: &generated::ITEM_FREE_QUANTITY,
        violated: |i| i.free_quantity && i.quantity.is_some(),
    },
    Rule {
        meta: &generated::ITEM_FREE_SPLIT,
        violated: |i| i.free_quantity && !i.allocations.is_empty(),
    },
    Rule {
        meta: &generated::ITEM_SPLIT_TOTAL,
        violated: inconsistent_split,
    },
    Rule {
        meta: &generated::ITEM_LUMP_FREE,
        violated: |i| i.lump_sum.declared && i.free_quantity,
    },
    Rule {
        meta: &generated::ITEM_LUMP_QUANTITY,
        violated: |i| i.lump_sum.declared && i.quantity.as_ref().is_some_and(|q| q.value() != 1),
    },
    Rule {
        meta: &generated::ITEM_LUMP_INVOICE,
        violated: |i| i.lump_sum.declared && i.priced_quantity().is_some_and(exceeds_lump_sum),
    },
    Rule {
        meta: &generated::ITEM_LUMP_UNIT,
        violated: |i| {
            i.lump_sum.declared
                && !matches!(i.lump_sum.unit.as_deref(), Some("psch" | "PSCH" | "Psch"))
        },
    },
    Rule {
        meta: &generated::ITEM_LUMP_PROVISIONAL,
        violated: |i| i.lump_sum.declared && i.lump_sum.without_total && i.quantity.is_none(),
    },
    NOT_OFFERED,
    MISSING_OFFER,
    PRICE_COMPONENTS,
];
