//! Rules on how items, categories and references within one bill relate to each other.
//! `Structure` pairs alternative groups across a bill, and `TaxBasis` finds surcharges over items
//! with mixed VAT rates.
use super::{Rule, generated};
use crate::{
    Decimal,
    bill::{Markup, Part},
    pricing::Adjustment,
};
use std::collections::{HashMap, HashSet};

pub(crate) use super::generated::STRUCTURE_PHASES as PHASES;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Contract {
    Maintenance,
    Framework,
    Combined,
    Unspecified,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum HoldOut {
    Base,
    Extension,
    Other,
}

#[derive(Debug)]
pub(crate) enum Observation {
    HoldOut {
        source: HoldOut,
        target: HoldOut,
        same_unit: bool,
    },
    Discount(bool),
    CategoryTax,
    SubNumber {
        ordinal: usize,
        actual: usize,
    },
    InconsistentProvisionalTotal,
    BreakdownLabel(Part),
    MixedVat,
    LotGroupWithoutLots,
    InvalidLotReference,
    Components {
        declared: Option<usize>,
        labels: usize,
        requested: bool,
    },
    MissingComponentLabel {
        declared: bool,
    },
    Maintenance(Contract),
    Framework(Contract),
    Unpaired,
    MissingVariant,
    Repetition {
        preceding_base: bool,
        same_unit: bool,
        added_sub: bool,
    },
    Description {
        duplicate: bool,
    },
    Performance {
        preceding: bool,
    },
    Surcharge {
        kind: Markup,
        previous: Option<Markup>,
        has_list: bool,
    },
    Markup {
        is_item: bool,
    },
}

impl Observation {
    pub(crate) fn discount(base: &Decimal, adjustment: &Adjustment, net: Option<&Decimal>) -> Self {
        Self::Discount(net.is_none_or(|v| v.value() != &adjustment.apply(base.value())))
    }
}

// X84 carries the prices alone. Its component labels belong to the X83.
const COMPONENT_LABEL: Rule<Observation> = Rule {
    meta: &generated::ITEM_COMPONENT_LABEL,
    violated: |v| matches!(v, Observation::MissingComponentLabel { declared: true }),
};

pub(crate) static RULES: &[Rule<Observation>] = &[
    Rule {
        meta: &generated::ITEM_SUB_NUMBER,
        violated: |v| matches!(v, Observation::SubNumber { ordinal, actual } if ordinal != actual),
    },
    Rule {
        meta: &generated::BILL_PROVISIONAL_TOTAL,
        violated: |v| matches!(v, Observation::InconsistentProvisionalTotal),
    },
    COMPONENT_LABEL,
    Rule {
        meta: &generated::ITEM_COMPONENT_LABEL_TYPE,
        violated: |v| matches!(v, Observation::MissingComponentLabel { .. }),
    },
    Rule {
        meta: &generated::TOTAL_DISCOUNT,
        violated: |v| matches!(v, Observation::Discount(true)),
    },
    Rule {
        meta: &generated::TOTAL_CATEGORY_TAX,
        violated: |v| matches!(v, Observation::CategoryTax),
    },
    Rule {
        meta: &generated::BOQ_LABEL,
        violated: |v| matches!(v, Observation::BreakdownLabel(part) if !part.allows_label()),
    },
    Rule {
        meta: &generated::OZ_LOT_GROUP,
        violated: |v| matches!(v, Observation::LotGroupWithoutLots),
    },
    Rule {
        meta: &generated::REF_LOT,
        violated: |v| matches!(v, Observation::InvalidLotReference),
    },
    Rule {
        meta: &generated::BOQ_COMPONENTS_V31,
        violated: components_mismatch,
    },
    Rule {
        meta: &generated::BOQ_COMPONENTS,
        violated: components_mismatch,
    },
    Rule {
        meta: &generated::OZ_ALTERNATIVE_ORDER,
        violated: |v| matches!(v, Observation::Unpaired),
    },
    Rule {
        meta: &generated::OZ_ALTERNATIVE_MISSING,
        violated: |v| matches!(v, Observation::MissingVariant),
    },
    Rule {
        meta: &generated::REF_BASE_USE,
        violated: |v| matches!(v, Observation::HoldOut { source, target, .. } if *target != HoldOut::Base || source == target),
    },
    Rule {
        meta: &generated::REF_USE_UNIT,
        violated: |v| {
            matches!(
                v,
                Observation::HoldOut {
                    source: HoldOut::Extension,
                    target: HoldOut::Base,
                    same_unit: false
                }
            )
        },
    },
    Rule {
        meta: &generated::REF_REPETITION,
        violated: |v| matches!(v, Observation::Repetition { preceding_base, same_unit, .. } if !preceding_base || !same_unit),
    },
    Rule {
        meta: &generated::REF_REPETITION_SUB,
        violated: |v| {
            matches!(
                v,
                Observation::Repetition {
                    added_sub: true,
                    ..
                }
            )
        },
    },
    Rule {
        meta: &generated::REF_PERFORMANCE,
        violated: |v| match v {
            Observation::Description { duplicate } => *duplicate,
            Observation::Performance { preceding } => !*preceding,
            _ => false,
        },
    },
    Rule {
        meta: &generated::MARKUP_LIST,
        violated: |v| {
            matches!(
                v,
                Observation::Surcharge {
                    kind: Markup::Listed,
                    has_list: false,
                    ..
                } | Observation::Surcharge {
                    kind: Markup::All | Markup::Marked,
                    has_list: true,
                    ..
                }
            )
        },
    },
    Rule {
        meta: &generated::MARKUP_GROUP,
        violated: |v| {
            matches!(
                v,
                Observation::Surcharge {
                    kind: Markup::All,
                    previous: Some(Markup::Marked),
                    ..
                } | Observation::Surcharge {
                    kind: Markup::Marked,
                    previous: Some(Markup::All),
                    ..
                }
            )
        },
    },
    Rule {
        meta: &generated::MARKUP_VAT,
        violated: |v| matches!(v, Observation::MixedVat),
    },
    Rule {
        meta: &generated::REF_ITEM,
        violated: |v| matches!(v, Observation::Markup { is_item: false }),
    },
    Rule {
        meta: &generated::AWARD_MAINTENANCE,
        violated: |v| {
            matches!(
                v,
                Observation::Maintenance(Contract::Framework | Contract::Unspecified)
            )
        },
    },
    Rule {
        meta: &generated::AWARD_FRAMEWORK,
        violated: |v| {
            matches!(
                v,
                Observation::Framework(Contract::Maintenance | Contract::Unspecified)
            )
        },
    },
];

#[derive(Debug, Eq, PartialEq, Hash)]
pub(crate) enum Scope {
    Position(usize),
    Category(usize),
}

#[derive(Default)]
struct Group {
    bases: Vec<crate::At>,
    paired: bool,
}

#[derive(Default)]
pub(crate) struct Structure {
    groups: HashMap<(Scope, u16), Group>,
    descriptions: HashSet<u32>,
    provisional_total: Option<bool>,
    pub observations: Vec<(crate::At, Observation)>,
}

impl Structure {
    pub(crate) fn alternative(
        &mut self,
        offset: crate::At,
        scope: Scope,
        group: Option<u16>,
        series: Option<u8>,
    ) {
        let (Some(n), Some(serial)) = (group, series) else {
            return;
        };
        let members = self.groups.entry((scope, n)).or_default();
        if serial == 0 && members.paired || serial != 0 && members.bases.is_empty() {
            self.observations.push((offset, Observation::Unpaired));
        }
        if serial == 0 {
            members.bases.push(offset);
        } else {
            members.paired = true;
        }
    }

    pub(crate) fn provisional(&mut self, offset: crate::At, total: bool) {
        if *self.provisional_total.get_or_insert(total) != total {
            self.observations
                .push((offset, Observation::InconsistentProvisionalTotal));
        }
    }

    pub(crate) fn description(&mut self, offset: crate::At, number: Option<u32>) {
        let duplicate = number.is_some_and(|n| !self.descriptions.insert(n));
        self.observations
            .push((offset, Observation::Description { duplicate }));
    }

    pub(crate) fn complete(mut self) -> Vec<(crate::At, Observation)> {
        for group in self.groups.into_values().filter(|g| !g.paired) {
            self.observations.extend(
                group
                    .bases
                    .into_iter()
                    .map(|at| (at, Observation::MissingVariant)),
            );
        }
        self.observations.sort_by_key(|(at, _)| *at);
        self.observations
    }
}

#[derive(Default)]
struct Rates<'a> {
    first: Option<&'a Decimal>,
    mixed: bool,
}

