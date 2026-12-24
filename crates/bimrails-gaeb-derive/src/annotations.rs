//! The `#[gaeb(...)]` annotations of fields and variants, and the table
//! entries (`crate::fields::Member`) made from them.

use darling::util::{Flag, Override};
use darling::{FromField, FromMeta, FromVariant};
use proc_macro2::TokenStream;
use quote::quote;
use syn::spanned::Spanned;
use syn::{Error, Result};

use crate::condition::{Cond, valued};

/// Where a field or variant exists.
#[derive(FromMeta)]
struct Place {
    only: Option<String>,
    since: Option<String>,
    until: Option<String>,
}

impl Place {
    fn cond(&self) -> std::result::Result<Cond, String> {
        let only = self.only.as_deref();
        only.map_or_else(|| Ok(Cond::always()), Cond::parse)?
            .during(self.since.as_deref(), self.until.as_deref())
    }
}

/// The annotations of a field.
#[derive(FromField)]
#[darling(attributes(gaeb))]
pub(crate) struct Field {
    pub(crate) ident: Option<syn::Ident>,
    pub(crate) ty: syn::Type,
    /// Elements down to the value, e.g. `Award/DP`, `RefItem/@IDRef`, `@ID`,
    /// or `.` for the element itself: its text, or the fields of a struct.
    pub(crate) path: Option<String>,
    /// The values are child elements by the names of the variants.
    children: Flag,
    role: Option<String>,
    /// White space around the text is kept.
    raw: Flag,
    /// The elements above the value are written without a value too.
    wrapper: Flag,
    /// Where a text is written without elements.
    plain: Option<String>,
    #[darling(flatten)]
    place: Place,
    required: Option<Override<String>>,
    forbidden: Option<String>,
    min: Option<String>,
    max: Option<String>,
    max_len: Option<String>,
    format: Option<String>,
    digits: Option<String>,
    range: Option<String>,
    values: Option<String>,
    requires: Option<String>,
    either: Option<String>,
    excludes: Option<String>,
}

/// The annotations of a variant.
#[derive(FromVariant)]
#[darling(attributes(gaeb))]
pub(crate) struct Variant {
    pub(crate) ident: syn::Ident,
    pub(crate) fields: darling::ast::Fields<syn::Type>,
    /// Element of a variant of a choice.
    pub(crate) path: Option<String>,
    role: Option<String>,
    #[darling(default)]
    wrapper: Flag,
    format: Option<String>,
    /// Text of a variant of a value list.
    pub(crate) value: Option<String>,
    /// The variant takes all other texts; they are written where the
    /// condition holds.
    pub(crate) other: Option<Override<String>>,
    /// The variant that stands for this one where it may not be written.
    pub(crate) instead: Option<String>,
    #[darling(flatten)]
    place: Place,
    forbidden: Option<String>,
}

type Tokens = std::result::Result<TokenStream, String>;

