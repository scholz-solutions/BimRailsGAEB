//! Rules on the OZ breakdown mask and on the category and position numbers it governs.
//! `Sequence` encodes each OZ as a fixed-width key to find duplicates and descending order
//! (GAEB 3.1 §2.7.3.4, 3.2–3.4 §4.3.4).
use super::{Rule, generated};
use crate::bill::{Alignment, Level, Part};
use std::collections::HashSet;

#[derive(Debug, Default)]
pub(crate) struct Mask {
    pub offset: usize,
    pub levels: Vec<Level>,
    pub depths: Vec<(usize, Depth)>,
    pub categories: Vec<Category>,
    pub positions: Vec<PositionFacts>,
}

#[derive(Debug)]
pub(crate) struct Depth {
    pub actual: usize,
    pub limit: usize,
}

pub(crate) static DEPTH_RULES: &[Rule<Depth>] = &[Rule {
    meta: &generated::OZ_DEPTH_DECLARED,
    violated: |d| d.actual > d.limit,
}];

pub(crate) static MASK_RULES: &[Rule<Mask>] = &[
    Rule {
        meta: &generated::OZ_WIDTH,
        violated: |m| m.levels.iter().map(|l| usize::from(l.width)).sum::<usize>() > 14,
    },
    Rule {
        meta: &generated::OZ_DEPTH_FIVE,
        violated: |m| {
            m.levels
                .iter()
                .filter(|l| matches!(l.part, Part::Lot | Part::Category))
                .count()
                > 5
        },
    },
    Rule {
        meta: &generated::OZ_LOT,
        violated: |m| m.levels.iter().skip(1).any(|l| l.part == Part::Lot),
    },
    Rule {
        meta: &generated::OZ_ITEM,
        violated: |m| {
            let mut tail = m
                .levels
                .iter()
                .skip_while(|l| matches!(l.part, Part::Lot | Part::Category));
            !tail.next().is_some_and(|l| l.part == Part::Item)
                || tail.any(|l| l.part != Part::Index)
        },
    },
    Rule {
        meta: &generated::OZ_INDEX,
        violated: |m| {
            m.levels
                .iter()
                .enumerate()
                .any(|(i, l)| l.part == Part::Index && (l.width != 1 || i + 1 != m.levels.len()))
        },
    },
    Rule {
        meta: &generated::OZ_INDEX_NUMERIC,
        violated: |m| m.levels.iter().any(|l| l.part == Part::Index && l.numeric),
    },
    Rule {
        meta: &generated::OZ_INDEX_ALIGNMENT,
        violated: |m| {
            m.levels
                .iter()
                .any(|l| l.part == Part::Index && l.alignment == Some(Alignment::Right))
        },
    },
];

#[derive(Debug)]
pub(crate) struct Category {
    pub offset: usize,
    number: String,
    // The breakdown declares no level this deep; only uniqueness applies.
    undeclared: bool,
    width: u8,
    numeric: bool,
    duplicate: bool,
}

#[derive(Default)]
pub(crate) struct CategoryNumbers {
    declared: HashSet<(usize, Key)>,
    undeclared: HashSet<(usize, String)>,
}

impl CategoryNumbers {
    pub(crate) fn observe(
        &mut self,
        parent: usize,
        level: &Level,
        offset: usize,
        number: &str,
    ) -> Category {
        let mut key = [b' '; 14];
        let duplicate =
            level.encode(&mut key, Some(number)).is_some() && !self.declared.insert((parent, key));
        Category {
            offset,
            number: number.to_owned(),
            undeclared: false,
            width: level.width,
            numeric: level.numeric,
            duplicate,
        }
    }

    /// A category below the declared levels. The OZ is unique in every bill
    /// (glossary of 3.2–3.4), so its number is compared as written.
    pub(crate) fn observe_undeclared(
        &mut self,
        parent: usize,
        offset: usize,
        number: &str,
    ) -> Category {
        let duplicate = !self.undeclared.insert((parent, number.trim().to_owned()));
        Category {
            offset,
            number: number.to_owned(),
            undeclared: true,
            width: 0,
            numeric: false,
            duplicate,
        }
    }
}

pub(crate) static CATEGORY_RULES: &[Rule<Category>] = &[
    Rule {
        meta: &generated::OZ_CATEGORY_WIDTH,
        violated: |c| !c.undeclared && c.number.chars().count() > usize::from(c.width),
    },
    Rule {
        meta: &generated::OZ_CATEGORY_DIGITS,
        violated: |c| !c.undeclared && c.numeric && !c.number.bytes().all(|b| b.is_ascii_digit()),
    },
    Rule {
        meta: &generated::OZ_CATEGORY_CHARACTERS,
        violated: |c| {
            !c.undeclared
                && (!allowed(&c.number) || c.number.bytes().all(|b| matches!(b, b' ' | b'_')))
        },
    },
    Rule {
        meta: &generated::OZ_CATEGORY_ZERO,
        violated: |c| {
            !c.undeclared
                && !c.numeric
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
        violated: |c| c.numeric && c.number.len() > 1 && c.number.starts_with('0'),
    },
];

fn allowed(number: &str) -> bool {
    number
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b' ' | b'_'))
}

#[derive(Debug)]
pub(crate) struct PositionFacts {
    pub offset: usize,
    too_wide: bool,
    invalid_number: bool,
    invalid_index: bool,
    order: Order,
}

#[derive(Debug, Default)]
struct Order {
    duplicate: bool,
    descending: bool,
}

pub(crate) static POSITION_RULES: &[Rule<PositionFacts>] = &[
    Rule {
        meta: &generated::OZ_POSITION_WIDTH,
        violated: |p| p.too_wide,
    },
    Rule {
        meta: &generated::OZ_POSITION_CHARACTERS,
        violated: |p| p.invalid_number,
    },
    Rule {
        meta: &generated::OZ_POSITION_INDEX,
        violated: |p| p.invalid_index,
    },
    Rule {
        meta: &generated::OZ_DUPLICATE,
        violated: |p| p.order.duplicate,
    },
    Rule {
        meta: &generated::OZ_ORDER,
        violated: |p| p.order.descending,
    },
];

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

    pub(crate) fn observe(
        &mut self,
        offset: usize,
        path: &[&str],
        number: &str,
        index: Option<&str>,
    ) -> PositionFacts {
        let invalid_index =
            index.is_some_and(|s| s.len() != 1 || self.index.is_none_or(|level| !level.accepts(s)));
        let mut order = Order::default();
        if !invalid_index && let Some(key) = self.key(path, number, index) {
            order.duplicate = !self.seen.insert(key);
            order.descending = self.previous.replace(key).is_some_and(|prev| key < prev);
        }
        PositionFacts {
            offset,
            too_wide: number.chars().count() > usize::from(self.item.width),
            invalid_number: !self.item.accepts(number),
            invalid_index,
            order,
        }
    }
}
