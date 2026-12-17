//! Collects observations on sustainability catalogs and item indicators in GAEB 3.4 bills.

use crate::Phase;
use crate::{
    At,
    generated::central::{self, Element},
    rules::sustainability::{Observation, PHASES},
};
use std::collections::HashSet;

// xs:normalizedString replaces whitespace without collapsing it (XSD 1.0 §3.3.1).
fn repeated(key: Option<&str>, keys: &mut HashSet<String>) -> bool {
    key.is_some_and(|key| !keys.insert(key.replace(['\n', '\r', '\t'], " ")))
}

fn fields(indicator: &central::SustainabilityIndicator, out: &mut Vec<(At, Observation)>) {
    if let Some(value) = &indicator.value_attr {
        out.push((At::of(indicator.at), Observation::Value(value.clone())));
    }
    if let Some(source) = &indicator.source {
        out.push((
            At::child(indicator.at, "Source"),
            Observation::Source(source.clone()),
        ));
    }
    let mut stages = HashSet::new();
    for stage in &indicator.stage {
        if repeated(stage.key.as_deref(), &mut stages) {
            out.push((At::of(stage.at), Observation::Stage));
        }
    }
}

// GAEB 3.4 §4.3: the catalog in BoQInfo and the indicators of each item.
pub(super) fn observe(root: &central::Root, phase: Phase) -> Vec<(At, Observation)> {
    let mut out = Vec::new();
    if !PHASES.contains(&phase) {
        return out;
    }
    let (name, element) = root.element();
    crate::model::walk(name, element, &mut |trail| match trail.last() {
        Some((_, Element::BoQInfo(info))) => {
            let mut catalog = HashSet::new();
            for entry in &info.ctlg_sustainability {
                if repeated(entry.key.as_deref(), &mut catalog) {
                    out.push((At::of(entry.at), Observation::Catalog));
                }
            }
        }
        Some((_, Element::Item(item))) => {
            let mut keys = HashSet::new();
            for indicator in item.sustainability.iter().flat_map(|s| &s.indicator) {
                if repeated(indicator.key.as_deref(), &mut keys) {
                    out.push((At::of(indicator.at), Observation::Indicator));
                }
                fields(indicator, &mut out);
            }
        }
        _ => {}
    });
    out
}
