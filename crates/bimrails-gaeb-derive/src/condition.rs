//! The syntax of conditions and of rules with conditions.
//!
//! A condition holds clauses separated by `|`, of which one has to hold. A
//! clause is a list of tokens:
//!
//! | Token | holds |
//! |---|---|
//! | `3.1`, `3.1-2007`, `3.2..`, `..3.2`, `3.2..3.3` | in these versions |
//! | `84`, `!84` | in this phase, not in this phase |
//! | `<p>`, `!<p>` | directly in this element, not in it |
//! | `@detail`, `!@detail` | in this role, not in it |
//! | `+CompleteText` | if the element has this child |
//!
//! Tokens of one kind are alternatives, tokens with `!` and `+` and tokens
//! of different kinds all have to hold.
//!
//! A rule with a value holds `condition: value` parts separated by `|`; the
//! first whose clause holds applies. A part without condition always holds.

use proc_macro2::TokenStream;
use quote::{ToTokens, format_ident, quote};

/// The versions, oldest first; each is a variant of `crate::Version`.
const VERSIONS: [&str; 5] = ["3.1-2007", "3.1-2009", "3.2", "3.3", "3.4"];

#[derive(Clone, Default)]
pub(crate) struct Clause {
    versions: Vec<(usize, usize)>,
    phases: Names,
    within: Names,
    roles: Names,
    present: Vec<String>,
}

/// Names one of which has to match, and names that must not match.
#[derive(Clone, Default)]
struct Names {
    any: Vec<String>,
    none: Vec<String>,
}

/// The alternatives of a condition; without any it never holds.
#[derive(Clone, Default)]
pub(crate) struct Cond(Vec<Clause>);

/// The first and last version a name stands for: `3.1` for both editions.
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
            if name.len() == 2 && name.bytes().all(|b| b.is_ascii_digit()) {
                add(|c| &mut c.phases, name);
            } else if let Some(role) = name.strip_prefix('@') {
                add(|c| &mut c.roles, role);
            } else if let Some(e) = name.strip_prefix('<').and_then(|n| n.strip_suffix('>')) {
                add(|c| &mut c.within, e);
            } else if negated {
                return Err(format!("unknown token `{token}`"));
            } else if let Some(child) = name.strip_prefix('+') {
                clause.present.push(child.to_owned());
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

    /// The condition within the versions `since` to `until`.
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

/// The tokens of a rule with values: `&[(clause, value), …]`; `value` parses
/// one value into its tokens.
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

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(text: &str) -> String {
        Cond::parse(text).unwrap().to_token_stream().to_string()
    }

    #[test]
    fn a_version_covers_its_editions() {
        assert_eq!(version("3.1"), Ok((0, 1)));
        assert_eq!(version("3.1-2009"), Ok((1, 1)));
        assert_eq!(versions("..3.2"), Ok((0, 2)));
        assert_eq!(versions("3.2.."), Ok((2, 4)));
        assert!(version("3").is_err());
        assert!(version("9.9").is_err());
    }

    #[test]
    fn unknown_tokens_are_errors() {
        for text in ["", "84 |", "!3.1", "!+x", "x"] {
            assert!(Cond::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn tokens_are_sorted_by_kind() {
        let expected = "phases : crate :: rules :: Names { any : & [] , none : & [\"84\"] } , \
                        within : crate :: rules :: Names { any : & [\"p\"] , none : & [] }";
        assert!(
            tokens("<p> !84").contains(expected),
            "{}",
            tokens("<p> !84")
        );
    }

    #[test]
    fn since_does_not_mix_with_versions() {
        let since = |text| Cond::parse(text).unwrap().during(Some("3.2"), None);
        assert!(since("84").is_ok());
        assert!(since("3.3").is_err());
    }
}
