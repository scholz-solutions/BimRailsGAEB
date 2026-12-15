use super::{ALL, Rule, V32, V33, V34};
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

const SOURCE: &str = "GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1";
const PHASES: &[&str] = &[
    "31", "50.1", "50.2", "51.1", "51.2", "89", "89B", "52", "80", "81", "82", "83", "84", "85",
    "86", "87", "88", "83Z", "84Z", "86ZR", "86ZE",
];

#[derive(Debug)]
pub(crate) struct Depth {
    pub actual: usize,
    pub limit: usize,
}

pub(crate) static DEPTH_RULES: &[Rule<Depth>] = &[Rule {
    code: "oz.depth",
    source: "GAEB 3.1 §§2.7.2.1, 2.7.3.4, 3.2–3.4 §§4.2.1, 4.3.4, 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3 BoQInfo 1",
    message: "category exceeds the declared levels",
    versions: ALL,
    phases: PHASES,
    violated: |d| d.actual > d.limit,
}];

pub(crate) static MASK_RULES: &[Rule<Mask>] = &[
    Rule {
        code: "oz.width",
        source: "GAEB 3.1 §§2.7.2.1, 2.7.3.3, 3.2–3.4 §§4.2.1, 4.3.3, 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3 BoQInfo 2",
        message: "the OZ exceeds 14 characters",
        versions: ALL,
        phases: PHASES,
        violated: |m| m.levels.iter().map(|l| usize::from(l.width)).sum::<usize>() > 14,
    },
    Rule {
        code: "oz.depth",
        source: "GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1, 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3 BoQInfo 6",
        message: "the OZ exceeds five hierarchy levels including the lot",
        versions: ALL,
        phases: PHASES,
        violated: |m| {
            m.levels
                .iter()
                .filter(|l| matches!(l.part, Part::Lot | Part::Category))
                .count()
                > 5
        },
    },
    Rule {
        code: "oz.lot",
        source: "GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1, 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3 BoQInfo 3–4",
        message: "a lot must occupy the first hierarchy level",
        versions: ALL,
        phases: PHASES,
        violated: |m| m.levels.iter().skip(1).any(|l| l.part == Part::Lot),
    },
    Rule {
        code: "oz.item",
        source: "GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1, 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3 BoQInfo 5, 7",
        message: "the OZ requires one item number after all hierarchy levels",
        versions: ALL,
        phases: PHASES,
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
        code: "oz.index",
        source: "GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1, 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3 BoQBkdn 2, BoQInfo 7–8",
        message: "the optional index must be the final single character",
        versions: ALL,
        phases: PHASES,
        violated: |m| {
            m.levels
                .iter()
                .enumerate()
                .any(|(i, l)| l.part == Part::Index && (l.width != 1 || i + 1 != m.levels.len()))
        },
    },
    Rule {
        code: "oz.index-numeric",
        source: "GAEB 3.2–3.4 §4.2.1 and tgBoQBkdn/Num",
        message: "the item index must be alphanumeric",
        versions: &[V32, V33, V34],
        phases: PHASES,
        violated: |m| m.levels.iter().any(|l| l.part == Part::Index && l.numeric),
    },
    Rule {
        code: "oz.index-alignment",
        source: "GAEB 3.2 §4.2.1",
        message: "the item index must be left-aligned",
        versions: &[V32],
        phases: PHASES,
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
    width: u8,
    numeric: bool,
    duplicate: bool,
}

#[derive(Default)]
pub(crate) struct CategoryNumbers(HashSet<(usize, Key)>);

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
            level.encode(&mut key, Some(number)).is_some() && !self.0.insert((parent, key));
        Category {
            offset,
            number: number.to_owned(),
            width: level.width,
            numeric: level.numeric,
            duplicate,
        }
    }
}

pub(crate) static CATEGORY_RULES: &[Rule<Category>] = &[
    Rule {
        code: "oz.category-width",
        source: "GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1 and tgBoQBkdn/Length",
        message: "category number exceeds its declared width",
        versions: ALL,
        phases: PHASES,
        violated: |c| c.number.chars().count() > usize::from(c.width),
    },
    Rule {
        code: "oz.category-digits",
        source: "GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1 and tgBoQBkdn/Num",
        message: "numeric categories require decimal digits",
        versions: ALL,
        phases: PHASES,
        violated: |c| c.numeric && !c.number.bytes().all(|b| b.is_ascii_digit()),
    },
    Rule {
        code: "oz.category-characters",
        source: SOURCE,
        message: "invalid characters in the category number",
        versions: ALL,
        phases: PHASES,
        violated: |c| !allowed(&c.number) || c.number.bytes().all(|b| matches!(b, b' ' | b'_')),
    },
    Rule {
        code: "oz.category-zero",
        source: "GAEB 3.2–3.4 §4.2.1, BVBS 3.3 Bauausführung 002.000.0000",
        message: "an alphanumeric hierarchy level requires a character besides zero, space and underscore",
        versions: &[V32, V33, V34],
        phases: PHASES,
        violated: |c| {
            !c.numeric
                && c.number.contains('0')
                && c.number.bytes().all(|b| matches!(b, b' ' | b'_' | b'0'))
        },
    },
    Rule {
        code: "oz.category-duplicate",
        source: "GAEB 3.1 §2.7.2.3, 3.2–3.4 §4.2.3 and tgBoQBkdn/Num",
        message: "a sibling category already uses this number",
        versions: ALL,
        phases: PHASES,
        violated: |c| c.duplicate,
    },
    Rule {
        code: "oz.leading-zero",
        source: "GAEB 3.2 §4.2.1",
        message: "numeric hierarchy levels must not have leading zeros",
        versions: &[V32],
        phases: PHASES,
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
        code: "oz.position-width",
        source: "GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1 and tgBoQBkdn/Length",
        message: "position number exceeds its declared width",
        versions: ALL,
        phases: PHASES,
        violated: |p| p.too_wide,
    },
    Rule {
        code: "oz.position-characters",
        source: "GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1 and tgBoQBkdn/Num",
        message: "position number contains characters outside its declared alphabet",
        versions: ALL,
        phases: PHASES,
        violated: |p| p.invalid_number,
    },
    Rule {
        code: "oz.position-index",
        source: "GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1 and tgBoQBkdn/Num",
        message: "a position index requires a declared index and one permitted character",
        versions: ALL,
        phases: PHASES,
        violated: |p| p.invalid_index,
    },
    Rule {
        code: "oz.duplicate",
        source: SOURCE,
        message: "position number including hierarchy and index is not unique",
        versions: ALL,
        phases: PHASES,
        violated: |p| p.order.duplicate,
    },
    Rule {
        code: "oz.order",
        source: SOURCE,
        message: "position number precedes the previous position in OZ order",
        versions: ALL,
        phases: PHASES,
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
