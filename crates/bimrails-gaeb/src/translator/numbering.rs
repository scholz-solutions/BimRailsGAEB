//! Reads `BoQBkdn` OZ masks and observes category and position numbers against them.

use super::{
    Node,
    award::framework_item,
    fields::{child, text, token},
};
use crate::{
    Profile,
    bill::{Alignment, Level, Part},
    rules::numbering::{CategoryNumbers, Depth, MASK_RULES, Mask, Sequence},
};

pub(super) fn level(node: Node<'_, '_>) -> Option<Level> {
    let width_spelling = text(node, "Length")?;
    Some(Level {
        part: match text(node, "Type")?.as_str() {
            "Lot" => Part::Lot,
            "BoQLevel" => Part::Category,
            "Item" => Part::Item,
            "Index" => Part::Index,
            _ => return None,
        },
        width: width_spelling.trim().parse().ok()?,
        width_spelling,
        label: text(node, "LblBoQBkdn"),
        numeric: text(node, "Num").as_deref() == Some("Yes"),
        alignment: match text(node, "Alignment").as_deref() {
            Some("right") => Some(Alignment::Right),
            Some("left") => Some(Alignment::Left),
            _ => None,
        },
    })
}

pub(super) fn declarations<'a>(header: Node<'a, 'a>) -> impl Iterator<Item = Node<'a, 'a>> {
    let ns = header.tag_name().namespace().unwrap_or_default();
    header
        .children()
        .filter(move |n| n.has_tag_name((ns, "BoQBkdn")))
}

// X31 and X80–X89B tgBoQBkdn. Keep malformed declarations out of the bill without
// losing the observations used by the single-document checks.
fn declared(node: Node<'_, '_>) -> Option<Level> {
    let level = level(node)?;
    if !(1..=14).contains(&level.width)
        || !matches!(text(node, "Num")?.as_str(), "Yes" | "No")
        || level
            .label
            .as_ref()
            .is_some_and(|s| !level.part.allows_label() || s.chars().count() > 40)
    {
        return None;
    }
    let names = [
        Some("Type"),
        level.label.as_ref().map(|_| "LblBoQBkdn"),
        Some("Length"),
        Some("Num"),
        level.alignment.as_ref().map(|_| "Alignment"),
    ];
    let fields = node
        .children()
        .filter(|n| n.is_element() && n.tag_name().namespace() == node.tag_name().namespace())
        .map(|n| n.tag_name().name());
    fields.eq(names.into_iter().flatten()).then_some(level)
}

pub(super) fn breakdown(info: Node<'_, '_>, profile: Profile) -> Option<Vec<Level>> {
    let mask = Mask {
        levels: declarations(info).map(declared).collect::<Option<_>>()?,
        ..Mask::default()
    };
    let context = profile.rules();
    (!MASK_RULES.iter().any(|rule| rule.rejects(context, &mask))).then_some(mask.levels)
}

fn numbered<'a>(list: Node<'a, 'a>, ns: &'a str) -> impl Iterator<Item = Node<'a, 'a>> {
    list.children().flat_map(move |node| {
        let item = node.has_tag_name((ns, "Item")) || node.has_tag_name((ns, "MarkupItem"));
        let extra = node.has_tag_name((ns, "MastAgrItems")).then(|| {
            node.children().filter(move |n| {
                n.tag_name().namespace() == Some(ns)
                    && framework_item(n.tag_name().name()).is_some()
            })
        });
        item.then_some(node)
            .into_iter()
            .chain(extra.into_iter().flatten())
    })
}

fn numbers(bill: Node<'_, '_>, ns: &str, mask: &mut Mask) {
    let mut pending = vec![(bill, 0usize, bill.range().start)];
    let limit = mask
        .levels
        .iter()
        .take_while(|l| matches!(l.part, Part::Lot | Part::Category))
        .count();
    let mut groups = CategoryNumbers::default();
    let mut path = Vec::new();
    let mut sequence = Sequence::new(&mask.levels);
    while let Some((parent, depth, scope)) = pending.pop() {
        let body = child(parent, "BoQBody");
        if let Some(body) = body {
            pending.extend(
                body.children()
                    .rev()
                    .filter(|n| n.has_tag_name((ns, "BoQCtgy")))
                    .map(|n| (n, depth.saturating_add(1), body.range().start)),
            );
        }
        if depth != 0 {
            mask.depths.push((
                parent.range().start,
                Depth {
                    actual: depth,
                    limit,
                },
            ));
            if depth > limit {
                if let Some(number) = parent.attribute("RNoPart") {
                    mask.categories.push(groups.observe_undeclared(
                        scope,
                        parent.range().start,
                        number,
                    ));
                }
                continue;
            }
            let index = depth.saturating_sub(1);
            let Some(level) = mask.levels.get(index) else {
                continue;
            };
            let number = parent.attribute("RNoPart").map(token);
            path.truncate(index);
            path.push(number.unwrap_or_default());
            if let Some(number) = number {
                mask.categories
                    .push(groups.observe(scope, level, parent.range().start, number));
            }
        }
        let Some(body) = body else {
            continue;
        };
        if let Some(sequence) = sequence.as_mut()
            && let Some(list) = child(body, "Itemlist")
        {
            for node in numbered(list, ns) {
                if let Some(number) = node.attribute("RNoPart") {
                    mask.positions.push(sequence.observe(
                        node.range().start,
                        &path,
                        token(number),
                        node.attribute("RNoIndex").map(token),
                    ));
                }
            }
        }
    }
}

pub(super) fn masks(root: Node<'_, '_>, profile: Profile) -> Vec<Mask> {
    let ns = profile.namespace;
    root.children()
        .filter(|n| n.has_tag_name((ns, profile.family.as_str())))
        .flat_map(|family| family.children().filter(|n| n.has_tag_name((ns, "BoQ"))))
        .filter_map(|bill| {
            // X31 tgBoQQD declares BoQBkdn directly on the bill.
            let info = if profile.family == crate::Family::QtyDeterm {
                bill
            } else {
                child(bill, "BoQInfo")?
            };
            let levels = declarations(info).map(level).collect::<Option<Vec<_>>>()?;
            if levels.is_empty() {
                return None;
            }
            let mut mask = Mask {
                offset: info.range().start,
                levels,
                ..Mask::default()
            };
            numbers(bill, ns, &mut mask);
            Some(mask)
        })
        .collect()
}
