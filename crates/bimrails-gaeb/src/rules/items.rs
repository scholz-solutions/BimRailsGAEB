//! Rules on single positions: quantity, unit, unit price and total of an
//! item, the content an item requires and the change status of supplement
//! positions. `check` walks the bills of the document once.
use super::{Findings, Rule, generated};
use crate::{
    At, Decimal, Phase, Profile,
    bill::{
        entry::{Entry, yes},
        section::{self, Above},
    },
    generated::central,
    pricing::PriceTerms,
};
use bigdecimal::BigDecimal;

fn inconsistent_components(terms: &PriceTerms<'_>) -> bool {
    terms.unit_price.is_some_and(|price| {
        terms.components.iter().any(Option::is_some)
            && terms
                .components
                .iter()
                .flatten()
                .map(|part| part.value())
                .sum::<BigDecimal>()
                != *price.value()
    })
}

#[expect(
    clippy::arithmetic_side_effects,
    reason = "Scale is bounded by the two decimal inputs and percentages use a fixed factor of 100"
)]
fn inconsistent_split(item: &central::Item) -> bool {
    let Some(qty) = item.qty.as_ref().map(Decimal::value) else {
        return false;
    };
    let mut assigned = BigDecimal::from(0);
    for part in &item.qty_split {
        assigned += match (&part.qty, &part.qty_pcnt) {
            (Some(q), None) => q.value() * 100,
            (None, Some(p)) => qty * p.value(),
            _ => return false,
        };
    }
    !item.qty_split.is_empty() && assigned != qty * 100
}

pub(crate) fn exceeds_lump_sum(quantity: &Decimal) -> bool {
    quantity.value() > &BigDecimal::from(1)
}

pub(crate) const LUMP_SUM: &str = "GAEB 3.1 §2.7.5.1, 3.2–3.4 §4.5.1";

fn lump_sum(item: &central::Item) -> bool {
    yes(item.lump_sum_item.as_ref())
}

fn free_quantity(item: &central::Item) -> bool {
    yes(item.qty_tbd.as_ref())
}

/// The rules on what an item or a sub-description states to be priced. A
/// bid is judged by the same rules before it is written.
impl PriceTerms<'_> {
    pub(crate) const NOT_OFFERED: Rule<Self> = Rule {
        meta: &generated::ITEM_NOT_OFFERED,
        violated: |i| i.not_offered && i.unit_price.is_some(),
    };

    pub(crate) const MISSING_OFFER: Rule<Self> = Rule {
        meta: &generated::ITEM_OFFER_MISSING,
        violated: |i| !i.not_offered && i.unit_price.is_none(),
    };

    // 3.1 §2.8.2.1 explicitly allows a difference here.
    pub(crate) const PRICE_COMPONENTS: Rule<Self> = Rule {
        meta: &generated::ITEM_PRICE_COMPONENTS,
        violated: inconsistent_components,
    };

    const RULES: [Rule<Self>; 3] = [
        Self::NOT_OFFERED,
        Self::MISSING_OFFER,
        Self::PRICE_COMPONENTS,
    ];
}

static QUANTITY: [Rule<central::Item>; 8] = [
    Rule {
        meta: &generated::ITEM_FREE_QUANTITY,
        violated: |i| free_quantity(i) && i.qty.is_some(),
    },
    Rule {
        meta: &generated::ITEM_FREE_SPLIT,
        violated: |i| free_quantity(i) && !i.qty_split.is_empty(),
    },
    Rule {
        meta: &generated::ITEM_SPLIT_TOTAL,
        violated: inconsistent_split,
    },
    Rule {
        meta: &generated::ITEM_LUMP_FREE,
        violated: |i| lump_sum(i) && free_quantity(i),
    },
    Rule {
        meta: &generated::ITEM_LUMP_QUANTITY,
        violated: |i| lump_sum(i) && i.qty.as_ref().is_some_and(|q| q.value() != 1),
    },
    Rule {
        meta: &generated::ITEM_LUMP_INVOICE,
        violated: |i| lump_sum(i) && i.terms().priced_quantity().is_some_and(exceeds_lump_sum),
    },
    Rule {
        meta: &generated::ITEM_LUMP_UNIT,
        violated: |i| lump_sum(i) && !matches!(i.qu.as_deref(), Some("psch" | "PSCH" | "Psch")),
    },
    Rule {
        meta: &generated::ITEM_LUMP_PROVISIONAL,
        violated: |i| lump_sum(i) && i.provis.as_deref() == Some("WithoutTotal") && i.qty.is_none(),
    },
];

