//! Rules on the required content of items and the change status of supplement positions.
//! `CHANGE_RULES` check `CONo` and `COStatus` against the phase.
use super::{ItemFacts, Rule, RuleContext, generated};
use crate::Phase;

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
        profile.phase != Phase::X85 || self.status.full_alternative
    }
}

impl Content {
    fn status(&self) -> Option<&str> {
        self.supplement.and(self.change_status.as_deref())
    }
}

pub(crate) const CHANGE: &str = "GAEB 3.1 §2.8.1.2, 3.2 §4.6.2, 3.3/3.4 §4.6.3 and tgCONo";

pub(crate) static RULES: &[Rule<Content>] = &[
    Rule {
        meta: &generated::ITEM_QUANTITY,
        violated: |i| !i.quantity_or_exception,
    },
    Rule {
        meta: &generated::ITEM_UNIT,
        violated: |i| !i.unit,
    },
    Rule {
        meta: &generated::ITEM_DESCRIPTION,
        violated: |i| !i.description,
    },
    Rule {
        meta: &generated::ITEM_SUB_DESCRIPTION_V31,
        violated: |i| i.lead.declared && !i.lead.parts && !i.lead.repetition,
    },
    Rule {
        meta: &generated::ITEM_SUB_DESCRIPTION_V33,
        violated: |i| i.lead.declared && !i.lead.parts,
    },
];

pub(crate) static CHANGE_RULES: &[Rule<Content>] = &[
    Rule {
        meta: &generated::ITEM_SUPPLEMENT_NUMBER,
        violated: |i| i.scope == Scope::Supplement && i.supplement.is_none(),
    },
    Rule {
        meta: &generated::ITEM_CHANGE_STATUS_83,
        violated: |i| i.status().is_some_and(|s| s != "Filed"),
    },
    Rule {
        meta: &generated::ITEM_CHANGE_STATUS_84,
        violated: |i| i.status().is_some_and(|s| s != "Offered"),
    },
    Rule {
        meta: &generated::ITEM_CHANGE_STATUS_86,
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
