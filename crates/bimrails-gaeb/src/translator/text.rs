//! Collects observations on text complements and style attributes in descriptions.

use crate::{
    At, Profile,
    generated::central::{self, Element},
    model::walk,
    rules::text::Observation,
};
use std::collections::HashSet;

pub(super) use crate::rules::text::label;

type Observations = Vec<(At, Observation)>;

fn section(
    name: &'static str,
    body: Element<'_>,
    full: Option<&central::CompleteText>,
    standalone: bool,
    labels: &mut HashSet<(bool, String)>,
    out: &mut Observations,
) {
    let short = name == "OutlTxt";
    let (mut owner, mut bidder) = (false, false);
    let mut issues = vec![];
    walk(name, body, &mut |trail| {
        let Some((_, Element::TextComplement(entry))) = trail.last() else {
            return;
        };
        let at = At::of(entry.at);
        let kind = entry.kind.as_deref();
        owner |= kind == Some("Owner");
        bidder |= kind == Some("Bidder");
        if short && kind == Some("Bidder") {
            issues.push((at, Observation::BidderInOutline));
        }
        if let Some(id) = &entry.mark_lbl {
            let (negative, digits) = label(id.lexical());
            if !labels.insert((negative, digits.to_owned())) {
                issues.push((at, Observation::Duplicate));
            }
        }
    });
    let marker = |value: Option<&String>| value.map(String::as_str) == Some("Yes");
    let tsa = marker(full.and_then(|f| f.compl_tsa.as_ref()));
    let tsb = marker(full.and_then(|f| f.compl_tsb.as_ref()));
    let at = At::of(body.at());
    if short && (owner || bidder) {
        let flag = if full.is_some() {
            Observation::Outline {
                owner: tsa,
                bidder: tsb,
            }
        } else {
            Observation::Standalone(standalone)
        };
        out.push((at, flag));
    } else {
        if owner {
            out.push((at, Observation::Owner(tsa)));
        }
        if bidder {
            out.push((at, Observation::Bidder(tsb)));
        }
    }
    out.extend(issues);
}

fn description(desc: &central::Description, out: &mut Observations) {
    // BVBS AVA X81 repeats MarkLbl across items. Both texts share one Description.
    let mut labels = HashSet::new();
    let full = desc.complete_text.as_deref();
    if let Some(detail) = full.and_then(|n| n.detail_txt.as_deref()) {
        section(
            "DetailTxt",
            Element::BoQText(detail),
            full,
            false,
            &mut labels,
            out,
        );
    }
    let outline = full.map_or(desc.outline_text.as_deref(), |f| f.outline_text.as_deref());
    if let Some(body) = outline.and_then(|n| n.outl_txt.as_deref()) {
        let standalone = outline.and_then(|n| n.outl_tsa.as_deref()) == Some("Yes");
        section(
            "OutlTxt",
            Element::OutlTxt(body),
            full,
            standalone,
            &mut labels,
            out,
        );
    }
}

pub(super) fn observe(root: &central::Root, profile: Profile) -> Observations {
    let mut entries = vec![];
    let family = profile.family.as_str();
    // GAEB 3.2 §10.2, 3.3/3.4 §§10.1–10.3.2: X50 and X51 also describe
    // cost elements (ECBody) outside the BoQ with the same texts.
    let costing = profile.family == crate::Family::ElementalCosting;
    let (name, element) = root.element();
    walk(name, element, &mut |trail| {
        let Some((_, Element::Description(desc))) = trail.last() else {
            return;
        };
        let in_scope = trail.get(1).is_some_and(|(n, _)| *n == family)
            && (costing || trail.get(2).is_some_and(|(n, _)| *n == "BoQ"));
        if in_scope {
            description(desc, &mut entries);
        }
    });
    walk(name, element, &mut |trail| {
        let Some(&(_, node)) = trail.last() else {
            return;
        };
        node.attributes(&mut |key, value| {
            if key == "style"
                && let Observation::Style { unknown, tabs } = crate::rules::text::style(value)
                && (unknown || tabs)
            {
                entries.push((At::of(node.at()), Observation::Style { unknown, tabs }));
            }
        });
    });
    entries
}
