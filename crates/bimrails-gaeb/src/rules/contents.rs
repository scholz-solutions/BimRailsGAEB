use super::{ALL, ITEM_RULES_80_86, ItemFacts, ORDINARY_BILLS, Rule};
use crate::Profile;

#[derive(Debug, Default, Eq, Hash, PartialEq)]
pub(crate) struct Content {
    pub quantity_or_exception: bool,
    pub unit: bool,
    pub description: bool,
    pub lead: Lead,
    pub change_number: Option<u16>,
    pub change_status: Option<String>,
}

#[derive(Debug, Default, Eq, Hash, PartialEq)]
pub(crate) struct Lead {
    pub declared: bool,
    pub parts: bool,
    pub repetition: bool,
}

impl ItemFacts {
    // GAEB 3.1 §2.8.2.12, 3.2 §4.6.14, 3.3/3.4 §4.6.15: other X85 items follow X84.
    pub(crate) fn full_required(&self, profile: Profile) -> bool {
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
        source: ITEM_RULES_80_86,
        message: "SumDescr requires SubDescr outside a repetition",
        versions: ALL,
        phases: ORDINARY_BILLS,
        violated: |i| i.lead.declared && !i.lead.parts && !i.lead.repetition,
    },
];

pub(crate) static CHANGE_RULES: &[Rule<Content>] = &[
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
