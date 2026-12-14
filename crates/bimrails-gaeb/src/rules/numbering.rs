use super::{ALL, Rule};

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Part {
    Lot,
    Category,
    Item,
    Index,
}

#[derive(Debug)]
pub(crate) struct Level {
    pub part: Part,
    pub width: u8,
    pub numeric: bool,
    pub right_aligned: bool,
}

#[derive(Debug)]
pub(crate) struct Mask {
    pub offset: usize,
    pub levels: Vec<Level>,
    pub categories: Vec<Category>,
}

const SOURCE: &str = "GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1";
const PHASES: &[&str] = &[
    "52", "80", "81", "82", "83", "84", "85", "86", "87", "88", "83Z", "84Z", "86ZR", "86ZE",
];

pub(crate) static MASK_RULES: &[Rule<Mask>] = &[
    Rule {
        code: "oz.width",
        source: SOURCE,
        message: "the OZ exceeds 14 characters",
        versions: ALL,
        phases: PHASES,
        violated: |m| m.levels.iter().map(|l| usize::from(l.width)).sum::<usize>() > 14,
    },
    Rule {
        code: "oz.depth",
        source: SOURCE,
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
        source: SOURCE,
        message: "a lot must occupy the first hierarchy level",
        versions: ALL,
        phases: PHASES,
        violated: |m| m.levels.iter().skip(1).any(|l| l.part == Part::Lot),
    },
    Rule {
        code: "oz.item",
        source: SOURCE,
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
        source: SOURCE,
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
        versions: super::SINCE_32,
        phases: PHASES,
        violated: |m| m.levels.iter().any(|l| l.part == Part::Index && l.numeric),
    },
    Rule {
        code: "oz.index-alignment",
        source: "GAEB 3.2 §4.2.1",
        message: "the item index must be left-aligned",
        versions: &["3.2"],
        phases: PHASES,
        violated: |m| {
            m.levels
                .iter()
                .any(|l| l.part == Part::Index && l.right_aligned)
        },
    },
];

#[derive(Debug)]
pub(crate) struct Category {
    pub offset: usize,
    pub number: String,
    pub width: u8,
    pub numeric: bool,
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
        code: "oz.leading-zero",
        source: "GAEB 3.2 §4.2.1",
        message: "numeric hierarchy levels must not have leading zeros",
        versions: &["3.2"],
        phases: PHASES,
        violated: |c| c.numeric && c.number.len() > 1 && c.number.starts_with('0'),
    },
];
