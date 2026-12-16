//! Element structures, value facets and editions read from the XSD-derived `shapes.tsv`.

use crate::Profile;
use regex::Regex;
use std::sync::LazyLock;

// XSD 1.0 Part 2, appendix F. A wildcard excludes both CR and LF.
#[expect(
    clippy::expect_used,
    reason = "only constants and the bundled XSD catalog supply patterns"
)]
pub(super) fn pattern(expression: &str) -> Regex {
    Regex::new(&format!(r"\A(?R:{expression})\z")).expect("invalid built-in GAEB pattern")
}

// XML 1.0 §2.3, Namespaces in XML §3. NCName excludes colons from Name.
pub(super) static NC_NAME: LazyLock<Regex> = LazyLock::new(|| {
    const FIRST: &str = concat!(
        r"a-zA-Z_\x{C0}-\x{D6}\x{D8}-\x{F6}\x{F8}-\x{2FF}\x{370}-\x{37D}\x{37F}-\x{1FFF}",
        r"\x{200C}-\x{200D}\x{2070}-\x{218F}\x{2C00}-\x{2FEF}\x{3001}-\x{D7FF}",
        r"\x{F900}-\x{FDCF}\x{FDF0}-\x{FFFD}\x{10000}-\x{EFFFF}"
    );
    const EXTRA: &str = r"0-9.\-\x{B7}\x{300}-\x{36F}\x{203F}-\x{2040}";
    pattern(&format!("[{FIRST}][{FIRST}{EXTRA}]*"))
});

#[derive(Clone, Copy, Debug)]
pub(super) struct Edition {
    pub profile: Profile,
    pub date: &'static str,
    pub root: Shape,
    // GAEB 3.1 §5.1 permits the general Award and the dedicated X84 root.
    pub(super) input: Shape,
}

impl Edition {
    fn from_row(line: &'static str) -> Option<Self> {
        let mut fields = line.split('\t');
        let (version, phase, date) = (fields.next()?, fields.next()?, fields.next()?);
        let profile = Profile {
            version: crate::Version::parse(version)?,
            phase: crate::Phase(phase),
            namespace: fields.next()?,
            family: crate::Family::parse(fields.next()?)?,
        };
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
    static MONTH: LazyLock<Regex> = LazyLock::new(|| {
        pattern(r"(-?[0-9]{4,}-(?:0[1-9]|1[0-2]))(?:Z|[+-](?:(?:0[0-9]|1[0-3]):[0-5][0-9]|14:00))?")
    });
    let text = value.trim_matches([' ', '\t', '\n', '\r']);
    Some(MONTH.captures(text)?.get(1)?.as_str())
}

pub(super) fn editions() -> impl Iterator<Item = Edition> {
    DATA.lines()
        .take_while(|line| !line.is_empty())
        .filter_map(Edition::from_row)
}

const DATA: &str = include_str!("shapes.tsv");

#[derive(Clone, Copy, Debug)]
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
    sequences: Vec<(&'static str, &'static str)>,
    max_length: Option<usize>,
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
            } else if let Some(sequence) = name.strip_prefix("#if:") {
                def.sequences.extend(sequence.split_once(':'));
            } else if let Some(length) = name.strip_prefix("#max:") {
                def.max_length = length.parse().ok();
            } else if let Some(values) = name.strip_prefix("#enum:") {
                def.enumeration = Some(values);
            } else if let Some(expr) = name.strip_prefix("#pattern:") {
                def.pattern = Some(match expr {
                    r"[\i-[:]][\c-[:]]*" => NC_NAME.clone(),
                    _ => pattern(expr),
                });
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
    pub(crate) fn at(self, path: &str) -> Option<Self> {
        path.split('/').try_fold(self, Self::child)
    }

    pub(crate) fn requires(self, name: &str) -> bool {
        self.required().any(|key| key == name)
    }

    pub(in crate::translator) fn accepts(self, value: &str) -> bool {
        SHAPES.get(self.0).is_some_and(|ty| {
            ty.accepts(value)
                && ty
                    .max_length
                    .is_none_or(|limit| value.chars().count() <= limit)
        })
    }

    pub(crate) fn max_length(self) -> Option<usize> {
        SHAPES.get(self.0)?.max_length
    }

    pub(crate) fn child(self, name: &str) -> Option<Shape> {
        SHAPES
            .get(self.0)?
            .members
            .iter()
            .find(|member| member.name == name)
            .map(|member| member.kind)
    }

    pub(crate) fn elements(self) -> impl DoubleEndedIterator<Item = (&'static str, Self)> {
        SHAPES
            .get(self.0)
            .into_iter()
            .flat_map(|def| def.members.iter())
            .filter(|m| !m.name.starts_with(['@', '^']))
            .map(|m| (m.name, m.kind))
    }

    pub(crate) fn required(self) -> impl Iterator<Item = &'static str> {
        SHAPES.get(self.0).into_iter().flat_map(|def| {
            def.members
                .iter()
                .filter(|m| m.required)
                .map(|m| m.name)
                .chain(def.choices.iter().copied())
        })
    }

    pub(crate) fn missing(
        self,
        node: super::Node<'_, '_>,
        retained: &[&str],
    ) -> impl Iterator<Item = &'static str> {
        let conditional = SHAPES
            .get(self.0)
            .into_iter()
            .flat_map(|def| &def.sequences)
            .filter(move |(names, _)| names.split('|').any(|n| retained.contains(&n)))
            .flat_map(|(_, fields)| fields.split('|'));
        self.required()
            .chain(conditional)
            .filter(move |key| match key.strip_prefix('@') {
                Some(attribute) => !node.has_attribute(attribute),
                None => !key.split('|').any(|name| retained.contains(&name)),
            })
    }

    pub(crate) fn incompatible(self, old: Self, value: impl FnOnce() -> Option<String>) -> bool {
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
