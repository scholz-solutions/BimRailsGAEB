//! Rules on quantity takeoff rows, their totals and their embedded attachments.
//! GAEB 3.2–3.4 §7 and REB-VB 23.003 define the row layout.
use super::{Rule, generated};
use crate::measurement::FieldIssue;
use std::collections::HashSet;

#[derive(Debug)]
pub(crate) enum Observation {
    MissingMethod,
    AttachmentName,
    AttachmentData,
    InvalidAddress,
    Field(FieldIssue),
    Duplicate,
    Explanation {
        mismatch: bool,
        long: bool,
        comment: bool,
    },
    Total {
        differs: bool,
    },
}

pub(crate) static RULES: &[Rule<Observation>] = &[
    Rule {
        meta: &generated::MEASUREMENT_TOTAL,
        violated: |v| matches!(v, Observation::Total { differs: true }),
    },
    Rule {
        meta: &generated::MEASUREMENT_METHOD,
        violated: |v| matches!(v, Observation::MissingMethod),
    },
    Rule {
        meta: &generated::MEASUREMENT_ADDRESS,
        violated: |v| matches!(v, Observation::InvalidAddress),
    },
    Rule {
        meta: &generated::MEASUREMENT_SIGN,
        violated: |v| matches!(v, Observation::Field(FieldIssue::Sign)),
    },
    Rule {
        meta: &generated::MEASUREMENT_OPERATOR,
        violated: |v| matches!(v, Observation::Field(FieldIssue::Operator)),
    },
    Rule {
        meta: &generated::MEASUREMENT_DUPLICATE,
        violated: |v| matches!(v, Observation::Duplicate),
    },
    Rule {
        meta: &generated::MEASUREMENT_EXPLANATION,
        violated: |v| matches!(v, Observation::Explanation { mismatch: true, .. }),
    },
    Rule {
        meta: &generated::MEASUREMENT_LENGTH,
        violated: |v| matches!(v, Observation::Explanation { long: true, .. }),
    },
    Rule {
        meta: &generated::MEASUREMENT_COMMENT,
        violated: |v| matches!(v, Observation::Explanation { comment: true, .. }),
    },
    Rule {
        meta: &generated::MEASUREMENT_ATTACHMENT_NAME,
        violated: |v| matches!(v, Observation::AttachmentName),
    },
    Rule {
        meta: &generated::MEASUREMENT_ATTACHMENT_DATA,
        violated: |v| matches!(v, Observation::AttachmentData),
    },
];

pub(crate) fn address(row: &str, seen: &mut HashSet<String>) -> Option<Observation> {
    let field: String = row.chars().skip(69).take(6).collect();
    match crate::measurement::address(&field) {
        None => Some(Observation::InvalidAddress),
        Some(key) => (!seen.insert(key)).then_some(Observation::Duplicate),
    }
}

pub(crate) fn explanation(row: &str, text: &str) -> Observation {
    let comment = row.chars().nth(12) == Some('*');
    let expected = text.chars().chain(std::iter::repeat(' ')).take(9);
    Observation::Explanation {
        mismatch: !comment && !row.chars().skip(13).take(9).eq(expected),
        long: text.chars().nth(56).is_some(),
        comment,
    }
}

// XML Schema Part 2 §3.2.16. B04 and B16 restrict unused bits before padding.
// Validate encoded text without materializing the image or PDF.
pub(crate) fn base64(bytes: impl Iterator<Item = u8>) -> bool {
    let mut input = bytes.filter(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n'));
    let alphabet = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/');
    while let Some(first) = input.next() {
        let (Some(second), Some(third), Some(last)) = (input.next(), input.next(), input.next())
        else {
            return false;
        };
        if !alphabet(first) || !alphabet(second) {
            return false;
        }
        if last == b'=' {
            let valid = if third == b'=' {
                b"AQgw".contains(&second)
            } else {
                b"AEIMQUYcgkosw048".contains(&third)
            };
            return valid && input.next().is_none();
        }
        if !alphabet(third) || !alphabet(last) {
            return false;
        }
    }
    true
}
