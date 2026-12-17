//! Rules on the OZ breakdown mask and on the category and position numbers it governs.
//! `check` reads the mask a bill declares in `BoQBkdn` and walks its categories and
//! positions against it. `Sequence` encodes each OZ as a fixed-width key to find
//! duplicates and descending order (GAEB 3.1 §2.7.3.4, 3.2–3.4 §4.3.4).
use super::{Findings, Rule, generated};
use crate::{
    Profile,
    bill::{Alignment, Level, Part, entry::token, section::bills},
    generated::central::{self, BoQBodyMember, ItemlistMember, MastAgrItemsMember},
    model::Origin,
};
use std::collections::HashSet;

static MASK_RULES: &[Rule<Vec<Level>>] = &[
    Rule {
        meta: &generated::OZ_WIDTH,
        violated: |m| m.iter().map(|l| usize::from(l.width)).sum::<usize>() > 14,
    },
    Rule {
        meta: &generated::OZ_DEPTH_FIVE,
        violated: |m| {
            m.iter()
                .filter(|l| matches!(l.part, Part::Lot | Part::Category))
                .count()
                > 5
        },
    },
    Rule {
        meta: &generated::OZ_LOT,
        violated: |m| m.iter().skip(1).any(|l| l.part == Part::Lot),
    },
    Rule {
        meta: &generated::OZ_ITEM,
        violated: |m| {
            let mut tail = m
                .iter()
                .skip_while(|l| matches!(l.part, Part::Lot | Part::Category));
            !tail.next().is_some_and(|l| l.part == Part::Item)
                || tail.any(|l| l.part != Part::Index)
        },
    },
    Rule {
        meta: &generated::OZ_INDEX,
        violated: |m| {
            m.iter()
                .enumerate()
                .any(|(i, l)| l.part == Part::Index && (l.width != 1 || i + 1 != m.len()))
        },
    },
    Rule {
        meta: &generated::OZ_INDEX_NUMERIC,
        violated: |m| m.iter().any(|l| l.part == Part::Index && l.numeric),
    },
    Rule {
        meta: &generated::OZ_INDEX_ALIGNMENT,
        violated: |m| {
            m.iter()
                .any(|l| l.part == Part::Index && l.alignment == Some(Alignment::Right))
        },
    },
];

/// The number of a category with the breakdown level it belongs to.
struct Category<'a> {
    number: &'a str,
    // None below the declared levels, where only uniqueness applies.
    level: Option<&'a Level>,
    duplicate: bool,
}

impl Category<'_> {
    const RULES: [Rule<Self>; 6] = [
        Rule {
            meta: &generated::OZ_CATEGORY_WIDTH,
            violated: |c| {
                c.level
                    .is_some_and(|l| c.number.chars().count() > usize::from(l.width))
            },
        },
        Rule {
            meta: &generated::OZ_CATEGORY_DIGITS,
            violated: |c| c.numeric() && !c.number.bytes().all(|b| b.is_ascii_digit()),
        },
        Rule {
            meta: &generated::OZ_CATEGORY_CHARACTERS,
            violated: |c| {
                c.level.is_some()
                    && (!allowed(c.number) || c.number.bytes().all(|b| matches!(b, b' ' | b'_')))
            },
        },
        Rule {
            meta: &generated::OZ_CATEGORY_ZERO,
            violated: |c| {
                c.level.is_some()
                    && !c.numeric()
                    && c.number.contains('0')
                    && c.number.bytes().all(|b| matches!(b, b' ' | b'_' | b'0'))
            },
        },
        Rule {
            meta: &generated::OZ_CATEGORY_DUPLICATE,
            violated: |c| c.duplicate,
        },
        Rule {
            meta: &generated::OZ_LEADING_ZERO,
            violated: |c| c.numeric() && c.number.len() > 1 && c.number.starts_with('0'),
        },
    ];

    fn numeric(&self) -> bool {
        self.level.is_some_and(|l| l.numeric)
    }
}

#[derive(Default)]
struct CategoryNumbers {
    declared: HashSet<(usize, Key)>,
    undeclared: HashSet<(usize, String)>,
}

