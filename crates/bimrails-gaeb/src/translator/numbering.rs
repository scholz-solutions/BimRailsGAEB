//! Reads `BoQBkdn` OZ masks and observes category and position numbers against them.

use super::fields::token;
use crate::{
    Profile,
    bill::{Alignment, Level, Part},
    generated::central::{self, BoQBodyMember, Element, ItemlistMember, MastAgrItemsMember},
    model::Origin,
    rules::numbering::{CategoryNumbers, Depth, MASK_RULES, Mask, Sequence},
};

pub(super) fn level(node: &central::BoQBkdn) -> Option<Level> {
    let width_spelling = node.length.as_ref()?.lexical().to_owned();
    Some(Level {
        part: match node.type_.as_deref()? {
            "Lot" => Part::Lot,
            "BoQLevel" => Part::Category,
            "Item" => Part::Item,
            "Index" => Part::Index,
            _ => return None,
        },
        width: width_spelling.trim().parse().ok()?,
        width_spelling,
        label: node.lbl_boq_bkdn.clone(),
        numeric: node.num.as_deref() == Some("Yes"),
        alignment: match node.alignment.as_deref() {
            Some("right") => Some(Alignment::Right),
            Some("left") => Some(Alignment::Left),
            _ => None,
        },
    })
}

// X31 and X80–X89B tgBoQBkdn. Keep malformed declarations out of the bill without
// losing the observations used by the single-document checks.
fn declared(node: &central::BoQBkdn) -> Option<Level> {
    let level = level(node)?;
    if node.kept.is_some()
        || !(1..=14).contains(&level.width)
        || !matches!(node.num.as_deref()?, "Yes" | "No")
        || level
            .label
            .as_ref()
            .is_some_and(|s| !level.part.allows_label() || s.chars().count() > 40)
    {
        return None;
    }
    Some(level)
}

pub(super) fn breakdown(
    declared_levels: &[central::BoQBkdn],
    profile: Profile,
) -> Option<Vec<Level>> {
    let mask = Mask {
        levels: declared_levels
            .iter()
            .map(declared)
            .collect::<Option<_>>()?,
        ..Mask::default()
    };
    let context = profile.rules();
    (!MASK_RULES.iter().any(|rule| rule.rejects(context, &mask))).then_some(mask.levels)
}

// The numbered positions of an item list: items, markup items and the
// items of framework agreements (X83Z–X86ZE tgMastAgrItems).
fn numbered(list: &central::Itemlist) -> Vec<(Origin, Option<&str>, Option<&str>)> {
    let mut out = Vec::new();
    for member in &list.items {
        match member {
            ItemlistMember::Item(x) => {
                out.push((x.at, x.r_no_part.as_deref(), x.r_no_index.as_deref()));
            }
            ItemlistMember::MarkupItem(x) => {
                out.push((x.at, x.r_no_part.as_deref(), x.r_no_index.as_deref()));
            }
            ItemlistMember::MastAgrItems(group) => {
                for item in &group.items {
                    out.push(match item {
                        MastAgrItemsMember::HourItem(x) => {
                            (x.at, x.r_no_part.as_deref(), x.r_no_index.as_deref())
                        }
                        MastAgrItemsMember::MaterialItem(x) => {
                            (x.at, x.r_no_part.as_deref(), x.r_no_index.as_deref())
                        }
                        MastAgrItemsMember::MarkupItemOWN(x) => {
                            (x.at, x.r_no_part.as_deref(), x.r_no_index.as_deref())
                        }
                        MastAgrItemsMember::MarkupItemCTR(x) => {
                            (x.at, x.r_no_part.as_deref(), x.r_no_index.as_deref())
                        }
                    });
                }
            }
            ItemlistMember::Remark(_) | ItemlistMember::PerfDescr(_) => {}
        }
    }
    out
}

struct Pending<'a> {
    body: Option<&'a central::BoQBody>,
    depth: usize,
    scope: usize,
    at: Origin,
    number: Option<&'a str>,
}

// The categories of a body, last first, to be visited after it.
fn categories(body: &central::BoQBody, depth: usize) -> impl Iterator<Item = Pending<'_>> {
    body.items
        .iter()
        .rev()
        .filter_map(|m| match m {
            BoQBodyMember::BoQCtgy(c) => Some(c),
            _ => None,
        })
        .map(move |c| Pending {
            body: c.boq_body.as_deref(),
            depth: depth.saturating_add(1),
            scope: body.at.start(),
            at: c.at,
            number: c.r_no_part.as_deref(),
        })
}

fn numbers(bill: &central::BoQ, mask: &mut Mask) {
    let mut pending = vec![Pending {
        body: bill.boq_body.as_deref(),
        depth: 0,
        scope: bill.at.start(),
        at: bill.at,
        number: None,
    }];
    let limit = mask
        .levels
        .iter()
        .take_while(|l| matches!(l.part, Part::Lot | Part::Category))
        .count();
    let mut groups = CategoryNumbers::default();
    let mut path = Vec::new();
    let mut sequence = Sequence::new(&mask.levels);
    while let Some(Pending {
        body,
        depth,
        scope,
        at,
        number,
    }) = pending.pop()
    {
        if let Some(body) = body {
            pending.extend(categories(body, depth));
        }
        if depth != 0 {
            mask.depths.push((
                at.start(),
                Depth {
                    actual: depth,
                    limit,
                },
            ));
            if depth > limit {
                if let Some(number) = number {
                    mask.categories
                        .push(groups.observe_undeclared(scope, at.start(), number));
                }
                continue;
            }
            let index = depth.saturating_sub(1);
            let Some(level) = mask.levels.get(index) else {
                continue;
            };
            let number = number.map(token);
            path.truncate(index);
            path.push(number.unwrap_or_default());
            if let Some(number) = number {
                mask.categories
                    .push(groups.observe(scope, level, at.start(), number));
            }
        }
        let Some(body) = body else {
            continue;
        };
        if let Some(sequence) = sequence.as_mut()
            && let Some(list) = body.itemlist.as_deref()
        {
            for (at, number, index) in numbered(list) {
                if let Some(number) = number {
                    mask.positions.push(sequence.observe(
                        at.start(),
                        &path,
                        token(number),
                        index.map(token),
                    ));
                }
            }
        }
    }
}

pub(super) fn masks(root: &central::Root, profile: Profile) -> Vec<Mask> {
    let family = profile.family.as_str();
    let mut out = Vec::new();
    let (name, element) = root.element();
    crate::model::walk(name, element, &mut |trail| {
        let [_, (owner, _), (_, Element::BoQ(bill))] = trail else {
            return;
        };
        if *owner != family {
            return;
        }
        // X31 tgBoQQD declares BoQBkdn directly on the bill.
        let (at, declared) = if profile.family == crate::Family::QtyDeterm {
            (bill.at, &bill.boq_bkdn)
        } else {
            let Some(info) = bill.boq_info.as_deref() else {
                return;
            };
            (info.at, &info.boq_bkdn)
        };
        let Some(levels) = declared.iter().map(level).collect::<Option<Vec<_>>>() else {
            return;
        };
        if levels.is_empty() {
            return;
        }
        let mut mask = Mask {
            offset: at.start(),
            levels,
            ..Mask::default()
        };
        numbers(bill, &mut mask);
        out.push(mask);
    });
    out
}
