use super::{ALL, ITEM_RULES_80_86, ItemFacts, ORDINARY_BILLS, Rule, RuleContext};

#[derive(Clone, Debug, Default, Eq, Hash, PartialEq)]
pub(crate) struct Content {
    pub quantity_or_exception: bool,
    pub unit: bool,
    pub description: bool,
    pub lead: Lead,
    pub supplement: Option<crate::bill::SupplementNumber>,
    pub scope: Scope,
    pub change_status: Option<String>,
}

/// Whether an enclosing `BoQInfo` or `BoQCtgy` carries `CONo`.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub(crate) enum Scope {
    #[default]
    Main,
    Supplement,
}

#[derive(Clone, Debug, Default, Eq, Hash, PartialEq)]
pub(crate) struct Lead {
    pub declared: bool,
    pub parts: bool,
    pub repetition: bool,
}

impl ItemFacts {
    // GAEB 3.1 §2.8.2.12, 3.2 §4.6.14, 3.3/3.4 §4.6.15: other X85 items follow X84.
    pub(crate) fn full_required(&self, profile: RuleContext) -> bool {
        profile.phase != "85" || self.status.full_alternative
    }
}

impl Content {
    fn status(&self) -> Option<&str> {
        self.supplement.and(self.change_status.as_deref())
    }
}

const FULL: &[&str] = &["80", "81", "82", "83", "85", "86"];
pub(crate) const CHANGE: &str = "GAEB 3.1 §2.8.1.2, 3.2 §4.6.2, 3.3/3.4 §4.6.3 and tgCONo";

pub(crate) static RULES: &[Rule<Content>] = &[
    Rule {
        code: "item.quantity",
        source: ITEM_RULES_80_86,
        message: "missing Qty without QtyTBD or LumpSumItem",
        versions: ALL,
        phases: FULL,
        violated: |i| !i.quantity_or_exception,
    },
    Rule {
        code: "item.unit",
        source: ITEM_RULES_80_86,
        message: "missing QU",
        versions: ALL,
        phases: FULL,
        violated: |i| !i.unit,
    },
    Rule {
        code: "item.description",
        source: ITEM_RULES_80_86,
        message: "missing Description",
        versions: ALL,
        phases: FULL,
        violated: |i| !i.description,
    },
    Rule {
        code: "item.sub-description",
        source: "GAEB 3.1 §2.8.2.9, 3.2 §4.6.11, 3.3/3.4 §4.6.12, 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3",
        message: "SumDescr requires SubDescr outside a repetition",
        versions: ALL,
        phases: ORDINARY_BILLS,
        violated: |i| i.lead.declared && !i.lead.parts && !i.lead.repetition,
    },
];

// Phases whose BoQInfo or BoQCtgy can carry CONo (3.1: one schema for all).
const SUPPLEMENT_SCOPE: &[&str] = &["52", "80", "81", "82", "83", "84", "85", "86", "87"];

pub(crate) static CHANGE_RULES: &[Rule<Content>] = &[
    Rule {
        code: "item.supplement-number",
        source: "GAEB 3.1 §5.4 Item 8, 11, 3.2 §§4.6.2, 11.2.4, 3.3 §§4.6.3, 11.2.3, 3.4 §§4.6.3, 12.2.3 Item 8",
        message: "a position in a supplement bill or category requires CONo",
        versions: ALL,
        phases: SUPPLEMENT_SCOPE,
        violated: |i| i.scope == Scope::Supplement && i.supplement.is_none(),
    },
    Rule {
        code: "item.change-status",
        source: CHANGE,
        message: "an X83 supplement requires Filed",
        versions: ALL,
        phases: &["83"],
        violated: |i| i.status().is_some_and(|s| s != "Filed"),
    },
    Rule {
        code: "item.change-status",
        source: CHANGE,
        message: "an X84 supplement requires Offered",
        versions: ALL,
        phases: &["84"],
        violated: |i| i.status().is_some_and(|s| s != "Offered"),
    },
    Rule {
        code: "item.change-status",
        source: CHANGE,
        message: "invalid supplement status for X86",
        versions: ALL,
        phases: &["86"],
        violated: |i| i.status().is_some_and(|s| !award_status(s)),
    },
];

// GAEB 3.1 §2.8.1.2, 3.2 §4.6.2, 3.3/3.4 §4.6.3 and tgCOStatus.
pub(crate) fn award_status(status: &str) -> bool {
    matches!(
        status,
        "Withdrawn" | "Rejected" | "ObjToRecj" | "FormAckn" | "Approved"
    )
}
