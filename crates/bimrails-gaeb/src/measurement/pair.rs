//! Checks of an X31 quantity determination against the bill it derives from.
//! Implements GAEB 3.2–3.4 §§7.1–7.3 and matches positions by
//! complete OZ, since XML IDs differ across files.

use super::{Entry, QtyDeterm};
use crate::rules::Issue;
use std::collections::{HashMap, HashSet};

const SOURCE: &str = "GAEB 3.2–3.4 §§7.1–7.3, X31 tgQtyDetermination, tgBoQQD, tgItemQD";

fn check_header(source: &QtyDeterm, reply: &QtyDeterm, errors: &mut Vec<Issue>) {
    for (name, (at, value)) in &reply.references {
        if source
            .references
            .get(name)
            .is_some_and(|(_, original)| original != value)
        {
            errors.push(Issue::new(
                *at,
                "measurement.reference",
                &format!("changed {name}"),
                SOURCE,
            ));
        }
    }
    if reply.edition.is_none() || source.method_at.is_some() && source.edition != reply.edition {
        let at = reply.method_at.unwrap_or(reply.at.into());
        errors.push(Issue::new(
            at,
            "measurement.method",
            "missing or incompatible REB method",
            SOURCE,
        ));
    }
}

pub(crate) const LEVEL_FIELDS: [&str; 4] = ["Type", "Length", "Num", "Alignment"];

fn compare_levels(
    source: &QtyDeterm,
    reply: &QtyDeterm,
    unparsed: Vec<[bool; 4]>,
    errors: &mut Vec<Issue>,
) {
    if source.level_offsets.len() != reply.level_offsets.len() {
        errors.push(Issue::new(
            reply.at,
            "measurement.breakdown",
            "different number of BoQBkdn levels",
            SOURCE,
        ));
    }
    // GAEB 3.2–3.4 §7.3, tgBoQQD: compare the key layout, independent of
    // level labels and the spelling of the integer length.
    let changes = source
        .levels
        .as_ref()
        .zip(reply.levels.as_ref())
        .into_iter()
        .flat_map(|(a, b)| a.iter().zip(b))
        .map(|(a, b)| {
            [
                a.part != b.part,
                a.width != b.width,
                a.numeric != b.numeric,
                a.alignment != b.alignment,
            ]
        })
        .chain(unparsed);
    for (fields, offsets) in changes.zip(&reply.level_offsets) {
        for ((changed, at), name) in fields.into_iter().zip(offsets).zip(LEVEL_FIELDS) {
            if changed {
                errors.push(Issue::new(
                    *at,
                    "measurement.breakdown",
                    &format!("different BoQBkdn/{name}"),
                    SOURCE,
                ));
            }
        }
    }
}

#[expect(
    clippy::arithmetic_side_effects,
    reason = "Each entry is counted at most once per input element and only positive counts are decremented"
)]
fn compare_list(
    original: &[(usize, String)],
    actual: &[(usize, String)],
    at: usize,
    code: &'static str,
    errors: &mut Vec<Issue>,
) {
    let mut present = HashMap::new();
    for (_, value) in original {
        *present.entry(value).or_insert(0usize) += 1;
    }
    for (offset, value) in actual {
        if let Some(n) = present.get_mut(value).filter(|n| **n > 0) {
            *n -= 1;
        } else {
            errors.push(Issue::new(
                *offset,
                code,
                "changed or unexpected takeoff data",
                SOURCE,
            ));
        }
    }
    for _ in actual.len()..original.len() {
        errors.push(Issue::new(at, code, "missing takeoff data", SOURCE));
    }
}

fn compare_entry(original: &Entry, actual: &Entry, errors: &mut Vec<Issue>) {
    if original.detail.is_none() {
        return;
    }
    let Some(at) = actual.detail else {
        errors.push(Issue::new(
            actual.at,
            "measurement.missing",
            "missing QtyDeterm",
            SOURCE,
        ));
        return;
    };
    if original.stated.as_ref().map(crate::Decimal::value)
        != actual.stated.as_ref().map(crate::Decimal::value)
    {
        errors.push(Issue::new(
            actual.quantity.unwrap_or(at.into()),
            "measurement.quantity",
            "changed takeoff Qty",
            SOURCE,
        ));
    }
    compare_list(&original.rows, &actual.rows, at, "measurement.row", errors);
    compare_list(
        &original.assignments,
        &actual.assignments,
        at,
        "measurement.assignment",
        errors,
    );
}

// §7.2.2 uses the complete OZ, including the index. BVBS 57/58 and
// 76/77 assign different XML IDs to the same positions across files.
pub(crate) fn check(source: &QtyDeterm, reply: &QtyDeterm, unparsed: Vec<[bool; 4]>) -> Vec<Issue> {
    let mut errors = vec![];
    check_header(source, reply, &mut errors);
    compare_levels(source, reply, unparsed, &mut errors);
    let mut seen = HashSet::new();
    let original: HashMap<_, _> = source.entries.iter().map(|e| (&e.number, e)).collect();
    for entry in &reply.entries {
        if let Some(expected) = original
            .get(&entry.number)
            .filter(|_| seen.insert(&entry.number))
        {
            compare_entry(expected, entry, &mut errors);
        } else {
            errors.push(Issue::new(
                entry.at,
                "measurement.position",
                "unknown or duplicate takeoff OZ",
                SOURCE,
            ));
        }
    }
    for item in &source.entries {
        if item.detail.is_some() && !seen.contains(&item.number) {
            errors.push(Issue::new(
                reply.at,
                "measurement.missing",
                &format!("missing takeoff for {}", item.id),
                SOURCE,
            ));
        }
    }
    errors
}
