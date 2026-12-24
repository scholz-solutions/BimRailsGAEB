//! The `#[gaeb(...)]` annotations of types, fields and variants, and the table
//! entries made from them: a `crate::rules::Member` for what they say about the
//! meaning, and a `crate::xml::binding::Binding` for the place in the XML.

use darling::util::{Flag, Override};
use darling::{FromDeriveInput, FromField, FromMeta, FromVariant};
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

/// The annotations of a type.
#[derive(FromDeriveInput)]
#[darling(attributes(gaeb))]
pub(crate) struct Container {
    /// The type is a whole document with this root element.
    pub(crate) root: Option<String>,
    /// The namespace of the document, with conditions.
    namespace: Option<String>,
    /// The type is a value list whose texts are in these elements, separated by
    /// spaces.
    pub(crate) elements: Option<String>,
}

impl Container {
    pub(crate) fn namespace(&self) -> Tokens {
        valued(self.namespace.as_deref(), |t| Ok(quote!(#t)))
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
    /// With `*` the values are the children by the names of their variants.
    path: String,
    role: Option<String>,
    /// White space around the text is kept.
    raw: Flag,
    /// The elements above the value are written without a value too.
    wrapper: Flag,
    /// Where a text is written without elements.
    plain: Option<String>,
    #[darling(flatten)]
    place: Place,
    forbidden: Option<String>,
    values: Option<String>,
    requires: Option<String>,
    excludes: Option<String>,
}

/// The annotations of a variant.
#[derive(FromVariant)]
#[darling(attributes(gaeb))]
pub(crate) struct Variant {
    pub(crate) ident: syn::Ident,
    pub(crate) fields: darling::ast::Fields<syn::Type>,
    /// Element of a variant of a choice, like the path of a field.
    pub(crate) path: Option<String>,
    role: Option<String>,
    #[darling(default)]
    wrapper: Flag,
    /// A text without an element is this variant.
    #[darling(default)]
    bare: Flag,
    /// Text of a variant of a value list.
    pub(crate) value: Option<String>,
    /// The same for a list whose texts are in several `elements`.
    pub(crate) texts: Option<String>,
    /// Another first text that is read as this variant.
    pub(crate) alias: Option<String>,
    /// The variant takes all other texts; they are written where the
    /// condition holds.
    pub(crate) other: Option<Override<String>>,
    /// The variant that stands for this one where it may not be written.
    pub(crate) instead: Option<String>,
    #[darling(flatten)]
    place: Place,
    forbidden: Option<String>,
}

pub(crate) type Tokens = std::result::Result<TokenStream, String>;

/// The names of a path.
fn path(text: &str) -> TokenStream {
    let names = text.split('/');
    quote!(&[#(#names),*])
}

/// Words separated by spaces.
pub(crate) fn words(text: &str) -> TokenStream {
    let words = text.split_whitespace();
    quote!(&[#(#words),*])
}

fn cond(text: Option<&str>) -> std::result::Result<Cond, String> {
    text.map_or(Ok(Cond::default()), Cond::parse)
}

/// The two table entries of a field or variant.
pub(crate) struct Entry {
    pub(crate) member: TokenStream,
    pub(crate) binding: TokenStream,
}

impl Field {
    /// The table entries; `names` are the names of all fields.
    pub(crate) fn entry(&self, names: &[String]) -> Result<Entry> {
        let span = self.ident.as_ref().map_or(self.ty.span(), Spanned::span);
        let member = self.member(names).map_err(|e| Error::new(span, e))?;
        let binding = self.binding().map_err(|e| Error::new(span, e))?;
        Ok(Entry { member, binding })
    }

    fn member(&self, names: &[String]) -> Tokens {
        let (ty, name) = (&self.ty, self.ident.as_ref().map(ToString::to_string));
        let inline = self.path.ends_with(['.', '*']);
        let role = valued(self.role.as_deref(), |t| Ok(quote!(#t)))?;
        let only = self.place.cond()?;
        let forbidden = cond(self.forbidden.as_deref())?;
        let values = valued(self.values.as_deref(), |t| Ok(words(t)))?;
        let links = self.links(names)?;
        Ok(quote!(crate::rules::Member {
            name: #name,
            inline: #inline,
            role: #role,
            holds: <#ty as crate::node::Field>::HOLDS,
            rules: crate::rules::Rules {
                only: #only,
                forbidden: #forbidden,
                values: #values,
                links: &[#(#links),*],
            },
        }))
    }

    fn binding(&self) -> Tokens {
        let path = valued(Some(&self.path), |t| Ok(path(t)))?;
        let (raw, wrapper) = (self.raw.is_present(), self.wrapper.is_present());
        let plain = cond(self.plain.as_deref())?;
        let ty = &self.ty;
        let value = quote!(<#ty as crate::xml::read::ReadField>::Value);
        Ok(quote! {
            path: #path,
            raw: #raw,
            wrapper: #wrapper,
            plain: #plain,
            bare: false,
            present: <#value as crate::xml::read::Read>::present,
            variants: <#value as crate::xml::binding::Bindings>::bindings,
        })
    }

    /// The links to other fields: parts separated by `;` with an optional
    /// condition in front, and field names separated by `|` of which one is
    /// enough. `excludes` names fields separated by spaces.
    fn links(&self, names: &[String]) -> std::result::Result<Vec<TokenStream>, String> {
        let mut links = Vec::new();
        for (kind, text) in [
            (quote!(Requires), &self.requires),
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

    /// Whether the value is in a box, so that a small one needs less space.
    pub(crate) fn is_boxed(&self) -> bool {
        let Some(syn::Type::Path(ty)) = self.ty() else {
            return false;
        };
        ty.path.segments.last().is_some_and(|it| it.ident == "Box")
    }

    /// The type of a variant that holds all values of an element, and is no
    /// element of its own.
    pub(crate) fn content(&self) -> Option<&syn::Type> {
        let path = self.path.as_deref().unwrap_or_default();
        self.ty().filter(|_| path.ends_with('*'))
    }

    /// The table entries of a variant of a choice.
    pub(crate) fn entry(&self) -> Result<Entry> {
        let error = |e| Error::new(self.ident.span(), e);
        if self.path.is_none() || self.fields.fields.len() > 1 {
            return Err(error("expected `path` and at most one value".to_owned()));
        }
        let member = self.member().map_err(error)?;
        let binding = self.binding().map_err(error)?;
        Ok(Entry { member, binding })
    }

    fn member(&self) -> Tokens {
        let name = self.ident.to_string();
        let role = valued(self.role.as_deref(), |t| Ok(quote!(#t)))?;
        let holds = self.content().map_or_else(
            || quote!(crate::rules::Holds::Variant),
            |ty| quote!(<#ty as crate::node::Field>::HOLDS),
        );
        let only = self.place.cond()?;
        let forbidden = cond(self.forbidden.as_deref())?;
        Ok(quote!(crate::rules::Member {
            name: #name,
            inline: false,
            role: #role,
            holds: #holds,
            rules: crate::rules::Rules {
                only: #only,
                forbidden: #forbidden,
                values: &[],
                links: &[],
            },
        }))
    }

    fn binding(&self) -> Tokens {
        let path = valued(self.path.as_deref(), |t| Ok(path(t)))?;
        let (wrapper, bare) = (self.wrapper.is_present(), self.bare.is_present());
        let variants = self.content().map_or_else(
            || quote!(|| &[]),
            |ty| {
                let value = quote!(<#ty as crate::xml::read::ReadField>::Value);
                quote!(<#value as crate::xml::binding::Bindings>::bindings)
            },
        );
        Ok(quote! {
            path: #path,
            raw: false,
            wrapper: #wrapper,
            plain: &[],
            bare: #bare,
            present: |_, _| true,
            variants: #variants,
        })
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
