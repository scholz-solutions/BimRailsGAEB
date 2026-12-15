use super::Source;
use crate::award::Issue;
use std::collections::{BTreeMap, HashMap, HashSet};

const SOURCE: &str = "GAEB 3.2–3.4 §§7.1–7.3, X31 tgQtyDetermination, tgBoQQD, tgItemQD";

pub(crate) struct Entry {
    pub at: usize,
    pub detail: Option<usize>,
    pub quantity: Option<usize>,
    pub item: Source,
    pub assignments: Vec<(usize, String)>,
}

pub(crate) type Fields = BTreeMap<&'static str, (usize, String)>;

pub(crate) struct Record {
    pub at: usize,
    pub references: Fields,
    pub method: Option<(usize, String)>,
    pub levels: Vec<(usize, Fields)>,
    pub entries: Vec<Entry>,
}

fn check_header(source: &Record, reply: &Record, errors: &mut Vec<Issue>) {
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
    if !reply.method.as_ref().is_some_and(|(_, v)| {
        matches!(v.as_str(), "REB23003-1979" | "REB23003-2009")
            && source.method.as_ref().is_none_or(|(_, key)| key == v)
    }) {
        let at = reply.method.as_ref().map_or(reply.at, |m| m.0);
        errors.push(Issue::new(
            at,
            "measurement.method",
            "missing or incompatible REB method",
            SOURCE,
        ));
    }
    compare_levels(source, reply, errors);
}

fn compare_levels(source: &Record, reply: &Record, errors: &mut Vec<Issue>) {
    if source.levels.len() != reply.levels.len() {
        errors.push(Issue::new(
            reply.at,
            "measurement.breakdown",
            "different number of BoQBkdn levels",
            SOURCE,
        ));
    }
    for ((_, original), (at, level)) in source.levels.iter().zip(&reply.levels) {
        for name in ["Type", "Length", "Num", "Alignment"] {
            let rule = original.get(name).map(|p| &p.1);
            let current = level.get(name);
            if rule != current.map(|p| &p.1) {
                errors.push(Issue::new(
                    current.map_or(*at, |p| p.0),
                    "measurement.breakdown",
                    &format!("different BoQBkdn/{name}"),
                    SOURCE,
                ));
            }
        }
    }
}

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
    if original.item.stated.as_ref().map(crate::Decimal::value)
        != actual.item.stated.as_ref().map(crate::Decimal::value)
    {
        errors.push(Issue::new(
            actual.quantity.unwrap_or(at),
            "measurement.quantity",
            "changed takeoff Qty",
            SOURCE,
        ));
    }
    compare_list(
        &original.item.rows,
        &actual.item.rows,
        at,
        "measurement.row",
        errors,
    );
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
pub(crate) fn check(source: &Record, reply: &Record) -> Vec<Issue> {
    let mut errors = vec![];
    check_header(source, reply, &mut errors);
    let mut seen = HashSet::new();
    let original: HashMap<_, _> = source.entries.iter().map(|e| (&e.item.number, e)).collect();
    for entry in &reply.entries {
        if let Some(expected) = original
            .get(&entry.item.number)
            .filter(|_| seen.insert(&entry.item.number))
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
        if item.detail.is_some() && !seen.contains(&item.item.number) {
            errors.push(Issue::new(
                reply.at,
                "measurement.missing",
                &format!("missing takeoff for {}", item.item.id),
                SOURCE,
            ));
        }
    }
    errors
}
