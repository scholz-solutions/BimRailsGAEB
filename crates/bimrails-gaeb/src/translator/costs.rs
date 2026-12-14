use crate::{
    Profile,
    rules::costs::{Catalog, Definition, Observation, PHASES},
};
use roxmltree::Node;

fn has_text(node: Node<'_, '_>, name: &str, ns: &str) -> bool {
    node.children()
        .filter(|n| n.has_tag_name((ns, name)))
        .flat_map(|n| n.descendants())
        .any(|n| n.is_text() && n.text().is_some_and(|t| !t.trim().is_empty()))
}

pub(super) fn observe(root: Node<'_, '_>, profile: Profile) -> Vec<(usize, Observation)> {
    let mut observations = Vec::new();
    if !PHASES.contains(&profile.phase) {
        return observations;
    }
    let ns = profile.namespace;
    for bill in root
        .children()
        .filter(|n| n.has_tag_name((ns, profile.family)))
        .flat_map(|family| family.children())
        .filter(|n| n.has_tag_name((ns, "BoQ")))
    {
        let mut types = Catalog::default();
        for kind in bill
            .children()
            .filter(|n| n.has_tag_name((ns, "BoQInfo")))
            .flat_map(|info| info.children())
            .filter(|n| n.has_tag_name((ns, "CostType")))
        {
            let fields = Definition {
                description: has_text(kind, "CostDescription", ns),
                unit: has_text(kind, "CostTypeUnit", ns),
                markup: kind.children().any(|n| n.has_tag_name((ns, "Markup"))),
            };
            observations.push((
                kind.range().start,
                types.define(kind.attribute("Key"), fields),
            ));
        }
        for item in super::items(bill, ns) {
            for n in item
                .children()
                .filter(|n| n.has_tag_name((ns, "CostApproach")))
            {
                observations.push((n.range().start, types.reference(n.attribute("Key"))));
            }
        }
    }
    observations
}
