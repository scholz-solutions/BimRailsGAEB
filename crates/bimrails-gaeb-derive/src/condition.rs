//! The syntax of the conditions in `#[gaeb(...)]` annotations.
//!
//! A condition is a list of clauses separated by `|` and holds if one of them
//! does. A clause is a list of tokens separated by spaces:
//!
//! | Token | holds |
//! |---|---|
//! | `3.1`, `3.1-2007`, `3.2..`, `..3.2`, `3.2..3.4` | in these versions |
//! | `84`, `!84` | in this phase, not in this phase; the number also stands for its variants: `51` for `51.1` and `51.2`, `89` for `89B`, `84` for `84Z` |
//! | `Z`, `!Z` | in the phases of a time contract, `83Z` to `86ZE`, not in them |
//! | `<Item>`, `!<Item>` | directly in this field or variant, not in it |
//! | `@detail`, `!@detail` | in this role, not in it |
//! | `+detail` | if this field of the same struct has a value |
//!
//! Tokens of the same kind are alternatives, so `3.2.. 83 85` means version 3.2
//! or later, in phase 83 or 85. Tokens of different kinds must all hold, and so
//! must every token with `!` or `+`.
//!
//! Names in conditions are those of the model, not of the XML.
//!
//! Annotations with a value can depend on conditions. They are a list of parts
//! `condition: value` separated by `|`, and the first part whose condition
//! holds applies. A part without a condition always holds.

use proc_macro2::TokenStream;
use quote::{ToTokens, format_ident, quote};

/// The versions, oldest first; each is a variant of `crate::Version`.
const VERSIONS: [&str; 6] = ["3.1-2007", "3.1-2009", "3.2", "3.3-2021", "3.3-2023", "3.4"];

#[derive(Clone, Default)]
pub(crate) struct Clause {
    versions: Vec<(usize, usize)>,
    phases: Names,
    within: Names,
    roles: Names,
    present: Vec<String>,
}

/// A name must be one of `any`, unless that is empty, and none of `none`.
#[derive(Clone, Default)]
struct Names {
    any: Vec<String>,
    none: Vec<String>,
}

/// The clauses of a condition. Without any, the condition never holds.
#[derive(Clone, Default)]
pub(crate) struct Cond(Vec<Clause>);

/// The first and last version that a name covers: `3.1` and `3.3` cover both
/// of their editions.
fn version(name: &str) -> Result<(usize, usize), String> {
    let covered = |v: &str| v == name || v.split('-').next() == Some(name);
    let first = VERSIONS.iter().position(|v| covered(v));
    let last = VERSIONS.iter().rposition(|v| covered(v));
    first
        .zip(last)
        .ok_or_else(|| format!("unknown version `{name}`; expected e.g. 3.1, 3.1-2007 or 3.4"))
}

/// A version, or a range of versions with `..`.
fn versions(token: &str) -> Result<(usize, usize), String> {
    let Some((from, to)) = token.split_once("..") else {
        return version(token);
    };
    let from = if from.is_empty() { 0 } else { version(from)?.0 };
    let to = match to {
        "" => VERSIONS.len() - 1,
        to => version(to)?.1,
    };
    Ok((from, to))
}

/// Whether the token is a phase, e.g. `84`, `51.1`, `89B` or `86ZR`, or `Z` for all
/// phases of a time contract. Versions start with a single digit.
fn is_phase(name: &str) -> bool {
    let variant = name.trim_start_matches(|c: char| c.is_ascii_digit());
    let is_variant = matches!(variant, "" | ".1" | ".2" | "B" | "Z" | "ZR" | "ZE");
    name == "Z" || (name.len() - variant.len() == 2 && is_variant)
}

