//! Selects the X86 supplement positions whose prices a new X83 invitation requests.
//! `CONo` identifies the supplement of each position (GAEB 3.2 §4.6.2, 3.3/3.4 §4.6.3).
use super::{Issue, ObservedItem};
use std::collections::{BTreeSet, HashSet};

pub(crate) const SOURCE: &str = "GAEB 3.1 §2.8.1.2, 3.2 §4.6.2, 3.3/3.4 §4.6.3, tgCONo";
pub(crate) const FILED: &str = "Filed";

#[derive(Default)]
pub(crate) struct Selection {
    pub positions: HashSet<usize>,
    pub numbers: HashSet<crate::bill::SupplementNumber>,
}

// CONo identifies the origin, not the owner's decision to request a fresh bid.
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
        let Some(number) = item.facts.content.supplement else {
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
    Ok(selected)
}

impl Selection {
    /// Whether every requested ID named a position: each accepted ID adds
    /// exactly one position offset. An unknown ID has no location in the
    /// source, so the caller reports it without one.
    pub(crate) fn covers(&self, requested: &BTreeSet<String>) -> bool {
        self.positions.len() == requested.len()
    }
}
