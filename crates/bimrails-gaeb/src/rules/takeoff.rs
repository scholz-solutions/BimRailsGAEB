//! Rules on quantity takeoff rows, their totals and their embedded attachments.
//! GAEB 3.2–3.4 §7 and REB-VB 23.003 define the row layout.
use super::{Findings, Rule, generated};
use crate::{
    At, Profile,
    bill::entry::Entry,
    generated::central::{self, Element},
    measurement::{self, Edition, FieldIssue, QtyDeterm},
    model::walk,
};
use std::collections::HashSet;

/// A takeoff row with one explanation that BVBS attaches to it.
struct Explanation<'a> {
    row: &'a str,
    text: &'a str,
}

impl Explanation<'_> {
    const RULES: [Rule<Self>; 3] = [
        Rule {
            meta: &generated::MEASUREMENT_EXPLANATION,
            violated: |e| {
                let expected = e.text.chars().chain(std::iter::repeat(' ')).take(9);
                !e.comment() && !e.row.chars().skip(13).take(9).eq(expected)
            },
        },
        Rule {
            meta: &generated::MEASUREMENT_LENGTH,
            violated: |e| e.text.chars().nth(56).is_some(),
        },
        Rule {
            meta: &generated::MEASUREMENT_COMMENT,
            violated: Self::comment,
        },
    ];

    fn comment(&self) -> bool {
        self.row.chars().nth(12) == Some('*')
    }
}

// One row: its address among those seen, its fields and its explanations.
fn row(
    line: &central::QDetermItem,
    reb_2009: bool,
    seen: &mut HashSet<String>,
    out: &mut Findings,
) {
    let Some(takeoff) = &line.q_takeoff else {
        return;
    };
    let Some(row) = &takeoff.row else {
        return;
    };
    let at = At::of(takeoff.at);
    let field: String = row.chars().skip(69).take(6).collect();
    match measurement::address(&field) {
        None => out.report(at, &generated::MEASUREMENT_ADDRESS),
        Some(key) => {
            if !seen.insert(key) {
                out.report(at, &generated::MEASUREMENT_DUPLICATE);
            }
        }
    }
    if reb_2009 {
        let chars: Vec<_> = row.chars().take(81).collect();
        for issue in measurement::field_issues(&chars) {
            let rule = match issue {
                FieldIssue::Sign => &generated::MEASUREMENT_SIGN,
                FieldIssue::Operator => &generated::MEASUREMENT_OPERATOR,
            };
            out.report(at, rule);
        }
    }
    for text in line.explanations() {
        let subject = Explanation { row, text: &text };
        out.check(&Explanation::RULES, At::of(line.at), &subject);
    }
}

pub(super) fn check(root: &central::Root, profile: Profile, out: &mut Findings) {
    let Some((group, boq)) = measurement::bill(root, profile.family) else {
        return;
    };
    let mut rows = Vec::new();
    walk("BoQ", Element::BoQ(boq), &mut |trail| {
        if let Some(Entry::Item(item)) = Entry::of(trail)
            && let Some(detail) = item.qty_determ.as_deref()
        {
            rows.extend(&detail.q_determ_item);
        }
    });
    let (_, method) = measurement::method(group, boq);
    if !rows.is_empty() && method.is_none() {
        let header = boq.boq_info.as_ref().map_or(group.at(), |i| i.at);
        out.report(At::of(header), &generated::MEASUREMENT_METHOD);
    }
    let reb_2009 = method.and_then(|m| Edition::of(m)) == Some(Edition::Reb2009);
    let mut seen = HashSet::new();
    for line in rows {
        row(line, reb_2009, &mut seen, out);
    }
    attachments(boq, out);
}

/// GAEB 3.2–3.4 §7.3: the total of a position (QtyDeterm/Qty) is formed by
/// the sum of its takeoff rows. Nothing is compared where REB-VB 23.003
/// cannot evaluate the rows.
pub(super) fn totals(model: &QtyDeterm, out: &mut Findings) {
    let Some(edition) = model.edition else {
        return;
    };
    let Ok(results) = measurement::calculate(&model.entries, edition) else {
        return;
    };
    for (entry, result) in model.entries.iter().zip(results) {
        if !entry.rows.is_empty()
            && let (Some(total), Some(stated), Some(at)) =
                (result.total, entry.stated.as_ref(), entry.quantity)
            && &total.0 != stated.value()
        {
            out.report(at, &generated::MEASUREMENT_TOTAL);
        }
    }
}

// GAEB 3.3/2023 and 3.4 §7.5.4: the names of attached files are unique and
// their data is Base64.
fn attachments(boq: &central::BoQ, out: &mut Findings) {
    let Some(catalog) = &boq.ctlg_attachment else {
        return;
    };
    let mut names = HashSet::new();
    for file in &catalog.attachment {
        if let Some(name) = &file.name
            && !names.insert(name)
        {
            out.report(
                At::child(file.at, "Name"),
                &generated::MEASUREMENT_ATTACHMENT_NAME,
            );
        }
        if let Some(data) = &file.data
            && !base64(data.bytes())
        {
            out.report(
                At::child(file.at, "Data"),
                &generated::MEASUREMENT_ATTACHMENT_DATA,
            );
        }
    }
}

// XML Schema Part 2 §3.2.16. B04 and B16 restrict unused bits before padding.
// Validate encoded text without materializing the image or PDF.
fn base64(bytes: impl Iterator<Item = u8>) -> bool {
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