impl Clause {
    fn parse(text: &str) -> Result<Self, String> {
        let mut clause = Self::default();
        for token in text.split_whitespace() {
            let (negated, name) = match token.strip_prefix('!') {
                Some(name) => (true, name),
                None => (false, token),
            };
            let mut add = |names: fn(&mut Self) -> &mut Names, name: &str| {
                let names = names(&mut clause);
                let list = if negated {
                    &mut names.none
                } else {
                    &mut names.any
                };
                list.push(name.to_owned());
            };
            if is_phase(name) {
                add(|c| &mut c.phases, name);
            } else if let Some(role) = name.strip_prefix('@') {
                add(|c| &mut c.roles, role);
            } else if let Some(e) = name.strip_prefix('<').and_then(|n| n.strip_suffix('>')) {
                add(|c| &mut c.within, e);
            } else if negated {
                return Err(format!("unknown token `{token}`"));
            } else if let Some(field) = name.strip_prefix('+') {
                clause.present.push(field.to_owned());
            } else {
                clause.versions.push(versions(name)?);
            }
        }
        if text.trim().is_empty() {
            return Err("empty condition".to_owned());
        }
        Ok(clause)
    }
}

impl Cond {
    pub(crate) fn always() -> Self {
        Self(vec![Clause::default()])
    }

    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let clauses = text.split('|').map(Clause::parse);
        Ok(Self(clauses.collect::<Result<_, _>>()?))
    }

    /// Holds where this condition or the other one does.
    pub(crate) fn or(mut self, other: Self) -> Self {
        self.0.extend(other.0);
        self
    }

    /// Limits the condition to the versions from `since` to `until`.
    pub(crate) fn during(
        mut self,
        since: Option<&str>,
        until: Option<&str>,
    ) -> Result<Self, String> {
        if since.is_none() && until.is_none() {
            return Ok(self);
        }
        let from = since.map(version).transpose()?.map_or(0, |v| v.0);
        let to = until
            .map(version)
            .transpose()?
            .map_or(VERSIONS.len() - 1, |v| v.1);
        for clause in &mut self.0 {
            if !clause.versions.is_empty() {
                return Err("versions besides `since` or `until`".to_owned());
            }
            clause.versions.push((from, to));
        }
        Ok(self)
    }
}

/// Generates `&[(clause, value), …]` for an annotation with conditions. `value`
/// parses a single value.
pub(crate) fn valued(
    text: Option<&str>,
    value: impl Fn(&str) -> Result<TokenStream, String>,
) -> Result<TokenStream, String> {
    let mut parts = Vec::new();
    for part in text.iter().flat_map(|t| t.split('|')) {
        let (clause, text) = match part.split_once(": ") {
            Some((cond, text)) => (Clause::parse(cond)?, text),
            None => (Clause::default(), part),
        };
        let value = value(text.trim())?;
        parts.push(quote!((#clause, #value)));
    }
    Ok(quote!(&[#(#parts),*]))
}

impl ToTokens for Names {
    fn to_tokens(&self, out: &mut TokenStream) {
        let Self { any, none } = self;
        out.extend(quote!(crate::rules::Names { any: &[#(#any),*], none: &[#(#none),*] }));
    }
}

impl ToTokens for Clause {
    fn to_tokens(&self, out: &mut TokenStream) {
        let name = |i: usize| format_ident!("V{}", VERSIONS[i].replace(['.', '-'], "_"));
        let (from, to): (Vec<_>, Vec<_>) = (self.versions.iter())
            .map(|(a, b)| (name(*a), name(*b)))
            .unzip();
        let Self {
            phases,
            within,
            roles,
            present,
            ..
        } = self;
        out.extend(quote!(crate::rules::Clause {
            versions: &[#((crate::Version::#from, crate::Version::#to)),*],
            phases: #phases,
            within: #within,
            roles: #roles,
            present: &[#(#present),*],
        }));
    }
}

impl ToTokens for Cond {
    fn to_tokens(&self, out: &mut TokenStream) {
        let clauses = &self.0;
        out.extend(quote!(&[#(#clauses),*]));
    }
}