impl<'a> Rates<'a> {
    fn add(&mut self, rate: &'a Decimal) {
        self.mixed |= self.first.get_or_insert(rate).value() != rate.value();
    }
}

#[derive(Default)]
pub(crate) struct TaxBasis<'a> {
    all: Rates<'a>,
    marked: Rates<'a>,
    after_markup: bool,
}

impl<'a> TaxBasis<'a> {
    // GAEB 3.1 §2.8.2.11: consecutive surcharges refer to the same group.
    pub(crate) fn item(&mut self, rate: Option<&'a Decimal>, marked: bool) {
        if self.after_markup {
            *self = Self::default();
        }
        if let Some(rate) = rate {
            self.all.add(rate);
            if marked {
                self.marked.add(rate);
            }
        }
    }

    pub(crate) fn mixed(
        &mut self,
        kind: &Markup,
        listed: impl Iterator<Item = &'a Decimal>,
    ) -> bool {
        self.after_markup = true;
        match kind {
            Markup::All => self.all.mixed,
            Markup::Marked => self.marked.mixed,
            Markup::Listed => {
                let mut rates = Rates::default();
                for rate in listed {
                    rates.add(rate);
                }
                rates.mixed
            }
            Markup::Other => false,
        }
    }
}

fn components_mismatch(v: &Observation) -> bool {
    matches!(v, Observation::Components { declared, labels, requested }
        if declared.unwrap_or_default() != *labels || (*requested && declared.is_none()))
}
