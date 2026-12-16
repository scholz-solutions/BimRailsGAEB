//! Rules on owner and bidder additions, outline text and style properties in descriptions.
//! `label` normalizes `MarkLbl` numbers so that "+01" and "1" name the same addition.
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
    Style { unknown: bool, tabs: bool },
}

// Properties of the style attribute (3.1 §5.5, 3.2/3.3 §11.3.2, 3.4 §12.3.2);
// tgAttStyle leaves its values to this table. 3.1 has no tab properties.
const PROPERTIES: &[&str] = &[
    "font-style",
    "font-size",
    "textwidth",
    "font-weight",
    "text-decoration",
    "color",
    "background",
    "vertical-align",
    "text-align",
    "font-family",
    "width",
    "margin-top",
    "margin-right",
    "margin-bottom",
    "margin-left",
    "list-style",
    "border",
    "border-top",
    "border-left",
    "border-bottom",
    "border-right",
    "border-style",
    "border-color",
    "align",
    "line-height",
    "text-indent",
];
const TAB_PROPERTIES: &[&str] = &["tab-stops", "tab-interval", "mso-tab-count"];

/// Names properties outside the table and tab properties in one style value.
/// Names compare without case: the table itself writes `Color` and `color`.
pub(crate) fn style(value: &str) -> Observation {
    let (mut unknown, mut tabs) = (false, false);
    for declaration in value.split(';').filter(|d| !d.trim().is_empty()) {
        let name = declaration
            .split_once(':')
            .map_or("", |(name, _)| name.trim())
            .to_ascii_lowercase();
        if TAB_PROPERTIES.contains(&name.as_str()) {
            tabs = true;
        } else if !PROPERTIES.contains(&name.as_str()) {
            unknown = true;
        }
    }
    Observation::Style { unknown, tabs }
}

pub(crate) static RULES: &[Rule<Observation>] = &[
    Rule {
        meta: &generated::TEXT_OWNER_V31,
        violated: |v| matches!(v, Observation::Owner(false)),
    },
    Rule {
        meta: &generated::TEXT_OWNER,
        violated: |v| matches!(v, Observation::Owner(false)),
    },
    Rule {
        meta: &generated::TEXT_BIDDER_V31,
        violated: |v| matches!(v, Observation::Bidder(false)),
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
        meta: &generated::TEXT_SHORT_V31,
        violated: |v| matches!(v, Observation::Standalone(false)),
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
        meta: &generated::TEXT_STYLE_V31,
        violated: |v| matches!(v, Observation::Style { unknown, tabs } if *unknown || *tabs),
    },
    Rule {
        meta: &generated::TEXT_STYLE,
        violated: |v| matches!(v, Observation::Style { unknown: true, .. }),
    },
    Rule {
        meta: &generated::TEXT_LABEL,
        violated: |v| matches!(v, Observation::Duplicate),
    },
];