/// The content every item of a complete bill requires.
static CONTENT: [Rule<central::Item>; 5] = [
    Rule {
        meta: &generated::ITEM_QUANTITY,
        violated: |i| i.qty.is_none() && i.qty_tbd.is_none() && i.lump_sum_item.is_none(),
    },
    Rule {
        meta: &generated::ITEM_UNIT,
        violated: |i| i.qu.is_none(),
    },
    Rule {
        meta: &generated::ITEM_DESCRIPTION,
        violated: |i| i.description.is_none(),
    },
    Rule {
        meta: &generated::ITEM_SUB_DESCRIPTION_V31,
        violated: |i| i.sum_descr.is_some() && i.sub_descr.is_empty() && i.ref_r_no.is_none(),
    },
    Rule {
        meta: &generated::ITEM_SUB_DESCRIPTION_V33,
        violated: |i| i.sum_descr.is_some() && i.sub_descr.is_empty(),
    },
];

pub(crate) const CHANGE: &str = "GAEB 3.1 §2.8.1.2, 3.2 §4.6.2, 3.3/3.4 §4.6.3 and tgCONo";

// GAEB 3.1 §2.8.1.2, 3.2 §4.6.2, 3.3/3.4 §4.6.3 and tgCOStatus.
pub(crate) fn award_status(status: &str) -> bool {
    matches!(
        status,
        "Withdrawn" | "Rejected" | "ObjToRecj" | "FormAckn" | "Approved"
    )
}

/// A position with what the bill and the categories above it state for it.
struct Position<'a> {
    entry: Entry<'a>,
    above: Above,
}

impl Position<'_> {
    // The change status of a position that names its supplement.
    fn status(&self) -> Option<&str> {
        self.entry.supplement().and(self.entry.change().1)
    }

    /// The rules on `CONo` and `COStatus`, by the phase.
    const CHANGE: [Rule<Self>; 4] = [
        Rule {
            meta: &generated::ITEM_SUPPLEMENT_NUMBER,
            violated: |p| p.above.supplement && p.entry.supplement().is_none(),
        },
        Rule {
            meta: &generated::ITEM_CHANGE_STATUS_83,
            violated: |p| p.status().is_some_and(|s| s != "Filed"),
        },
        Rule {
            meta: &generated::ITEM_CHANGE_STATUS_84,
            violated: |p| p.status().is_some_and(|s| s != "Offered"),
        },
        Rule {
            meta: &generated::ITEM_CHANGE_STATUS_86,
            violated: |p| p.status().is_some_and(|s| !award_status(s)),
        },
    ];

    const TOTAL: [Rule<Self>; 1] = [Rule {
        meta: &generated::ITEM_TOTAL,
        violated: |p| {
            let Some(total) = p.entry.total() else {
                return false;
            };
            let terms = p.entry.terms();
            let unit_only = p.above.alternative || p.entry.unit_only();
            if (unit_only || terms.cancelled) && total.value() == 0 {
                return false;
            }
            terms
                .nominal_total()
                .is_some_and(|expected| &expected != total.value())
        },
    }];
}

// GAEB 3.1 §2.8.2.12, 3.2 §4.6.14, 3.3/3.4 §4.6.15: other X85 items follow X84.
fn full_required(item: &central::Item, profile: Profile) -> bool {
    profile.phase != Phase::X85
        || matches!(item.alter_bid_status.as_deref(), Some("New" | "Modified"))
}

/// Judge every position of the document. `totals` says whether the totals
/// of the items are compared with their prices: only in a bill that the
/// calculations of its family can read.
///
/// The findings keep the order of one pass per group of rules: quantities
/// and prices of all items first, then totals, sub-description prices,
/// required content and change status.
pub(super) fn check(root: &central::Root, profile: Profile, totals: bool, out: &mut Findings) {
    let mut found: [Findings; 5] = std::array::from_fn(|_| out.fresh());
    let [items, stated, prices, content, changes] = &mut found;
    for bill in section::bills(root, profile.family) {
        section::positions(bill, &mut |entry, above| {
            let at = entry.at().start();
            let position = Position { entry, above };
            changes.check(&Position::CHANGE, at, &position);
            let Entry::Item(item) = entry else {
                return;
            };
            items.check(&QUANTITY, at, item);
            items.check(&PriceTerms::RULES, at, &item.terms());
            if totals {
                stated.check(&Position::TOTAL, At::child(item.at, "IT"), &position);
            }
            for part in &item.sub_descr {
                let terms = part.terms();
                if terms.components.iter().any(Option::is_some) {
                    prices.check(&[PriceTerms::PRICE_COMPONENTS], part.at.start(), &terms);
                }
            }
            if full_required(item, profile) {
                content.check(&CONTENT, at, item);
            }
        });
    }
    for group in found {
        out.append(group);
    }
}
