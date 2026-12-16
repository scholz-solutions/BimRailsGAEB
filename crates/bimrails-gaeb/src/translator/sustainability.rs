//! Collects observations on sustainability catalogs and item indicators in GAEB 3.4 bills.

use super::{Node, scalar};
use crate::{
    Profile,
    rules::sustainability::{Observation, PHASES},
};
use std::collections::HashSet;

// xs:normalizedString replaces whitespace without collapsing it (XSD 1.0 §3.3.1).
fn repeated(node: Node<'_, '_>, keys: &mut HashSet<String>) -> bool {
    node.attribute("Key")
        .is_some_and(|key| !keys.insert(key.replace(['\n', '\r', '\t'], " ")))
}

fn fields(node: Node<'_, '_>, ns: &str, out: &mut Vec<(usize, Observation)>) {
    if let Some(value) = node.attribute("Value") {
        out.push((node.range().start, Observation::Value(value.into())));
    }
    let mut stages = HashSet::new();
    for field in node.children() {
        if field.has_tag_name((ns, "Source"))
            && let Some(source) = scalar(field)
        {
            out.push((field.range().start, Observation::Source(source)));
        }
        if field.has_tag_name((ns, "Stage")) && repeated(field, &mut stages) {
            out.push((field.range().start, Observation::Stage));
        }
    }
}

pub(super) fn observe(root: Node<'_, '_>, profile: Profile) -> Vec<(usize, Observation)> {
    if !profile.version.translator().bill.indicators || !PHASES.contains(&profile.phase.as_str()) {
        return vec![];
    }
    let ns = profile.namespace;
    let mut out = Vec::new();
    for node in root.descendants() {
        if node.has_tag_name((ns, "BoQInfo")) {
            let mut catalog = HashSet::new();
            for entry in node
                .children()
                .filter(|n| n.has_tag_name((ns, "CtlgSustainability")))
            {
                if repeated(entry, &mut catalog) {
                    out.push((entry.range().start, Observation::Catalog));
                }
            }
        }
        if node.has_tag_name((ns, "Sustainability"))
            && node
                .parent_element()
                .is_some_and(|p| p.has_tag_name((ns, "Item")))
        {
            let mut keys = HashSet::new();
            for indicator in node
                .children()
                .filter(|n| n.has_tag_name((ns, "Indicator")))
            {
                if repeated(indicator, &mut keys) {
                    out.push((indicator.range().start, Observation::Indicator));
                }
                fields(indicator, ns, &mut out);
            }
        }
    }
    out
}
