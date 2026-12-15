use super::{ALL, Rule, SINCE_32};
use crate::{
    Decimal,
    award::{Markup, totals::Adjustment},
};
use std::collections::{HashMap, HashSet};

pub(crate) const PHASES: &[&str] = &[
    "52", "80", "81", "82", "83", "85", "86", "87", "88", "83Z", "84Z", "86ZR", "86ZE",
];

// GAEB 3.2 §10.2, 3.3/3.4 §10.3.2: X52 carries the LV including tgAward/AwardInfo.
pub(super) const CONTRACT_PHASES: &[&str] = &[
    "52", "80", "81", "82", "83", "84", "85", "86", "87", "88", "83Z", "84Z", "86ZR", "86ZE",
];

const CONTRACT_TYPE: &str =
    "GAEB 3.1 §2.8.1.1 AwardInfo/SpecialType, 3.2–3.4 §4.6.1 and tgSpecialType";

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
    BreakdownLabel(super::numbering::Part),
    MixedVat,
    LotGroupWithoutLots,
    InvalidLotReference,
    Level {
        actual: usize,
        limit: usize,
    },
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
    pub fn discount(base: &Decimal, adjustment: &Adjustment, net: Option<&Decimal>) -> Self {
        Self::Discount(net.is_none_or(|v| v.value() != &adjustment.apply(base.value())))
    }
}

// X84 carries the prices alone. Its component labels belong to the X83.
const COMPONENT_LABEL: Rule<Observation> = Rule {
    code: "item.component-label",
    source: "GAEB 3.1 §§2.8.2.1, 5.4, 3.2 §§4.6.4, 11.2.4 BoQInfo 9–10",
    message: "each price component must have a matching LblUPComp field",
    versions: &["3.1", "3.2"],
    phases: PHASES,
    violated: |v| matches!(v, Observation::MissingComponentLabel { declared: true }),
};

