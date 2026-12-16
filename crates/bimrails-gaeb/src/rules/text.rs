use super::{Rule, generated};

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

pub(crate) static RULES: &[Rule<Observation>] = &[
    Rule {
        meta: &generated::TEXT_OWNER,
        violated: |v| matches!(v, Observation::Owner(false)),
    },
    Rule {
        meta: &generated::TEXT_BIDDER,
        violated: |v| matches!(v, Observation::Bidder(false)),
    },
    Rule {
        meta: &generated::TEXT_OUTLINE_V31,
        violated: |v| matches!(v, Observation::Outline { bidder: false, .. }),
    },
    Rule {
        meta: &generated::TEXT_OUTLINE_V32,
        violated: |v| matches!(v, Observation::Outline { owner: false, .. }),
    },
    Rule {
        meta: &generated::TEXT_SHORT,
        violated: |v| matches!(v, Observation::Standalone(false)),
    },
    Rule {
        meta: &generated::TEXT_SHORT_BIDDER,
        violated: |v| matches!(v, Observation::BidderInOutline),
    },
    Rule {
        meta: &generated::TEXT_LABEL,
        violated: |v| matches!(v, Observation::Duplicate),
    },
];
