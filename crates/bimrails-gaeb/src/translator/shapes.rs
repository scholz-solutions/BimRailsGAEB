use crate::{Profile, profiles::PROFILES};
use regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Copy)]
pub(super) struct Edition {
    pub profile: Profile,
    pub date: &'static str,
    pub root: Shape,
    input: Shape,
}

impl Edition {
    // GAEB 3.1 §5.1. The general Award schema and the narrower X84
    // schema declare DP 84 in the same namespace and release.
    pub fn input_for(self, target: Self) -> Shape {
        if self.profile.version == target.profile.version {
            self.root
        } else {
            self.input
        }
    }

    // GAEB 3.1 (2007-06) tgGAEBInfo/VersDate uses unrestricted tgVersDate.
    // The later entry schemas enumerate the allowed gYearMonth values.
    pub fn supports(profile: Profile, month: &str) -> bool {
        EDITIONS.iter().any(|e| {
            e.profile == profile
                && (e.date == month || (profile.version == "3.1" && e.date == "2007-06"))
        })
    }

    pub fn find(version: &str, phase: &str, date: Option<&str>) -> Option<Self> {
        EDITIONS
            .iter()
            .copied()
            .filter(|e| {
                e.profile.version == version
                    && e.profile.phase == phase
                    && date.is_none_or(|d| d == e.date)
            })
            .max_by_key(|e| e.date)
    }

    fn from_row(line: &'static str) -> Option<Self> {
        let mut fields = line.split('\t');
        let (version, phase, date) = (fields.next()?, fields.next()?, fields.next()?);
        let profile = *PROFILES
            .iter()
            .find(|p| p.version == version && p.phase == phase)?;
        let root = Shape(fields.next()?.parse().ok()?);
        let input = match fields.next() {
            Some(index) => Shape(index.parse().ok()?),
            None => root,
        };
        Some(Self {
            profile,
            date,
            root,
            input,
        })
    }
}

// XSD 1.0 Part 2 §3.2.10. Only the month identifies a GAEB release.
// Missing or malformed values remain schema errors.
pub(super) fn year_month(value: &str) -> Option<&str> {
    static MONTH: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new(
            r"\A(-?[0-9]{4,}-(?:0[1-9]|1[0-2]))(?:Z|[+-](?:(?:0[0-9]|1[0-3]):[0-5][0-9]|14:00))?\z",
        )
        .ok()
    });
    let text = value.trim_matches([' ', '\t', '\n', '\r']);
    Some(MONTH.as_ref()?.captures(text)?.get(1)?.as_str())
}

static EDITIONS: LazyLock<Vec<Edition>> = LazyLock::new(|| {
    DATA.lines()
        .take_while(|line| !line.is_empty())
        .filter_map(Edition::from_row)
        .collect()
});

const DATA: &str = include_str!("shapes.tsv");

#[derive(Clone, Copy)]
pub(super) struct Shape(usize);

struct Member {
    name: &'static str,
    required: bool,
    kind: Shape,
}

#[derive(Default)]
struct Definition {
    members: Vec<Member>,
    choices: Vec<&'static str>,
    enumeration: Option<&'static str>,
    pattern: Option<Regex>,
    decimal: bool,
}

impl Definition {
    fn read(line: &'static str) -> Self {
        let mut def = Self::default();
        for field in line.split('\t').skip(1) {
            let Some((name, kind)) = field.rsplit_once('=') else {
                continue;
            };
            if let Some(alternatives) = name.strip_prefix('?') {
                def.choices.push(alternatives.trim_end_matches('!'));
            } else if let Some(values) = name.strip_prefix("#enum:") {
                def.enumeration = Some(values);
            } else if let Some(pattern) = name.strip_prefix("#pattern:") {
                def.pattern = Regex::new(&format!(r"\A(?:{pattern})\z")).ok();
            } else if name == "#decimal" {
                def.decimal = true;
            } else if let Ok(index) = kind.parse() {
                def.members.push(Member {
                    name: name.trim_end_matches('!'),
                    required: name.ends_with('!'),
                    kind: Shape(index),
                });
            }
        }
        def
    }

    fn accepts(&self, value: &str) -> bool {
        (!self.decimal || crate::Decimal::parse(value).is_some())
            && self
                .enumeration
                .is_none_or(|e| e.split('|').any(|v| v == value))
            && self.pattern.as_ref().is_none_or(|p| p.is_match(value))
    }
}

static SHAPES: LazyLock<Vec<Definition>> = LazyLock::new(|| {
    DATA.lines()
        .skip_while(|line| !line.is_empty())
        .skip(1)
        .map(Definition::read)
        .collect()
});

impl Shape {
    pub fn child(self, name: &str) -> Option<Shape> {
        SHAPES
            .get(self.0)?
            .members
            .iter()
            .find(|member| member.name == name)
            .map(|member| member.kind)
    }

    pub fn elements(self) -> impl DoubleEndedIterator<Item = (&'static str, Self)> {
        SHAPES
            .get(self.0)
            .into_iter()
            .flat_map(|def| def.members.iter())
            .filter(|m| !m.name.starts_with(['@', '^']))
            .map(|m| (m.name, m.kind))
    }

    pub fn required(self) -> impl Iterator<Item = &'static str> {
        SHAPES.get(self.0).into_iter().flat_map(|def| {
            def.members
                .iter()
                .filter(|m| m.required)
                .map(|m| m.name)
                .chain(def.choices.iter().copied())
        })
    }

    pub fn incompatible(self, old: Self, value: impl FnOnce() -> Option<String>) -> bool {
        if self.0 == old.0 {
            return false;
        }
        let (Some(new), Some(source)) = (SHAPES.get(self.0), SHAPES.get(old.0)) else {
            return false;
        };
        if !new.decimal && new.enumeration.is_none() && new.pattern.is_none() {
            return false;
        }
        value().is_some_and(|s| !new.accepts(&s) && source.accepts(&s))
    }
}

pub(super) const XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";

pub(super) fn refinement<'a>(node: super::Node<'a, '_>) -> Option<&'a str> {
    let name = node.attribute((XSI, "type"))?.trim();
    let (prefix, local) = name
        .split_once(':')
        .map_or((None, name), |(p, l)| (Some(p), l));
    (node.lookup_namespace_uri(prefix) == node.tag_name().namespace()).then_some(local)
}
