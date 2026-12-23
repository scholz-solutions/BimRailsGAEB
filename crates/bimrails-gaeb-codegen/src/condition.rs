//! Conditions of the rules: their syntax, and the code that tests them.
//!
//! A condition holds clauses separated by `|`. A clause lists versions
//! (`3.1`, `3.1-2007`, `3.2..`, `..3.2`, `3.2..3.3`), phases (`84`, `!84`) and
//! `tc` (the type parameter is not an empty choice). Versions are
//! alternatives, phases are alternatives, everything else has to hold.
//! Versions and `tc` are decided while generating, phases at run time.
//!
//! A valued rule holds `cond: value` clauses separated by `|`, and an
//! unconditional value; its conditions are single clauses.

use proc_macro2::TokenStream;
use quote::quote;

use crate::{LAST, VERSIONS};

#[derive(Clone)]
pub(crate) struct Clause {
    versions: Vec<(usize, usize)>,
    phases: Vec<String>,
    not_phases: Vec<String>,
    tc: bool,
}

/// When a rule holds.
#[derive(Clone)]
pub(crate) enum Cond {
    Never,
    Always,
    When(Vec<Clause>),
}

/// A rule whose value depends on conditions; empty if not given.
pub(crate) struct Valued<T>(Vec<(Option<Clause>, T)>);

/// The versions a field or variant exists in (`since`, `until`).
#[derive(Clone, Copy)]
pub(crate) struct Versions {
    from: usize,
    to: usize,
}

impl Versions {
    pub(crate) fn has(self, v: usize) -> bool {
        (self.from..=self.to).contains(&v)
    }

    pub(crate) fn parse(since: Option<&str>, until: Option<&str>) -> Result<Self, String> {
        Ok(Self {
            from: since.map(span).transpose()?.map_or(0, |(a, _)| a),
            to: until.map(span).transpose()?.map_or(LAST, |(_, b)| b),
        })
    }
}

/// Index range of a version name; a name also covers its editions, e.g. `3.1`
/// covers `3.1-2007` and `3.1-2009`.
fn span(name: &str) -> Result<(usize, usize), String> {
    let covered = |v: &str| v == name || v.strip_prefix(name).is_some_and(|e| e.starts_with('-'));
    let mut hits = (0..VERSIONS.len()).filter(|i| covered(VERSIONS[*i].name));
    let first = hits
        .next()
        .ok_or_else(|| format!("unknown version `{name}`; expected e.g. 3.1, 3.1-2007 or 3.4"))?;
    Ok((first, hits.next_back().unwrap_or(first)))
}

fn is_phase(t: &str) -> bool {
    t.len() == 2 && t.bytes().all(|b| b.is_ascii_digit())
}

/// Parses a clause; `tc` only in a type with a type parameter (`generic`).
fn parse_clause(text: &str, generic: bool) -> Result<Clause, String> {
    let mut c = Clause {
        versions: Vec::new(),
        phases: Vec::new(),
        not_phases: Vec::new(),
        tc: false,
    };
    for token in text.split_whitespace() {
        if token == "tc" {
            if !generic {
                return Err("`tc` needs a type with a type parameter".to_owned());
            }
            c.tc = true;
        } else if let Some(rest) = token.strip_prefix('!') {
            if !is_phase(rest) {
                return Err(format!("unknown token `{token}`"));
            }
            c.not_phases.push(rest.to_owned());
        } else if is_phase(token) {
            c.phases.push(token.to_owned());
        } else {
            let range = match token.split_once("..") {
                Some((a, b)) => (
                    if a.is_empty() { 0 } else { span(a)?.0 },
                    if b.is_empty() { LAST } else { span(b)?.1 },
                ),
                None => span(token)?,
            };
            c.versions.push(range);
        }
    }
    if c.versions.is_empty() && c.phases.is_empty() && c.not_phases.is_empty() && !c.tc {
        return Err("empty condition".to_owned());
    }
    Ok(c)
}

impl Cond {
    pub(crate) fn parse(text: &str, generic: bool) -> Result<Self, String> {
        Ok(Self::When(
            text.split('|')
                .map(|c| parse_clause(c, generic))
                .collect::<Result<_, _>>()?,
        ))
    }

    /// Whether the condition names phases or `tc`, not only versions.
    pub(crate) fn beyond_versions(&self) -> bool {
        match self {
            Self::When(clauses) => clauses
                .iter()
                .any(|c| c.tc || !c.phases.is_empty() || !c.not_phases.is_empty()),
            Self::Never | Self::Always => false,
        }
    }
}

impl<T> Valued<T> {
    pub(crate) fn is_set(&self) -> bool {
        !self.0.is_empty()
    }