impl CategoryNumbers {
    fn observe<'a>(&mut self, parent: usize, level: &'a Level, number: &'a str) -> Category<'a> {
        let mut key = [b' '; 14];
        let duplicate =
            level.encode(&mut key, Some(number)).is_some() && !self.declared.insert((parent, key));
        Category {
            number,
            level: Some(level),
            duplicate,
        }
    }

    /// A category below the declared levels. The OZ is unique in every bill
    /// (glossary of 3.2–3.4), so its number is compared as written.
    fn observe_undeclared<'a>(&mut self, parent: usize, number: &'a str) -> Category<'a> {
        let duplicate = !self.undeclared.insert((parent, number.trim().to_owned()));
        Category {
            number,
            level: None,
            duplicate,
        }
    }
}

fn allowed(number: &str) -> bool {
    number
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b' ' | b'_'))
}

type Key = [u8; 14];

impl Level {
    fn accepts(&self, part: &str) -> bool {
        !part.is_empty()
            && if self.numeric {
                part.bytes().all(|b| b.is_ascii_digit())
            } else {
                allowed(part)
            }
    }

    // tgBoQBkdn/Num and Alignment: only numeric parts ignore leading zeros.
    fn encode<'a>(&self, dest: &'a mut [u8], part: Option<&str>) -> Option<&'a mut [u8]> {
        let (field, rest) = dest.split_at_mut_checked(usize::from(self.width))?;
        if let Some(part) = part {
            let padding = field.len().checked_sub(part.len())?;
            if !self.accepts(part) {
                return None;
            }
            if self.numeric {
                field.get_mut(..padding)?.fill(b'0');
            }
            let start = if self.numeric || self.alignment == Some(Alignment::Right) {
                padding
            } else {
                0
            };
            field
                .get_mut(start..start.checked_add(part.len())?)?
                .copy_from_slice(part.as_bytes());
        }
        Some(rest)
    }
}

pub(crate) struct Sequence<'a> {
    hierarchy: &'a [Level],
    item: &'a Level,
    index: Option<&'a Level>,
    previous: Option<Key>,
    seen: HashSet<Key>,
}

impl<'a> Sequence<'a> {
    pub(crate) fn new(levels: &'a [Level]) -> Option<Self> {
        let pos = levels.iter().position(|l| l.part == Part::Item)?;
        let (hierarchy, tail) = levels.split_at(pos);
        let (item, suffix) = tail.split_first()?;
        if hierarchy.len() > 5 || suffix.iter().any(|l| l.part != Part::Index) {
            return None;
        }
        Some(Self {
            hierarchy,
            item,
            index: suffix.first(),
            previous: None,
            seen: HashSet::new(),
        })
    }

    // GAEB 3.1 §2.7.3.4, 3.2–3.4 §4.3.4: lower levels may be unoccupied.
    // The OZ alphabet has the same ordering as ASCII.
    pub(crate) fn key(&self, path: &[&str], number: &str, index: Option<&str>) -> Option<Key> {
        let mut key = [b' '; 14];
        let mut rest = &mut key[..];
        for (i, level) in self.hierarchy.iter().enumerate() {
            rest = level.encode(rest, path.get(i).copied())?;
        }
        rest = self.item.encode(rest, Some(number))?;
        if let Some(index) = index {
            *rest.first_mut()? = *index.as_bytes().first()?;
        }
        Some(key)
    }

    // Judge the number of one position against the mask and the positions before it.
    fn check(
        &mut self,
        at: Origin,
        path: &[&str],
        number: &str,
        index: Option<&str>,
        out: &mut Findings,
    ) {
        let at = at.start();
        if number.chars().count() > usize::from(self.item.width) {
            out.report(at, &generated::OZ_POSITION_WIDTH);
        }
        if !self.item.accepts(number) {
            out.report(at, &generated::OZ_POSITION_CHARACTERS);
        }
        if index.is_some_and(|s| s.len() != 1 || self.index.is_none_or(|level| !level.accepts(s))) {
            out.report(at, &generated::OZ_POSITION_INDEX);
            return;
        }
        let Some(key) = self.key(path, number, index) else {
            return;
        };
        if !self.seen.insert(key) {
            out.report(at, &generated::OZ_DUPLICATE);
        }
        if self.previous.replace(key).is_some_and(|prev| key < prev) {
            out.report(at, &generated::OZ_ORDER);
        }
    }
}

