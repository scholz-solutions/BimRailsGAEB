//! Conditions of the rules and the code that tests them.
//!
//! A condition holds clauses separated by `|`. A clause lists versions
//! (`3.1`, `3.1-2007`, `3.2..`, `..3.2`, `3.2..3.3`), phases (`84`, `!84`) and
//! `tc` (the type parameter is not an empty choice). Versions are
//! alternatives, phases are alternatives, everything else has to hold.
//! Versions and `tc` are decided while generating, phases at run time.

use proc_macro2::{Literal, TokenStream};
use quote::quote;

use crate::{LAST, VERSIONS};

#[derive(Default)]
pub(crate) struct Clause {
    versions: Vec<(usize, usize)>,
    phases: Vec<String>,
    not_phases: Vec<String>,
    pub(crate) tc: bool,
}

/// Index range of a version name; a name also covers its editions, e.g. `3.1`
/// covers `3.1-2007` and `3.1-2009`.
pub(crate) fn span(name: &str) -> Result<(usize, usize), String> {
    let covered = |v: &str| v == name || v.strip_prefix(name).is_some_and(|e| e.starts_with('-'));
    let mut hits = (0..VERSIONS.len()).filter(|i| covered(VERSIONS[*i].name));
    let first = hits
        .next()
        .ok_or_else(|| format!("unknown version `{name}`; expected e.g. 3.1, 3.1-2007 or 3.4"))?;
    Ok((first, hits.next_back().unwrap_or(first)))
}

/// Whether a field with `since` and `until` exists in version `v`.
pub(crate) fn available(since: Option<&String>, until: Option<&String>, v: usize) -> bool {
    let from = since.and_then(|s| span(s).ok()).map_or(0, |(a, _)| a);
    let to = until.and_then(|u| span(u).ok()).map_or(LAST, |(_, b)| b);
    (from..=to).contains(&v)
}

fn is_phase(t: &str) -> bool {
    t.len() == 2 && t.bytes().all(|b| b.is_ascii_digit())
}

/// Parses a condition.
pub(crate) fn parse_cond(text: &str) -> Result<Vec<Clause>, String> {
    text.split('|').map(parse_clause).collect()
}

pub(crate) fn parse_clause(text: &str) -> Result<Clause, String> {
    let mut c = Clause::default();
    for token in text.split_whitespace() {
        if token == "tc" {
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

/// The clauses of a valued rule: an optional condition and the value.
pub(crate) fn valued_clauses(text: &str) -> Vec<(Option<&str>, &str)> {
    text.split('|')
        .map(|clause| match clause.split_once(':') {
            Some((cond, value)) => (Some(cond), value.trim()),
            None => (None, clause.trim()),
        })
        .collect()
}

pub(crate) fn number(text: &str) -> Result<usize, String> {
    text.parse()
        .map_err(|_| format!("`{text}` is not a number"))
}

pub(crate) fn pair(text: &str, sep: &str) -> Result<(i64, i64), String> {
    let error = || format!("expected two numbers `a{sep}b`, got `{text}`");
    let (a, b) = text.split_once(sep).ok_or_else(error)?;
    let a = a.trim().parse().map_err(|_| error())?;
    let b = b.trim().parse().map_err(|_| error())?;
    Ok((a, b))
}

/// `usize` literal of a number.
pub(crate) fn number_lit(text: &str) -> Result<TokenStream, String> {
    let n = Literal::usize_suffixed(number(text)?);
    Ok(quote!(#n))
}

/// `(i64, i64)` literal of a pair.
pub(crate) fn pair_lit(text: &str, sep: &str) -> Result<TokenStream, String> {
    let (a, b) = pair(text, sep)?;
    let (a, b) = (Literal::i64_suffixed(a), Literal::i64_suffixed(b));
    Ok(quote!((#a, #b)))
}

/// Context of a condition: version and `tc`.
pub(crate) struct CondCx {
    pub(crate) v: usize,
    pub(crate) tc: Option<bool>,
}

impl CondCx {
    fn has_version(&self, c: &Clause) -> bool {
        c.versions.is_empty() || c.versions.iter().any(|(a, b)| (*a..=*b).contains(&self.v))
    }

    /// `None` if the clause cannot hold in this version and type, else its
    /// run-time test; an empty test always holds.
    fn clause(&self, c: &Clause) -> Result<Option<TokenStream>, String> {
        if !self.has_version(c) {
            return Ok(None);
        }
        if c.tc {
            match self.tc {
                None => return Err("`tc` needs a type with a type parameter".to_owned()),
                Some(false) => return Ok(None),
                Some(true) => {}
            }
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
        Ok(Some(join(&parts, &quote!(&&))))
    }

    /// `bool` expression of `required` or `forbidden`: whether it holds.
    pub(crate) fn flag(&self, text: Option<&str>) -> Result<TokenStream, String> {
        let Some(text) = text else {
            return Ok(quote!(false));
        };
        if text.is_empty() {
            return Ok(quote!(true));
        }
        let mut tests = Vec::new();
        for c in parse_cond(text)? {
            match self.clause(&c)? {
                None => {}
                Some(when) if when.is_empty() => return Ok(quote!(true)),
                // `&&` binds stronger than `||`.
                Some(when) => tests.push(when),
            }
        }
        Ok(if tests.is_empty() {
            quote!(false)
        } else {
            join(&tests, &quote!(||))
        })
    }

    /// `Option<T>` expression of a valued rule: `if t1 { Some(v1) } else if …
    /// else { fallback }`, ending at the first clause that always holds.
    pub(crate) fn valued(
        &self,
        text: Option<&str>,
        value: impl Fn(&str) -> Result<TokenStream, String>,
    ) -> Result<TokenStream, String> {
        let Some(text) = text else {
            return Ok(quote!(None));
        };
        let (mut tests, mut values) = (Vec::new(), Vec::new());
        let mut last = quote!(None);
        for (cond, v) in valued_clauses(text) {
            let v = value(v)?;
            let Some(cond) = cond else {
                last = quote!(Some(#v));
                continue;
            };
            match self.clause(&parse_clause(cond)?)? {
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
            return Ok(last);
        }
        Ok(quote!((#(if #tests { #values } else)* { #last })))
    }

    /// Whether a condition holds in every phase of `phases`.
    pub(crate) fn always(&self, text: Option<&str>, phases: &[String]) -> Result<bool, String> {
        let Some(text) = text else {
            return Ok(false);
        };
        if text.is_empty() {
            return Ok(true);
        }
        let clauses = parse_cond(text)?;
        Ok(phases.iter().all(|p| {
            clauses.iter().any(|c| {
                self.has_version(c)
                    && (!c.tc || self.tc == Some(true))
                    && (c.phases.is_empty() || c.phases.contains(p))
                    && !c.not_phases.contains(p)
            })
        }))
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
