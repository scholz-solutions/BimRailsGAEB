use super::{Issue, ObservedItem};
use std::collections::{BTreeSet, HashSet};

pub(crate) const SOURCE: &str = "GAEB 3.1 §2.8.1.2, 3.2 §4.6.2, 3.3/3.4 §4.6.3, tgCONo";
pub(crate) const FILED: &str = "Filed";

#[derive(Default)]
pub(crate) struct Selection {
    pub positions: HashSet<usize>,
    pub numbers: HashSet<u16>,
}

// CONo identifies the origin, not the owner's decision to request a fresh bid.
// tgCONo reserves 0 for the main contract and 999 for the entire contract.
pub(crate) fn select<'a>(
    items: impl Iterator<Item = &'a ObservedItem>,
    requested: &BTreeSet<String>,
) -> Result<Selection, Issue> {
    let mut selected = Selection::default();
    let mut ids = HashSet::new();
    for item in items {
        let Some(id) = item
            .id
            .as_deref()
            .map(str::trim)
            .filter(|id| requested.contains(*id))
        else {
            continue;
        };
        if id.is_empty() || !ids.insert(id) {
            return Err(Issue::new(
                item.offset,
                "phase.id",
                "missing or ambiguous item ID",
                SOURCE,
            ));
        }
        let Some(number) = item
            .facts
            .content
            .change_number
            .filter(|v| (1..999).contains(v))
        else {
            return Err(Issue::new(
                item.offset,
                "phase.supplement",
                "expected a supplement position with CONo 1–998",
                SOURCE,
            ));
        };
        selected.positions.insert(item.offset);
        selected.numbers.insert(number);
    }
    if requested.len() != ids.len() {
        return Err(Issue::new(0, "phase.id", "unknown item ID", SOURCE));
    }
    Ok(selected)
}