/// The breakdown level a `BoQBkdn` declares, if its type and length can be read.
pub(crate) fn level(node: &central::BoQBkdn) -> Option<Level> {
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

// X31 and X80–X89B tgBoQBkdn. A malformed declaration is no level of a mask,
// while `check` still judges what `level` can read of it.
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

/// The mask of a bill, unless a level is malformed or the mask breaks a rule.
pub(crate) fn breakdown(
    declared_levels: &[central::BoQBkdn],
    profile: Profile,
) -> Option<Vec<Level>> {
    let levels: Vec<_> = declared_levels
        .iter()
        .map(declared)
        .collect::<Option<_>>()?;
    let context = profile.rules();
    (!MASK_RULES.iter().any(|rule| rule.rejects(context, &levels))).then_some(levels)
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

// The findings on depths, categories and positions, each kind kept apart.
struct Numbers {
    depths: Findings,
    categories: Findings,
    positions: Findings,
}

fn numbers(bill: &central::BoQ, levels: &[Level], out: &mut Numbers) {
    let mut pending = vec![Pending {
        body: bill.boq_body.as_deref(),
        depth: 0,
        scope: bill.at.start(),
        at: bill.at,
        number: None,
    }];
    let limit = levels
        .iter()
        .take_while(|l| matches!(l.part, Part::Lot | Part::Category))
        .count();
    let mut groups = CategoryNumbers::default();
    let mut path = Vec::new();
    let mut sequence = Sequence::new(levels);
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
            let at = at.start();
            if depth > limit {
                out.depths.report(at, &generated::OZ_DEPTH_DECLARED);
                if let Some(number) = number {
                    let category = groups.observe_undeclared(scope, number);
                    out.categories.check(&Category::RULES, at, &category);
                }
                continue;
            }
            let index = depth.saturating_sub(1);
            let Some(level) = levels.get(index) else {
                continue;
            };
            let number = number.map(token);
            path.truncate(index);
            path.push(number.unwrap_or_default());
            if let Some(number) = number {
                let category = groups.observe(scope, level, number);
                out.categories.check(&Category::RULES, at, &category);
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
                    let index = index.map(token);
                    sequence.check(at, &path, token(number), index, &mut out.positions);
                }
            }
        }
    }
}

/// The levels the first bill of a document declares, as far as they can be read.
pub(crate) fn levels(root: &central::Root, profile: Profile) -> Option<Vec<Level>> {
    bills(root, profile.family)
        .into_iter()
        .find_map(|bill| mask(bill, profile).map(|(_, levels)| levels))
}

// The mask of a bill and where it is declared.
fn mask(bill: &central::BoQ, profile: Profile) -> Option<(Origin, Vec<Level>)> {
    // X31 tgBoQQD declares BoQBkdn directly on the bill.
    let (at, declared) = if profile.family == crate::Family::QtyDeterm {
        (bill.at, &bill.boq_bkdn)
    } else {
        let info = bill.boq_info.as_deref()?;
        (info.at, &info.boq_bkdn)
    };
    let levels = declared.iter().map(level).collect::<Option<Vec<_>>>()?;
    (!levels.is_empty()).then_some((at, levels))
}

pub(super) fn check(root: &central::Root, profile: Profile, out: &mut Findings) {
    // The findings keep the order of one pass per kind over all bills.
    let mut found = Numbers {
        depths: out.fresh(),
        categories: out.fresh(),
        positions: out.fresh(),
    };
    for bill in bills(root, profile.family) {
        if let Some((at, levels)) = mask(bill, profile) {
            out.check(MASK_RULES, at.start(), &levels);
            numbers(bill, &levels, &mut found);
        }
    }
    out.append(found.depths);
    out.append(found.categories);
    out.append(found.positions);
}
