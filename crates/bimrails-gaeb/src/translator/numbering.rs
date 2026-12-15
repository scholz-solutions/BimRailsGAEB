use super::{
    Node,
    award::{child, framework_item, text, token},
};
use crate::{
    Profile,
    rules::numbering::{CategoryNumbers, Depth, Level, Mask, Part, Sequence},
};

pub(super) fn level(node: Node<'_, '_>) -> Option<Level> {
    Some(Level {
        part: match text(node, "Type")?.as_str() {
            "Lot" => Part::Lot,
            "BoQLevel" => Part::Category,
            "Item" => Part::Item,
            "Index" => Part::Index,
            _ => return None,
        },
        width: text(node, "Length")?.trim().parse().ok()?,
        numeric: text(node, "Num").as_deref() == Some("Yes"),
        right_aligned: text(node, "Alignment").as_deref() == Some("right"),
    })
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
    let mut pending = vec![(bill, 0, bill.range().start)];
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
                    .map(|n| (n, depth + 1, body.range().start)),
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
                continue;
            }
            let level = &mask.levels[depth - 1];
            let number = parent.attribute("RNoPart").map(token);
            path.truncate(depth - 1);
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
        .filter(|n| n.has_tag_name((ns, profile.family)))
        .flat_map(|family| family.children().filter(|n| n.has_tag_name((ns, "BoQ"))))
        .filter_map(|bill| {
            // X31 tgBoQQD declares BoQBkdn directly on the bill.
            let info = if profile.family == "QtyDeterm" {
                bill
            } else {
                child(bill, "BoQInfo")?
            };
            let levels = info
                .children()
                .filter(|n| n.has_tag_name((ns, "BoQBkdn")))
                .map(level)
                .collect::<Option<Vec<_>>>()?;
            if levels.is_empty() {
                return None;
            }
            let mut mask = Mask {
                offset: info.range().start,
                categories: Vec::new(),
                positions: Vec::new(),
                depths: Vec::new(),
                levels,
            };
            numbers(bill, ns, &mut mask);
            Some(mask)
        })
        .collect()
}
