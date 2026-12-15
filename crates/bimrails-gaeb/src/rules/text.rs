use super::{Rule, RuleSet};

// tgInteger is unbounded. "+01" and "1" identify the same addition.
pub(crate) fn label(raw: &str) -> (bool, &str) {
    let token = raw.trim();
    let digits = token
        .strip_prefix(['+', '-'])
        .unwrap_or(token)
        .trim_start_matches('0');
    (token.starts_with('-') && !digits.is_empty(), digits)
}

#[derive(Debug)]
pub(crate) enum Observation {
    Owner(bool),
    Bidder(bool),
    Outline { owner: bool, bidder: bool },
    Standalone(bool),
    BidderInOutline,
    Duplicate,
}

// X84 tgCompleteText has no flags, even for requested bidder entries.
const MARKED: &[&str] = &["80", "81", "82", "83", "85", "86"];
const DETAIL: &str =
    "GAEB 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3 Description 1, tgCompleteText";
const COMPLEMENT: &str =
    "GAEB 3.2 §§4.6.15, 8.4.3, 10.2, 3.3/3.4 §§4.6.16, 8.1.3.2, 8.2.2.2, 10.1, 10.2, 10.3.2";
const BILLS: &[&str] = &[
    "50.1", "50.2", "51.1", "51.2", "52", "80", "81", "82", "83", "84", "85", "86", "87", "89",
    "89B", "83Z", "84Z", "86ZR", "86ZE",
];

pub(crate) static RULES: &[Rule<Observation>] = &[
    Rule {
        code: "text.owner",
        source: DETAIL,
        message: "owner additions in DetailTxt require ComplTSA",
        set: RuleSet::Common,
        phases: MARKED,
        violated: |v| matches!(v, Observation::Owner(false)),
    },
    Rule {
        code: "text.bidder",
        source: DETAIL,
        message: "bidder additions in DetailTxt require ComplTSB",
        set: RuleSet::Common,
        phases: MARKED,
        violated: |v| matches!(v, Observation::Bidder(false)),
    },
    Rule {
        code: "text.outline",
        source: "GAEB 3.1 §5.4 Description 2",
        message: "an OutlTxt addition in CompleteText requires ComplTSB",
        set: RuleSet::BidderOutlineFlag,
        phases: MARKED,
        violated: |v| matches!(v, Observation::Outline { bidder: false, .. }),
    },
    Rule {
        code: "text.outline",
        source: "GAEB 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3 Description 2",
        message: "an OutlTxt addition in CompleteText requires ComplTSA",
        set: RuleSet::IssuerOutline,
        phases: MARKED,
        violated: |v| matches!(v, Observation::Outline { owner: false, .. }),
    },
    Rule {
        code: "text.short",
        source: "GAEB 3.1 §2.8.2.6, 3.2 §4.6.9, 3.3/3.4 §4.6.10, tgOutlineText",
        message: "standalone outline additions require OutlTSA",
        set: RuleSet::Common,
        phases: MARKED,
        violated: |v| matches!(v, Observation::Standalone(false)),
    },
    Rule {
        code: "text.short-bidder",
        source: COMPLEMENT,
        message: "only the issuer may add outline text",
        set: RuleSet::IssuerOutline,
        phases: BILLS,
        violated: |v| matches!(v, Observation::BidderInOutline),
    },
    Rule {
        code: "text.label",
        source: COMPLEMENT,
        message: "MarkLbl must be unique within a description",
        set: RuleSet::UniqueComplements,
        phases: BILLS,
        violated: |v| matches!(v, Observation::Duplicate),
    },
];