/// The names of a path.
fn path(text: &str) -> TokenStream {
    let names = text.split('/');
    quote!(&[#(#names),*])
}

fn number(text: &str) -> Tokens {
    let n: usize = text
        .parse()
        .map_err(|_| format!("`{text}` is not a number"))?;
    Ok(quote!(#n))
}

/// The variant of `crate::datatypes::Format` in snake case.
fn format(text: &str) -> Tokens {
    let mut name = String::new();
    for word in text.split('_') {
        let mut chars = word.chars();
        name.extend(chars.next().map(|c| c.to_ascii_uppercase()));
        name.extend(chars);
    }
    let name: syn::Ident =
        syn::parse_str(&name).map_err(|_| format!("`{text}` is not a format"))?;
    Ok(quote!(crate::datatypes::Format::#name))
}

/// Total and fraction digits `a,b`.
fn digits(text: &str) -> Tokens {
    let (total, fraction) = text
        .split_once(',')
        .ok_or_else(|| format!("expected two numbers `a,b`, got `{text}`"))?;
    let (total, fraction) = (number(total)?, number(fraction)?);
    Ok(quote!((#total, #fraction)))
}

/// A range `a..b`, or `a..` without upper end.
fn range(text: &str) -> Tokens {
    let error = || format!("expected a range `a..b` or `a..`, got `{text}`");
    let (from, to) = text.split_once("..").ok_or_else(error)?;
    let from: i64 = from.parse().map_err(|_| error())?;
    if to.is_empty() {
        return Ok(quote!((#from, None)));
    }
    let to: i64 = to.parse().map_err(|_| error())?;
    Ok(quote!((#from, Some(#to))))
}

/// Allowed texts, separated by spaces.
fn words(text: &str) -> TokenStream {
    let words = text.split_whitespace();
    quote!(&[#(#words),*])
}

fn cond(text: Option<&str>) -> std::result::Result<Cond, String> {
    text.map_or(Ok(Cond::default()), Cond::parse)
}

impl Field {
    /// The table entry; `names` are the names of all fields.
    pub(crate) fn member(&self, names: &[String]) -> Result<TokenStream> {
        let span = self.ident.as_ref().map_or(self.ty.span(), Spanned::span);
        self.tokens(names).map_err(|e| Error::new(span, e))
    }

    fn tokens(&self, names: &[String]) -> Tokens {
        if self.path.is_some() == self.children.is_present() {
            return Err("expected `path` or `children`".to_owned());
        }
        let path = valued(self.path.as_deref(), |t| Ok(path(t)))?;
        let role = valued(self.role.as_deref(), |t| Ok(quote!(#t)))?;
        let (raw, wrapper) = (self.raw.is_present(), self.wrapper.is_present());
        let plain = cond(self.plain.as_deref())?;
        let only = self.place.cond()?;
        let required = match &self.required {
            Some(Override::Inherit) => Cond::always(),
            Some(Override::Explicit(text)) => Cond::parse(text)?,
            None => Cond::default(),
        };
        let forbidden = cond(self.forbidden.as_deref())?;
        let min = valued(self.min.as_deref(), number)?;
        let max = valued(self.max.as_deref(), number)?;
        let max_len = valued(self.max_len.as_deref(), number)?;
        let format = valued(self.format.as_deref(), format)?;
        let digits = valued(self.digits.as_deref(), digits)?;
        let range = valued(self.range.as_deref(), range)?;
        let values = valued(self.values.as_deref(), |t| Ok(words(t)))?;
        let links = self.links(names)?;
        let ty = &self.ty;
        let value = quote!(<#ty as crate::fields::ReadField>);
        Ok(quote!(crate::fields::Member {
            path: #path,
            role: #role,
            raw: #raw,
            wrapper: #wrapper,
            plain: #plain,
            present: <#value::Value as crate::fields::Read>::present,
            variants: <#value::Value as crate::fields::Read>::members,
            holds: #value::HOLDS,
            rules: crate::rules::Rules {
                only: #only,
                required: #required,
                forbidden: #forbidden,
                min: #min,
                max: #max,
                max_len: #max_len,
                format: #format,
                digits: #digits,
                range: #range,
                values: #values,
                links: &[#(#links),*],
            },
        }))
    }

    /// The links to other fields: parts separated by `;` with an optional
    /// condition in front, and field names separated by `|` of which one is
    /// enough. `excludes` names fields separated by spaces.
    fn links(&self, names: &[String]) -> std::result::Result<Vec<TokenStream>, String> {
        let mut links = Vec::new();
        for (kind, text) in [
            (quote!(Requires), &self.requires),
            (quote!(Either), &self.either),
            (quote!(Excludes), &self.excludes),
        ] {
            for part in text.iter().flat_map(|t| t.split(';')) {
                let (when, others) = match part.split_once(": ") {
                    Some((when, others)) => (Cond::parse(when)?, others),
                    None => (Cond::always(), part),
                };
                let others = others.split(['|', ' ']).filter(|name| !name.is_empty());
                let index = |name| {
                    let found = names.iter().position(|n| n == name);
                    found.ok_or_else(|| format!("unknown field `{name}`"))
                };
                let others = others
                    .map(index)
                    .collect::<std::result::Result<Vec<_>, _>>()?;
                links.push(quote!(crate::rules::Link {
                    kind: crate::rules::LinkKind::#kind,
                    when: #when,
                    others: &[#(#others),*],
                }));
            }
        }
        Ok(links)
    }
}

impl Variant {
    /// The type of the variant's value; none for a unit variant.
    pub(crate) fn ty(&self) -> Option<&syn::Type> {
        self.fields.fields.first()
    }

    /// The table entry of a variant of a choice.
    pub(crate) fn member(&self) -> Result<TokenStream> {
        self.member_tokens()
            .map_err(|e| Error::new(self.ident.span(), e))
    }

    fn member_tokens(&self) -> Tokens {
        if self.path.is_none() || self.fields.fields.len() > 1 {
            return Err("expected `path` and at most one value".to_owned());
        }
        let path = valued(self.path.as_deref(), |t| Ok(path(t)))?;
        let role = valued(self.role.as_deref(), |t| Ok(quote!(#t)))?;
        let wrapper = self.wrapper.is_present();
        let format = valued(self.format.as_deref(), format)?;
        let only = self.place.cond()?;
        let forbidden = cond(self.forbidden.as_deref())?;
        Ok(quote!(crate::fields::Member {
            path: #path,
            role: #role,
            wrapper: #wrapper,
            holds: crate::fields::Holds::Variant,
            rules: crate::rules::Rules {
                format: #format,
                only: #only,
                forbidden: #forbidden,
                ..crate::rules::Rules::NONE
            },
            ..crate::fields::Member::NEW
        }))
    }

    /// The variant of the annotation `instead`.
    pub(crate) fn substitute(&self) -> Result<Option<syn::Ident>> {
        let name = self.instead.as_deref();
        name.map(|name| {
            syn::parse_str(name).map_err(|_| {
                let message = format!("`{name}` is not a variant");
                Error::new(self.ident.span(), message)
            })
        })
        .transpose()
    }

    /// Where the text of a variant of a value list may be written.
    pub(crate) fn allowed(&self) -> Result<Cond> {
        if self.forbidden.is_some() {
            let message = "`forbidden` is for elements; use `only`, `since` or `until`";
            return Err(Error::new(self.ident.span(), message));
        }
        let cond = match &self.other {
            Some(Override::Inherit) => Ok(Cond::default()),
            Some(Override::Explicit(text)) => Cond::parse(text),
            None => self.place.cond(),
        };
        cond.map_err(|e| Error::new(self.ident.span(), e))
    }
}
