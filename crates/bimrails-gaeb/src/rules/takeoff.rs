use super::{Rule, V32, V33, V34};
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

const PHASES: &[&str] = &[
    "31", "80", "81", "82", "83", "84", "85", "86", "87", "88", "89", "89B",
];
const WITH_EXTENSION: &[&str] = &[
    "31", "80", "81", "82", "83", "84", "85", "86", "87", "88", "89",
];
// GAEB 3.2 §7.3 names X80 to X89, 3.3/3.4 §7.3 X80 to X89B.
const BILLED: &[&str] = &[
    "80", "81", "82", "83", "84", "85", "86", "87", "88", "89", "89B",
];
const REB: &str = "GAEB 3.2–3.4 §7.2.2, REB-VB 23.003 (2009) §§2.2.5, 4.2 p. 32";
const EXTENSION: &str = "BVBS X31 (25.10.2018) §1, GAEB 3.3/2021 §7.5, 3.3/2023 and 3.4 §7.6";

pub(crate) static RULES: &[Rule<Observation>] = &[
    Rule {
        code: "measurement.total",
        source: "GAEB 3.2–3.4 §7.3",
        message: "the stated Qty of a position must be the sum of its takeoff rows",
        versions: &[V32, V33, V34],
        phases: BILLED,
        violated: |v| matches!(v, Observation::Total { differs: true }),
    },
    Rule {
        code: "measurement.method",
        source: "GAEB 3.2–3.4 §§7.2.1–2",
        message: "takeoff rows require a procedure in QtyDetermInfo",
        versions: &[V32, V33, V34],
        phases: PHASES,
        violated: |v| matches!(v, Observation::MissingMethod),
    },
    Rule {
        code: "measurement.address",
        source: REB,
        message: "invalid REB address in columns 70–75",
        versions: &[V32, V33, V34],
        phases: PHASES,
        violated: |v| matches!(v, Observation::InvalidAddress),
    },
    Rule {
        code: "measurement.sign",
        source: "GAEB 3.2–3.4 §§7.1, 7.2.2, REB-VB 23.003 (2009) §§2.1.2–3, table 1 pp. 18–20",
        message: "only coordinates and stations may carry signs in fixed fields",
        versions: &[V32, V33, V34],
        phases: PHASES,
        violated: |v| matches!(v, Observation::Field(FieldIssue::Sign)),
    },
    Rule {
        code: "measurement.operator",
        source: "GAEB 3.2–3.4 §§7.1, 7.2.2, REB-VB 23.003 (2009) §§2.1.3, 2.2.2.2, table 1 p. 19",
        message: "FN 00 and FN 30 permit only +, -, *, / and the closing =",
        versions: &[V32, V33, V34],
        phases: PHASES,
        violated: |v| matches!(v, Observation::Field(FieldIssue::Operator)),
    },
    Rule {
        code: "measurement.duplicate",
        source: REB,
        message: "the REB sheet and line address must be unique",
        versions: &[V32, V33, V34],
        phases: PHASES,
        violated: |v| matches!(v, Observation::Duplicate),
    },
    Rule {
        code: "measurement.explanation",
        source: EXTENSION,
        message: "the first nine characters must match REB columns 14–22",
        versions: &[V32, V33, V34],
        phases: WITH_EXTENSION,
        violated: |v| matches!(v, Observation::Explanation { mismatch: true, .. }),
    },
    Rule {
        code: "measurement.length",
        source: EXTENSION,
        message: "BVBS:Explanation exceeds 56 characters",
        versions: &[V32, V33, V34],
        phases: WITH_EXTENSION,
        violated: |v| matches!(v, Observation::Explanation { long: true, .. }),
    },
    Rule {
        code: "measurement.comment",
        source: "GAEB 3.3/2021 §7.5, 3.3/2023 and 3.4 §7.6 rule 3",
        message: "a comment row cannot carry BVBS:Explanation",
        versions: &[V33, V34],
        phases: WITH_EXTENSION,
        violated: |v| matches!(v, Observation::Explanation { comment: true, .. }),
    },
    Rule {
        code: "measurement.attachment-name",
        source: "GAEB 3.3/2023 and 3.4 §7.4",
        message: "one embedded attachment per name, even for multiple references",
        versions: &[V33, V34],
        phases: &["31"],
        violated: |v| matches!(v, Observation::AttachmentName),
    },
    Rule {
        code: "measurement.attachment-data",
        source: "GAEB 3.3/2023 and 3.4 §7.4, XML Schema Part 2 §3.2.16",
        message: "embedded attachment data must be Base64",
        versions: &[V33, V34],
        phases: &["31"],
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
