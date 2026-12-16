//! Collects observations on bill layout, item references and contract details.
//! The rules that judge them live in `crate::rules::structure`.

use super::{
    Node,
    award::markup,
    fields::{child, text},
};
use crate::{
    Profile,
    rules::structure::{Contract, HoldOut, Observation, PHASES, Scope, Structure},
};
use std::collections::{HashMap, HashSet};

fn role(item: Option<Node<'_, '_>>) -> HoldOut {
    let kind = item
        .filter(|n| n.tag_name().name() == "Item")
        .and_then(|n| text(n, "HoldOutType"));
    match kind.as_deref() {
        Some("BaseUseItem") => HoldOut::Base,
        Some("ExtUseItem") => HoldOut::Extension,
        _ => HoldOut::Other,
    }
}

fn reference(node: Node<'_, '_>, target: Option<Node<'_, '_>>) -> Observation {
    let before = target.filter(|n| n.range().start < node.range().start);
    match node.tag_name().name() {
        "RefBaseItem" => {
            let item = node.parent_element();
            // QU derives from xs:normalizedString, not xs:token.
            let unit = |n| text(n, "QU").map(|v| v.replace(['\n', '\r', '\t'], " "));
            Observation::HoldOut {
                source: role(item),
                target: role(target),
                same_unit: item.and_then(unit) == target.and_then(unit),
            }
        }
        "RefPerfNo" => Observation::Performance {
            preceding: before.is_some_and(|n| n.tag_name().name() == "PerfDescr"),
        },
        "RefRNo" => Observation::Repetition {
            preceding_base: before.is_some_and(|n| {
                n.tag_name().name() == "Item"
                    && child(n, "RefRNo").is_none()
                    && text(n, "RefDescr").as_deref() == Some("Ref")
            }),
            same_unit: node.parent_element().and_then(|n| text(n, "QU"))
                == target.and_then(|n| text(n, "QU")),
            // The numbers refer to the base; unchanged ones are omitted (§4.4.4).
            added_sub: target.is_some_and(|base| {
                let base = sub_number_set(base);
                node.parent_element()
                    .is_some_and(|item| sub_number_set(item).iter().any(|n| !base.contains(n)))
            }),
        },
        _ => Observation::Markup {
            is_item: target.is_some_and(|n| n.tag_name().name() == "Item"),
        },
    }
}

fn sub_number_set(item: Node<'_, '_>) -> HashSet<u32> {
    item.children()
        .filter(|n| n.tag_name().name() == "SubDescr")
        .filter_map(|n| number(n, "SubDNo"))
        .collect()
}

fn number<T: std::str::FromStr>(node: Node<'_, '_>, name: &str) -> Option<T> {
    text(node, name)?.trim().parse().ok()
}

fn surcharge(node: Node<'_, '_>) -> (usize, Observation) {
    let previous = node
        .prev_sibling_element()
        .filter(|n| n.tag_name() == node.tag_name())
        .map(markup);
    let facts = Observation::Surcharge {
        kind: markup(node),
        previous,
        has_list: child(node, "MarkupSubQty").is_some(),
    };
    (node.range().start, facts)
}

fn lot_links(bill: Node<'_, '_>, ns: &str, layout: &mut Structure) {
    let wages = bill
        .parent_element()
        .and_then(|award| child(award, "WgChange"));
    if child(bill, "LotGrp").is_none() && wages.is_none() {
        return;
    }
    let lots = super::award::has_lots(bill)
        .then(|| child(bill, "BoQBody"))
        .flatten();
    let ids: HashSet<_> = lots
        .into_iter()
        .flat_map(|b| b.children())
        .filter(|n| n.has_tag_name((ns, "BoQCtgy")))
        .filter_map(|n| n.attribute("ID").map(super::fields::token))
        .collect();
    let groups = bill.children().filter(|n| n.has_tag_name((ns, "LotGrp")));
    for scope in groups.chain(wages) {
        if ids.is_empty() && scope.has_tag_name((ns, "LotGrp")) {
            layout
                .observations
                .push((scope.range().start, Observation::LotGroupWithoutLots));
        }
        for link in scope
            .children()
            .filter(|n| n.has_tag_name((ns, "RefLotNo")))
        {
            if !link
                .attribute("IDRef")
                .is_some_and(|id| ids.contains(super::fields::token(id)))
            {
                layout
                    .observations
                    .push((link.range().start, Observation::InvalidLotReference));
            }
        }
    }
}

