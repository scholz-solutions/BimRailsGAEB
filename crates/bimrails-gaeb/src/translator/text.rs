//! Collects observations on text complements and style attributes in descriptions.

use super::{
    Node,
    fields::{child, text},
};
use crate::{Profile, rules::text::Observation};
use std::collections::HashSet;

pub(super) use crate::rules::text::label;

type Observations = Vec<(usize, Observation)>;

fn section<'a>(
    body: Node<'a, 'a>,
    full: Option<Node<'a, 'a>>,
    ns: &str,
    labels: &mut HashSet<(bool, &'a str)>,
    out: &mut Observations,
) {
    let short = body.has_tag_name((ns, "OutlTxt"));
    let (mut owner, mut bidder) = (false, false);
    let mut issues = vec![];
    for entry in body
        .descendants()
        .filter(|n| n.has_tag_name((ns, "TextComplement")))
    {
        let offset = entry.range().start;
        let kind = entry.attribute("Kind");
        owner |= kind == Some("Owner");
        bidder |= kind == Some("Bidder");
        if short && kind == Some("Bidder") {
            issues.push((offset, Observation::BidderInOutline));
        }
        if entry
            .attribute("MarkLbl")
            .is_some_and(|id| !labels.insert(label(id)))
        {
            issues.push((offset, Observation::Duplicate));
        }
    }
    let marker = |key| full.and_then(|n| text(n, key)).as_deref() == Some("Yes");
    let at = body.range().start;
    if short && (owner || bidder) {
        let flag = if full.is_some() {
            Observation::Outline {
                owner: marker("ComplTSA"),
                bidder: marker("ComplTSB"),
            }
        } else {
            Observation::Standalone(
                body.parent_element()
                    .and_then(|n| text(n, "OutlTSA"))
                    .as_deref()
                    == Some("Yes"),
            )
        };
        out.push((at, flag));
    } else {
        if owner {
            out.push((at, Observation::Owner(marker("ComplTSA"))));
        }
        if bidder {
            out.push((at, Observation::Bidder(marker("ComplTSB"))));
        }
    }
    out.extend(issues);
}

pub(super) fn observe(root: Node<'_, '_>, profile: Profile) -> Observations {
    let mut entries = vec![];
    let ns = profile.namespace;
    for desc in root
        .children()
        .filter(|n| n.has_tag_name((ns, profile.family.as_str())))
        // GAEB 3.2 §10.2, 3.3/3.4 §§10.1–10.3.2: X50 and X51 also describe
        // cost elements (ECBody) outside the BoQ with the same texts.
        .flat_map(|family| {
            if profile.family == crate::Family::ElementalCosting {
                vec![family]
            } else {
                family
                    .children()
                    .filter(|n| n.has_tag_name((ns, "BoQ")))
                    .collect()
            }
        })
        .flat_map(|scope| scope.descendants())
        .filter(|n| n.has_tag_name((ns, "Description")))
    {
        // BVBS AVA X81 repeats MarkLbl across items. Both texts share one Description.
        let mut labels = HashSet::new();
        let full = child(desc, "CompleteText");
        if let Some(detail) = full.and_then(|n| child(n, "DetailTxt")) {
            section(detail, full, ns, &mut labels, &mut entries);
        }
        if let Some(body) =
            child(full.unwrap_or(desc), "OutlineText").and_then(|n| child(n, "OutlTxt"))
        {
            section(body, full, ns, &mut labels, &mut entries);
        }
    }
    for node in root.descendants() {
        if let Some(value) = node.attribute("style")
            && let Observation::Style { unknown, tabs } = crate::rules::text::style(value)
            && (unknown || tabs)
        {
            entries.push((node.range().start, Observation::Style { unknown, tabs }));
        }
    }
    entries
}