pub(crate) static RULES: &[Rule<Observation>] = &[
    Rule {
        code: "item.sub-number",
        source: "GAEB 3.1 §§2.7.4.2, 2.7.4.4, 3.2–3.4 §§4.4.2, 4.4.4",
        message: "subdescription numbers must start at one and increase without gaps",
        versions: ALL,
        phases: PHASES,
        violated: |v| matches!(v, Observation::SubNumber { ordinal, actual } if ordinal != actual),
    },
    Rule {
        code: "bill.provisional-total",
        source: "GAEB 3.1 §2.7.5.3",
        message: "all provisional items in a bill must use the same total option",
        versions: &["3.1"],
        phases: PHASES,
        violated: |v| matches!(v, Observation::InconsistentProvisionalTotal),
    },
    COMPONENT_LABEL,
    Rule {
        source: "GAEB 3.3/3.4 §§4.4.2, 4.6.5 and tgLblUpComp/@Type",
        versions: &["3.3", "3.4"],
        violated: |v| matches!(v, Observation::MissingComponentLabel { .. }),
        ..COMPONENT_LABEL
    },
    Rule {
        code: "total.discount",
        source: "GAEB 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3 Totals 1",
        message: "TotAfterDisc must equal Total less the stated discount",
        versions: ALL,
        phases: super::ORDINARY_BILLS,
        violated: |v| matches!(v, Observation::Discount(true)),
    },
    Rule {
        code: "total.category-tax",
        source: "GAEB 3.1 §5.4 Totals 2",
        message: "VAT and TotalGross are only allowed for a whole bill or lot",
        versions: &["3.1"],
        phases: super::ORDINARY_BILLS,
        violated: |v| matches!(v, Observation::CategoryTax),
    },
    Rule {
        code: "boq.label",
        source: "GAEB 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3 BoQBkdn 1",
        message: "LblBoQBkdn is only allowed on a BoQLevel",
        versions: ALL,
        phases: super::ORDINARY_BILLS,
        violated: |v| matches!(v, Observation::BreakdownLabel(part) if *part != super::numbering::Part::Category),
    },
    Rule {
        code: "oz.lot-group",
        source: "GAEB 3.1 §§2.8.2.5, 5.4, 3.2 §§4.6.8, 11.2.4, 3.3 §§4.6.9, 11.2.3, 3.4 §§4.6.9, 12.2.3 BoQBody 1",
        message: "a lot group requires a bill with lots",
        versions: ALL,
        phases: PHASES,
        violated: |v| matches!(v, Observation::LotGroupWithoutLots),
    },
    Rule {
        code: "ref.lot",
        source: "GAEB 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3 LotGrp 1 and tgRefBoQCtgy",
        message: "RefLotNo must identify a lot at the top level of the bill",
        versions: ALL,
        phases: PHASES,
        violated: |v| matches!(v, Observation::InvalidLotReference),
    },
    Rule {
        code: "boq.components",
        source: "GAEB 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3 BoQInfo 9–10",
        message: "a unit price breakdown requires NoUPComps matching the number of labels",
        versions: ALL,
        phases: super::ORDINARY_BILLS,
        violated: |v| {
            matches!(v, Observation::Components { declared, labels, requested }
            if declared.unwrap_or_default() != *labels || (*requested && declared.is_none()))
        },
    },
    Rule {
        code: "oz.depth",
        source: "GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1",
        message: "category exceeds the declared levels",
        versions: ALL,
        phases: PHASES,
        violated: |v| matches!(v, Observation::Level { actual, limit } if actual > limit),
    },
    Rule {
        code: "oz.alternative",
        source: "GAEB 3.1 §2.7.5.2, 3.2–3.4 §4.5.2",
        message: "base and alternatives require the same scope, with the base first",
        versions: ALL,
        phases: PHASES,
        violated: |v| matches!(v, Observation::Unpaired),
    },
    Rule {
        code: "oz.alternative",
        source: "GAEB 3.2–3.4 §4.5.2",
        message: "a base must have at least one alternative",
        versions: SINCE_32,
        phases: PHASES,
        violated: |v| matches!(v, Observation::MissingVariant),
    },
    Rule {
        code: "ref.base-use",
        source: "GAEB 3.2–3.4 §4.5.6 and tgItem/RefBaseItem",
        message: "RefBaseItem must identify a BaseUseItem with a different role",
        versions: SINCE_32,
        phases: super::BILLS,
        violated: |v| matches!(v, Observation::HoldOut { source, target, .. } if *target != HoldOut::Base || source == target),
    },
    Rule {
        code: "ref.use-unit",
        source: "GAEB 3.2–3.4 §4.5.6",
        message: "linked BaseUseItem and ExtUseItem positions must have the same QU",
        versions: SINCE_32,
        phases: super::BILLS,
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
        code: "ref.repetition",
        source: "GAEB 3.1 §2.7.4.4, 3.2–3.4 §4.4.4",
        message: "a repetition requires a preceding base with the same unit",
        versions: ALL,
        phases: PHASES,
        violated: |v| matches!(v, Observation::Repetition { preceding_base, same_unit } if !preceding_base || !same_unit),
    },
    Rule {
        code: "ref.performance",
        source: "GAEB 3.1 §2.7.4.3, 3.2–3.4 §4.4.3",
        message: "a performance description must precede its uses and have a unique number of at most four digits",
        versions: ALL,
        phases: PHASES,
        violated: |v| match v {
            Observation::Description { duplicate } => *duplicate,
            Observation::Performance { preceding } => !*preceding,
            _ => false,
        },
    },
    Rule {
        code: "markup.list",
        source: "GAEB 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3 MarkupItem 4",
        message: "MarkupSubQty is required for ListInSubQty and forbidden for other markup types",
        versions: ALL,
        phases: super::ORDINARY_BILLS,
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
        code: "markup.group",
        source: "GAEB 3.1 §2.8.2.11",
        message: "consecutive markups on preceding items must use the same method",
        versions: &["3.1"],
        phases: super::ORDINARY_BILLS,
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
        code: "markup.vat",
        source: "GAEB 3.1 §2.8.2.11, 3.2 §4.6.13, 3.3/3.4 §4.6.14",
        message: "all items in the surcharge basis must have the same VAT rate",
        versions: ALL,
        phases: super::ORDINARY_BILLS,
        violated: |v| matches!(v, Observation::MixedVat),
    },
    Rule {
        code: "ref.item",
        source: "GAEB 3.1 §2.7.5.4, 3.2–3.4 §4.5.4 and Lib MarkupSubQty/RefItem",
        message: "markup must reference an item",
        versions: ALL,
        phases: PHASES,
        violated: |v| matches!(v, Observation::Markup { is_item: false }),
    },
    Rule {
        code: "award.maintenance",
        source: CONTRACT_TYPE,
        message: "MaintInfo requires a maintenance contract",
        versions: ALL,
        phases: CONTRACT_PHASES,
        violated: |v| {
            matches!(
                v,
                Observation::Maintenance(Contract::Framework | Contract::Unspecified)
            )
        },
    },
    Rule {
        code: "award.framework",
        source: CONTRACT_TYPE,
        message: "MastAgrInfo requires a framework agreement",
        versions: ALL,
        phases: CONTRACT_PHASES,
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
    bases: Vec<usize>,
    paired: bool,
}

#[derive(Default)]
pub(crate) struct Structure {
    groups: HashMap<(Scope, u16), Group>,
    descriptions: HashSet<u32>,
    provisional_total: Option<bool>,
    pub observations: Vec<(usize, Observation)>,
}

impl Structure {
    pub fn alternative(
        &mut self,
        offset: usize,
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

    pub fn provisional(&mut self, offset: usize, total: bool) {
        if *self.provisional_total.get_or_insert(total) != total {
            self.observations
                .push((offset, Observation::InconsistentProvisionalTotal));
        }
    }

    pub fn description(&mut self, offset: usize, number: Option<u32>) {
        let duplicate = number.is_some_and(|n| !self.descriptions.insert(n));
        self.observations
            .push((offset, Observation::Description { duplicate }));
    }

    pub fn complete(mut self) -> Vec<(usize, Observation)> {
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
    pub fn item(&mut self, rate: Option<&'a Decimal>, marked: bool) {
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

    pub fn mixed(&mut self, kind: &Markup, listed: impl Iterator<Item = &'a Decimal>) -> bool {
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
