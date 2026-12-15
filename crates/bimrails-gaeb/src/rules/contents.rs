use super::{ITEM_RULES_80_86, ItemFacts, ORDINARY_BILLS, Rule, RuleContext, RuleSet};

#[derive(Clone, Debug, Default, Eq, Hash, PartialEq)]
pub(crate) struct Content {
    pub quantity_or_exception: bool,
    pub unit: bool,
    pub description: bool,
    pub lead: Lead,
    pub change_number: Option<u16>,
    pub change_status: Option<String>,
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
        // tgCONo reserves 0 for the main contract and 999 for the complete contract.
        self.change_number
            .filter(|v| (1..999).contains(v))
            .and(self.change_status.as_deref())
    }
}

const FULL: &[&str] = &["80", "81", "82", "83", "85", "86"];
pub(crate) const CHANGE: &str = "GAEB 3.1 §2.8.1.2, 3.2 §4.6.2, 3.3/3.4 §4.6.3 and tgCONo";

pub(crate) static RULES: &[Rule<Content>] = &[
    Rule {
        code: "item.quantity",
        source: ITEM_RULES_80_86,
        message: "missing Qty without QtyTBD or LumpSumItem",
        set: RuleSet::Common,
        phases: FULL,
        violated: |i| !i.quantity_or_exception,
    },
    Rule {
        code: "item.unit",
        source: ITEM_RULES_80_86,
        message: "missing QU",
        set: RuleSet::Common,
        phases: FULL,
        violated: |i| !i.unit,
    },
    Rule {
        code: "item.description",
        source: ITEM_RULES_80_86,
        message: "missing Description",
        set: RuleSet::Common,
        phases: FULL,
        violated: |i| !i.description,
    },
    Rule {
        code: "item.sub-description",
        source: ITEM_RULES_80_86,
        message: "SumDescr requires SubDescr outside a repetition",
        set: RuleSet::Common,
        phases: ORDINARY_BILLS,
        violated: |i| i.lead.declared && !i.lead.parts && !i.lead.repetition,
    },
];

pub(crate) static CHANGE_RULES: &[Rule<Content>] = &[
    Rule {
        code: "item.change-status",
        source: CHANGE,
        message: "an X83 supplement requires Filed",
        set: RuleSet::Common,
        phases: &["83"],
        violated: |i| i.status().is_some_and(|s| s != "Filed"),
    },
    Rule {
        code: "item.change-status",
        source: CHANGE,
        message: "an X84 supplement requires Offered",
        set: RuleSet::Common,
        phases: &["84"],
        violated: |i| i.status().is_some_and(|s| s != "Offered"),
    },
    Rule {
        code: "item.change-status",
        source: CHANGE,
        message: "invalid supplement status for X86",
        set: RuleSet::Common,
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
