//! Checks of an X31 quantity determination against the bill it derives from.
//! Implements GAEB 3.2–3.4 §§7.1–7.3 and matches positions by
//! complete OZ, since XML IDs differ across files.

use super::{Entry, QtyDeterm};
use crate::rules::Issue;
use crate::rules::generated as r;
use std::collections::{HashMap, HashSet};

fn check_header(source: &QtyDeterm, reply: &QtyDeterm, errors: &mut Vec<Issue>) {
    for (name, (at, value)) in &reply.references {
        if source
            .references
            .get(name)
            .is_some_and(|(_, original)| original != value)
        {
            errors.push(Issue::found(
                *at,
                &r::MEASUREMENT_REFERENCE,
                &format!("changed {name}"),
            ));
        }
    }
    if reply.edition.is_none() || source.method_at.is_some() && source.edition != reply.edition {
        let at = reply.method_at.unwrap_or(reply.at.into());
        errors.push(Issue::found(
            at,
            &r::MEASUREMENT_METHOD_PAIR,
            "missing or incompatible REB method",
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
        errors.push(Issue::found(
            reply.at,
            &r::MEASUREMENT_BREAKDOWN,
            "different number of BoQBkdn levels",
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
                errors.push(Issue::found(
                    *at,
                    &r::MEASUREMENT_BREAKDOWN,
                    &format!("different BoQBkdn/{name}"),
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
    rule: &crate::BusinessRule,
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
            errors.push(Issue::found(
                *offset,
                rule,
                "changed or unexpected takeoff data",
            ));
        }
    }
    for _ in actual.len()..original.len() {
        errors.push(Issue::found(at, rule, "missing takeoff data"));
    }
}

fn compare_entry(original: &Entry, actual: &Entry, errors: &mut Vec<Issue>) {
    if original.detail.is_none() {
        return;
    }
    let Some(at) = actual.detail else {
        errors.push(Issue::found(
            actual.at,
            &r::MEASUREMENT_MISSING,
            "missing QtyDeterm",
        ));
        return;
    };
    if original.stated.as_ref().map(crate::Decimal::value)
        != actual.stated.as_ref().map(crate::Decimal::value)
    {
        errors.push(Issue::found(
            actual.quantity.unwrap_or(at.into()),
            &r::MEASUREMENT_QUANTITY,
            "changed takeoff Qty",
        ));
    }
    compare_list(
        &original.rows,
        &actual.rows,
        at,
        &r::MEASUREMENT_ROW,
        errors,
    );
    compare_list(
        &original.assignments,
        &actual.assignments,
        at,
        &r::MEASUREMENT_ASSIGNMENT,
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
            errors.push(Issue::found(
                entry.at,
                &r::MEASUREMENT_POSITION,
                "unknown or duplicate takeoff OZ",
            ));
        }
    }
    for item in &source.entries {
        if item.detail.is_some() && !seen.contains(&item.number) {
            errors.push(Issue::found(
                reply.at,
                &r::MEASUREMENT_MISSING,
                &format!("missing takeoff for {}", item.id),
            ));
        }
    }
    errors
}