    /// Parses `cond: value | value`; `value` parses one value.
    pub(crate) fn parse(
        text: Option<&str>,
        generic: bool,
        value: impl Fn(&str) -> Result<T, String>,
    ) -> Result<Self, String> {
        let Some(text) = text else {
            return Ok(Self(Vec::new()));
        };
        let mut clauses = Vec::new();
        for clause in text.split('|') {
            clauses.push(match clause.split_once(':') {
                Some((cond, v)) => (Some(parse_clause(cond, generic)?), value(v.trim())?),
                None => (None, value(clause.trim())?),
            });
        }
        Ok(Self(clauses))
    }
}

pub(crate) fn number(text: &str) -> Result<usize, String> {
    text.parse()
        .map_err(|_| format!("`{text}` is not a number"))
}

/// Total and fraction digits `a,b`.
pub(crate) fn digits(text: &str) -> Result<(usize, usize), String> {
    let error = || format!("expected two numbers `a,b`, got `{text}`");
    let (a, b) = text.split_once(',').ok_or_else(error)?;
    Ok((
        a.trim().parse().map_err(|_| error())?,
        b.trim().parse().map_err(|_| error())?,
    ))
}

/// A range `a..b`, or `a..` without upper end.
pub(crate) fn range(text: &str) -> Result<(i64, Option<i64>), String> {
    let error = || format!("expected a range `a..b` or `a..`, got `{text}`");
    let (a, b) = text.split_once("..").ok_or_else(error)?;
    let a = a.trim().parse().map_err(|_| error())?;
    let b = match b.trim() {
        "" => None,
        b => Some(b.parse().map_err(|_| error())?),
    };
    Ok((a, b))
}

/// Context of a condition: version and `tc`.
pub(crate) struct CondCx {
    pub(crate) v: usize,
    pub(crate) tc: Option<bool>,
}

impl CondCx {
    /// Whether the clause can hold in this version and type.
    fn possible(&self, c: &Clause) -> bool {
        (c.versions.is_empty() || c.versions.iter().any(|(a, b)| (*a..=*b).contains(&self.v)))
            && (!c.tc || self.tc == Some(true))
    }

    /// `None` if the clause cannot hold in this version and type, else its
    /// run-time test; an empty test always holds.
    fn clause(&self, c: &Clause) -> Option<TokenStream> {
        if !self.possible(c) {
            return None;
        }
        let mut parts = Vec::new();
        if !c.phases.is_empty() {
            let tests: Vec<TokenStream> = c.phases.iter().map(|p| quote!(cx.phase == #p)).collect();
            let any = join(&tests, &quote!(||));
            parts.push(quote!((#any)));
        }
        for p in &c.not_phases {
            parts.push(quote!(cx.phase != #p));
        }
        Some(join(&parts, &quote!(&&)))
    }

    /// `bool` expression: whether the condition holds.
    pub(crate) fn flag(&self, cond: &Cond) -> TokenStream {
        let clauses = match cond {
            Cond::Never => return quote!(false),
            Cond::Always => return quote!(true),
            Cond::When(clauses) => clauses,
        };
        let mut tests = Vec::new();
        for c in clauses {
            match self.clause(c) {
                None => {}
                Some(when) if when.is_empty() => return quote!(true),
                // `&&` binds stronger than `||`.
                Some(when) => tests.push(when),
            }
        }
        if tests.is_empty() {
            quote!(false)
        } else {
            join(&tests, &quote!(||))
        }
    }

    /// `Option<T>` expression of a valued rule: `if t1 { Some(v1) } else if …
    /// else { fallback }`, ending at the first clause that always holds.
    pub(crate) fn valued<T>(
        &self,
        rule: &Valued<T>,
        value: impl Fn(&T) -> TokenStream,
    ) -> TokenStream {
        let (mut tests, mut values) = (Vec::new(), Vec::new());
        let mut last = quote!(None);
        for (cond, v) in &rule.0 {
            let v = value(v);
            let Some(cond) = cond else {
                last = quote!(Some(#v));
                continue;
            };
            match self.clause(cond) {
                None => {}
                Some(when) if when.is_empty() => {
                    last = quote!(Some(#v));
                    break;
                }
                Some(when) => {
                    tests.push(when);
                    values.push(quote!(Some(#v)));
                }
            }
        }
        if tests.is_empty() {
            return last;
        }
        quote!((#(if #tests { #values } else)* { #last }))
    }

    /// Whether a condition holds in every phase of `phases`.
    pub(crate) fn always(&self, cond: &Cond, phases: &[String]) -> bool {
        let clauses = match cond {
            Cond::Never => return false,
            Cond::Always => return true,
            Cond::When(clauses) => clauses,
        };
        phases.iter().all(|p| {
            clauses.iter().any(|c| {
                self.possible(c)
                    && (c.phases.is_empty() || c.phases.contains(p))
                    && !c.not_phases.contains(p)
            })
        })
    }
}

/// The parts joined by an operator.
fn join(parts: &[TokenStream], op: &TokenStream) -> TokenStream {
    let mut out = TokenStream::new();
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            out.extend(op.clone());
        }
        out.extend(p.clone());
    }
    out
}