fn missing_label(component: Node<'_, '_>, ns: &str, labels: [bool; 6]) -> bool {
    let name = component.tag_name().name();
    super::COMPONENTS
        .iter()
        .position(|&s| s == name)
        .and_then(|i| labels.get(i))
        .is_some_and(|&present| !present)
        && component
            .parent_element()
            .is_some_and(|p| p.has_tag_name((ns, "Item")) || p.has_tag_name((ns, "SubDescr")))
}

fn sub_numbers(item: Node<'_, '_>, ns: &str, layout: &mut Structure) {
    let mut parts = item
        .children()
        .filter(|n| n.has_tag_name((ns, "SubDescr")))
        .peekable();
    // §4.4.4: a repetition omits unchanged subdescriptions but keeps their numbers.
    if parts.peek().is_none() || child(item, "RefRNo").is_some() {
        return;
    }
    for (index, part) in parts.enumerate() {
        if let Some(node) = child(part, "SubDNo")
            && let Some(actual) = super::scalar(node).and_then(|v| v.trim().parse().ok())
        {
            layout.observations.push((
                node.range().start,
                Observation::SubNumber {
                    ordinal: index.saturating_add(1),
                    actual,
                },
            ));
        }
    }
}

fn bill_observations(bill: Node<'_, '_>, ns: &str) -> Vec<(usize, Observation)> {
    let mut layout = Structure::default();
    let mut references = vec![];
    let info = child(bill, "BoQInfo");
    let declared = info.and_then(|n| number(n, "NoUPComps"));
    let labels = info.map_or([false; 6], super::award::component_labels);
    let mut requested = false;
    for node in bill
        .descendants()
        .filter(|n| n.tag_name().namespace() == Some(ns))
    {
        let offset = node.range().start;
        match node.tag_name().name() {
            "Item" => sub_numbers(node, ns, &mut layout),
            "Provis" => match super::scalar(node).as_deref() {
                Some("WithTotal") => layout.provisional(offset, true),
                Some("WithoutTotal") => layout.provisional(offset, false),
                _ => {}
            },
            "BoQCtgy" => {
                let actual = node
                    .ancestors()
                    .filter(|n| n.has_tag_name((ns, "BoQCtgy")))
                    .count();
                if child(node, "ALNBGroupNo").is_some() || child(node, "ALNBSerNo").is_some() {
                    layout.alternative(
                        offset,
                        Scope::Category(actual),
                        number(node, "ALNBGroupNo"),
                        number(node, "ALNBSerNo"),
                    );
                }
            }
            "ALNGroupNo" | "ALNSerNo" => {
                if let Some(item) = node.parent_element()
                    && let Some(parent) = item.parent_element()
                    && (node.tag_name().name() == "ALNGroupNo"
                        || child(item, "ALNGroupNo").is_none())
                {
                    layout.alternative(
                        item.range().start,
                        Scope::Position(parent.range().start),
                        number(item, "ALNGroupNo"),
                        number(item, "ALNSerNo"),
                    );
                }
            }
            tag if tag.starts_with("UPComp") && missing_label(node, ns, labels) => {
                layout.observations.push((
                    offset,
                    Observation::MissingComponentLabel {
                        declared: declared.is_some(),
                    },
                ));
            }
            "UPBkdn" => requested |= super::scalar(node).as_deref() == Some("Yes"),
            "MarkupItem" => layout.observations.push(surcharge(node)),
            "PerfDescr" => layout.description(offset, number(node, "PerfNo")),
            "RefItem" | "RefRNo" | "RefPerfNo" | "RefBaseItem" => references.push(node),
            _ => {}
        }
    }
    if let Some(info) = info {
        layout.observations.push((
            info.range().start,
            Observation::Components {
                declared,
                labels: labels.into_iter().filter(|&set| set).count(),
                requested,
            },
        ));
    }
    resolve(bill, ns, references, &mut layout.observations);
    lot_links(bill, ns, &mut layout);
    layout.complete()
}

fn resolve(
    bill: Node<'_, '_>,
    ns: &str,
    references: Vec<Node<'_, '_>>,
    out: &mut Vec<(usize, Observation)>,
) {
    if !references.is_empty() {
        let ids: HashMap<_, _> = bill
            .descendants()
            .filter(|n| n.tag_name().namespace() == Some(ns))
            .filter_map(|n| Some((n.attribute("ID")?.trim(), n)))
            .collect();
        for node in references {
            let target = node
                .attribute("IDRef")
                .and_then(|id| ids.get(id.trim()))
                .copied();
            out.push((node.range().start, reference(node, target)));
        }
    }
}

fn labels(info: Node<'_, '_>, out: &mut Vec<(usize, Observation)>) {
    let ns = info.tag_name().namespace().unwrap_or_default();
    for level in info.children().filter(|n| n.has_tag_name((ns, "BoQBkdn"))) {
        if let Some(label) = child(level, "LblBoQBkdn")
            && let Some(part) = super::numbering::level(level)
        {
            out.push((label.range().start, Observation::BreakdownLabel(part.part)));
        }
    }
}

// GAEB 3.2–3.4 X86 restricts tgAwardInfo: it can carry MaintInfo
// and MastAgrInfo but cannot declare SpecialType.
fn declares_type(profile: Profile) -> bool {
    profile
        .version
        .edition(profile.phase.as_str(), None)
        .and_then(|e| e.root.at("Award/AwardInfo/SpecialType"))
        .is_some()
}

fn contract_details(info: Node<'_, '_>, profile: Profile, out: &mut Vec<(usize, Observation)>) {
    let contract = match text(info, "SpecialType").as_deref() {
        Some("Maint") => Contract::Maintenance,
        Some("MastAgree") => Contract::Framework,
        Some("MastMaintAgree") => Contract::Combined,
        None if (child(info, "MaintInfo").is_some() || child(info, "MastAgrInfo").is_some())
            && declares_type(profile) =>
        {
            Contract::Unspecified
        }
        _ => return,
    };
    for node in info
        .children()
        .filter(|n| n.tag_name().namespace() == info.tag_name().namespace())
    {
        let detail = match node.tag_name().name() {
            "MaintInfo" => Observation::Maintenance(contract),
            "MastAgrInfo" => Observation::Framework(contract),
            _ => continue,
        };
        out.push((node.range().start, detail));
    }
}

pub(super) fn observe(root: Node<'_, '_>, profile: Profile) -> Vec<(usize, Observation)> {
    let ns = profile.namespace;
    let mut out = vec![];
    for info in root
        .children()
        .filter(|n| n.has_tag_name((ns, "Award")))
        .flat_map(|a| a.children().filter(|n| n.has_tag_name((ns, "AwardInfo"))))
    {
        contract_details(info, profile, &mut out);
    }
    let bills = root
        .children()
        .filter(|n| n.has_tag_name((ns, profile.family.as_str())))
        .flat_map(|a| a.children().filter(|n| n.has_tag_name((ns, "BoQ"))));
    for bill in bills {
        if profile.family != crate::Family::Award {
            let links = bill
                .descendants()
                .filter(|n| n.has_tag_name((ns, "RefBaseItem")))
                .collect();
            resolve(bill, ns, links, &mut out);
            continue;
        }
        if let Some(info) = child(bill, "BoQInfo") {
            labels(info, &mut out);
        }
        let start = out.len();
        if profile.phase == "84" {
            // An X84 carries lot groups, and in 3.1 the price components too.
            out.extend(bill_observations(bill, ns).into_iter().filter(|(_, v)| {
                matches!(
                    v,
                    Observation::Components { .. } | Observation::InvalidLotReference
                )
            }));
        }
        // The general 3.1 Award schema permits markup types even in X84.
        if profile.phase == "84" && profile.version.translator().bill.bid.general_markup {
            out.extend(
                bill.descendants()
                    .filter(|n| n.has_tag_name((ns, "MarkupItem")))
                    .map(surcharge),
            );
        } else if PHASES.contains(&profile.phase.as_str()) {
            out.extend(bill_observations(bill, ns));
        }
        if crate::rules::ORDINARY_BILLS.contains(&profile.phase.as_str()) {
            super::award::totals::observe(bill, ns, &mut out);
            if out
                .iter()
                .skip(start)
                .any(|(_, v)| matches!(v, Observation::Surcharge { .. }))
            {
                super::award::totals::surcharge_rates(bill, ns, &mut out);
            }
        }
    }
    out
}
