//! The `#[gaeb(...)]` annotations of types, fields and variants, and the table
//! entries made from them: a `crate::rules::Member` for the meaning and a
//! `crate::xml::binding::Binding` for the location in the XML.

use darling::util::{Flag, Override};
use darling::{FromDeriveInput, FromField, FromMeta, FromVariant, ast};
use proc_macro2::{Literal, Span, TokenStream};
use quote::{format_ident, quote, quote_spanned};
use syn::spanned::Spanned;
use syn::{Error, Ident};

use crate::condition::{Cond, valued};

/// Where a field or variant exists: the condition `only`, optionally limited to
/// the versions from `since` to `until`.
#[derive(FromMeta)]
struct Place {
    only: Option<String>,
    since: Option<String>,
    until: Option<String>,
}

impl Place {
    fn cond(&self) -> Result<Cond, String> {
        let only = self.only.as_deref();
        only.map_or_else(|| Ok(Cond::always()), Cond::parse)?
            .during(self.since.as_deref(), self.until.as_deref())
    }
}

/// The annotations of a type.
#[derive(FromDeriveInput)]
#[darling(attributes(gaeb), supports(struct_named, enum_unit, enum_newtype))]
pub(crate) struct Container {
    pub(crate) ident: syn::Ident,
    pub(crate) data: ast::Data<Variant, Field>,
    /// Root element, if the type is a whole document.
    pub(crate) root: Option<String>,
    /// Namespace of the document; can have conditions.
    namespace: Option<String>,
    /// The elements that hold the texts of a value list with `texts`, separated
    /// by spaces.
    pub(crate) elements: Option<String>,
    /// The API names the values of a value list by their variants instead of the texts in
    /// the file: `call order` stands for `CallOrder`. `name` at a variant sets another one.
    pub(crate) names: Flag,
    /// A condition and the names of the only fields or variants that are allowed where
    /// it holds, e.g. `31: id number`. It is short for `forbidden` on all others.
    /// Several are separated by `|`.
    fields: Option<String>,
}

impl Container {
    pub(crate) fn namespace(&self) -> Tokens {
        valued(self.namespace.as_deref(), |t| Ok(quote!(#t)))
    }

    /// The condition from `fields` under which the field or variant `name` is not
    /// allowed. `names` are the names of all of them.
    fn forbidden(&self, name: &str, names: &[String]) -> Result<Cond, String> {
        let Some(fields) = &self.fields else {
            return Ok(Cond::default());
        };
        fields.split('|').try_fold(Cond::default(), |cond, list| {
            let (when, fields) = list.split_once(": ").ok_or("expected a condition")?;
            let fields: Vec<_> = fields.split_whitespace().collect();
            if let Some(unknown) = fields.iter().find(|f| !names.iter().any(|n| n == *f)) {
                return Err(format!("`fields` has the unknown name `{unknown}`"));
            }
            Ok(if fields.contains(&name) {
                cond
            } else {
                cond.or(Cond::parse(when)?)
            })
        })
    }
}

/// The annotations of a field.
#[derive(FromField)]
#[darling(attributes(gaeb))]
pub(crate) struct Field {
    pub(crate) ident: Option<syn::Ident>,
    pub(crate) ty: syn::Type,
    /// Elements that lead to the value, e.g. `Award/DP`, `RefItem/@IDRef` or
    /// `@ID`. `.` stands for the element itself: its text, or the fields of a
    /// struct. With `*`, the values are the children, named by their variants.
    /// Only a calculated value can have none; it is not in the XML.
    path: Option<String>,
    /// Name for the use of the value here, e.g. `formatted`. Conditions inside
    /// the value test it with `@formatted`.
    role: Option<String>,
    /// White space around the text is kept.
    raw: Flag,
    /// The elements above the value are written even without a value.
    wrapper: Flag,
    /// The text belongs to another field, which writes it. This one only says how.
    shared: Flag,
    /// Name of the element in front of which the value is written, if there is
    /// one. Otherwise the elements have the order of the fields.
    before: Option<String>,
    /// Condition under which the text is written without elements inside it.
    plain: Option<String>,
    #[darling(flatten)]
    place: Place,
    /// Condition under which the field is not allowed, although the version has
    /// it. `Document::convert` checks it for documents of 3.1 with the rules of 3.2 too,
    /// see `Cx::phases_of` in the module `rules` of the library.
    forbidden: Option<String>,
    /// The allowed texts, separated by spaces.
    values: Option<String>,
    /// How the text has to look, e.g. `text 40` or `decimal 11 3`; see [`format`].
    format: Option<String>,
    /// Without this field, the file is invalid; optionally only under a condition.
    required: Option<Override<String>>,
    /// Condition under which the bidder has to give the value, although the file is
    /// valid without it.
    expected: Option<String>,
    /// No two values in a bill of quantities may be the same. GAEB requires it, but its
    /// schemas cannot express it. Only for a calculated text.
    unique: Flag,
    /// How many values are allowed at most, e.g. `3` or `3.1: 1`.
    most: Option<String>,
    /// The struct makes no sense without this field; optionally only under a
    /// condition. If a conversion has to leave out the field, or loses all
    /// references in it, it leaves out the whole struct, which must be in an
    /// `Option` or `Vec`.
    essential: Option<Override<String>>,
    /// Fields of which one must have a value if this one has; for the syntax see
    /// [`links`](Self::links).
    requires: Option<String>,
    /// Fields that must not have a value if this one has; same syntax.
    excludes: Option<String>,
}

/// The annotations of a variant.
#[derive(FromVariant)]
#[darling(attributes(gaeb))]
pub(crate) struct Variant {
    pub(crate) ident: syn::Ident,
    pub(crate) fields: ast::Fields<syn::Type>,
    /// Element of a variant of a choice; same syntax as the path of a field. In
    /// `MastAgrItems/HourItem`, the first element only groups values: neighbouring ones
    /// share it, and the groups are not kept.
    pub(crate) path: Option<String>,
    /// Same as the role of a field.
    role: Option<String>,
    /// Same as the format of a field.
    format: Option<String>,
    wrapper: Flag,
    /// A text without an element is read as this variant.
    bare: Flag,
    /// Text of a variant of a value list. Conditions can give it other texts, e.g.
    /// `@file: jpeg | image/jpeg`; the last one is the text in the API.
    pub(crate) value: Option<String>,
    /// Texts of the variant if the list is spread over several `elements`, separated
    /// by spaces. They can have conditions like `value`.
    texts: Option<String>,
    /// The name in the API if it does not follow from that of the variant; see `names` of
    /// the type.
    name: Option<String>,
    /// Another text that is read as this variant; with `texts`, of the first
    /// element.
    pub(crate) alias: Option<String>,
    /// The variant takes every text that no other variant has. The text may be
    /// written where the condition holds.
    pub(crate) other: Option<Override<String>>,
    /// The variant to use instead where this one is not allowed.
    pub(crate) instead: Option<syn::Ident>,
    #[darling(flatten)]
    place: Place,
    /// Condition under which the variant of a choice is not allowed, as for a
    /// field.
    forbidden: Option<String>,
}

pub(crate) type Tokens = Result<TokenStream, String>;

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

/// The `crate::format::Format` for its name and numbers, e.g. `Text(40)` for `text 40`.
/// The compiler checks them and reports a mistake at `span`.
fn format(text: &str, span: Span) -> Tokens {
    let mut words = text.split_whitespace();
    let name = words.next().ok_or("expected a format")?;
    let numbers = words.map(|word| word.parse().map(Literal::i64_unsuffixed));
    let numbers: Result<Vec<_>, _> = numbers.collect();
    let numbers = numbers.map_err(|_| format!("`{text}` has something else than numbers"))?;
    let (first, rest) = name.split_at(1);
    let name = format_ident!("{}{rest}", first.to_uppercase(), span = span);
    let numbers = (!numbers.is_empty()).then(|| quote_spanned!(span=> (#(#numbers),*)));
    Ok(quote_spanned!(span=> crate::format::Format::#name #numbers))
}

fn cond(text: Option<&str>) -> Result<Cond, String> {
    text.map_or(Ok(Cond::default()), Cond::parse)
}

/// The condition of an annotation that always holds if it has none.
fn flag(annotation: Option<&Override<String>>) -> Result<Cond, String> {
    match annotation {
        Some(Override::Inherit) => Ok(Cond::always()),
        Some(Override::Explicit(text)) => Cond::parse(text),
        None => Ok(Cond::default()),
    }
}

/// Whether the type has this name, without its module and arguments.
fn is_named(ty: Option<&syn::Type>, name: &str) -> bool {
    let Some(syn::Type::Path(ty)) = ty else {
        return false;
    };
    ty.path.segments.last().is_some_and(|it| it.ident == name)
}

/// The table entries of a field or variant.
pub(crate) struct Entry {
    pub(crate) member: TokenStream,
    pub(crate) binding: TokenStream,
}

impl Field {
    /// Makes the table entries. `names` are the names of all fields.
    pub(crate) fn entry(&self, container: &Container, names: &[String]) -> syn::Result<Entry> {
        let span = self.ident.as_ref().map_or(self.ty.span(), Spanned::span);
        if self.path.is_none() && !is_named(Some(&self.ty), "Computed") {
            return Err(Error::new(span, "expected `path`"));
        }
        let member = self.member(container, names, span);
        let member = member.map_err(|e| Error::new(span, e))?;
        let binding = self.binding().map_err(|e| Error::new(span, e))?;
        Ok(Entry { member, binding })
    }

    fn member(&self, container: &Container, names: &[String], span: Span) -> Tokens {
        let name = self.ident.as_ref().map(ToString::to_string);
        let (ty, name) = (&self.ty, name.unwrap_or_default());
        let inline = valued(self.path.as_deref(), |t| {
            let is_inline = t.ends_with(['.', '*']);
            Ok(quote!(#is_inline))
        })?;
        let role = valued(self.role.as_deref(), |t| Ok(quote!(#t)))?;
        let only = self.place.cond()?;
        let forbidden = cond(self.forbidden.as_deref())?.or(container.forbidden(&name, names)?);
        let values = valued(self.values.as_deref(), |t| Ok(words(t)))?;
        let most = valued(self.most.as_deref(), |t| {
            let most: usize = t.parse().map_err(|_| format!("`{t}` is not a number"))?;
            Ok(quote!(#most))
        })?;
        let format = valued(self.format.as_deref(), |t| format(t, span))?;
        let required = flag(self.required.as_ref())?;
        let expected = cond(self.expected.as_deref())?;
        let plain = cond(self.plain.as_deref())?;
        let unique = self.unique.is_present();
        let essential = flag(self.essential.as_ref())?;
        let links = self.links(names)?;
        Ok(quote!(crate::rules::Member {
            name: #name,
            inline: #inline,
            role: #role,
            holds: <#ty as crate::node::Field>::HOLDS,
            only: #only,
            forbidden: #forbidden,
            values: #values,
            format: #format,
            required: #required,
            expected: #expected,
            plain: #plain,
            unique: #unique,
            most: #most,
            essential: #essential,
            links: &[#(#links),*],
        }))
    }

    fn binding(&self) -> Tokens {
        let path = valued(self.path.as_deref(), |t| Ok(path(t)))?;
        let (raw, wrapper) = (self.raw.is_present(), self.wrapper.is_present());
        let shared = self.shared.is_present();
        let before = valued(self.before.as_deref(), |t| Ok(quote!(#t)))?;
        let ty = &self.ty;
        let value = quote!(<#ty as crate::xml::read::ReadField>::Value);
        Ok(quote! {
            path: #path,
            raw: #raw,
            wrapper: #wrapper,
            shared: #shared,
            before: #before,
            bare: false,
            variants: || <#value as crate::xml::binding::Bindings>::BINDINGS,
        })
    }

    /// The dependencies on other fields. Parts are separated by `;` and can
    /// start with a condition. In each part, field names are separated by `|`
    /// or spaces. For `requires` one of them is enough; `excludes` applies to
    /// all.
    fn links(&self, names: &[String]) -> Result<Vec<TokenStream>, String> {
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
                let others = others.map(index).collect::<Result<Vec<_>, _>>()?;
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

/// The words of an identifier, e.g. `document kind` for `DocumentKind`.
pub(crate) fn spaced(ident: &Ident) -> String {
    let ident = ident.to_string();
    let words = ident.chars().flat_map(|c| {
        let space = c.is_uppercase().then_some(' ');
        space.into_iter().chain(c.to_lowercase())
    });
    words.collect::<String>().trim().to_owned()
}

impl Variant {
    /// The name in the API: the words of the identifier, unless it is given.
    pub(crate) fn name(&self) -> String {
        self.name.clone().unwrap_or_else(|| spaced(&self.ident))
    }

    /// The type of the variant's value; none for a unit variant.
    pub(crate) fn ty(&self) -> Option<&syn::Type> {
        self.fields.fields.first()
    }

    /// Whether the value is in a `Box`.
    pub(crate) fn is_boxed(&self) -> bool {
        is_named(self.ty(), "Box")
    }

    /// The type of a variant whose value is the whole content of an element.
    /// Such a variant has no element of its own.
    pub(crate) fn content(&self) -> Option<&syn::Type> {
        let path = self.path.as_deref().unwrap_or_default();
        self.ty().filter(|_| path.ends_with('*'))
    }

    /// Makes the table entries of a variant of a choice. `names` are the names of all
    /// variants.
    pub(crate) fn entry(&self, container: &Container, names: &[String]) -> syn::Result<Entry> {
        let error = |e| Error::new(self.ident.span(), e);
        if self.path.is_none() {
            return Err(error("expected `path`".to_owned()));
        }
        let member = self.member(container, names).map_err(error)?;
        let binding = self.binding().map_err(error)?;
        Ok(Entry { member, binding })
    }

    fn member(&self, container: &Container, names: &[String]) -> Tokens {
        let name = self.ident.to_string();
        let role = valued(self.role.as_deref(), |t| Ok(quote!(#t)))?;
        let holds = self.content().map_or_else(
            || quote!(crate::rules::Holds::Variant),
            |ty| quote!(<#ty as crate::node::Field>::HOLDS),
        );
        let only = self.place.cond()?;
        let forbidden = cond(self.forbidden.as_deref())?.or(container.forbidden(&name, names)?);
        let format = valued(self.format.as_deref(), |t| format(t, self.ident.span()))?;
        // A `wrapper` without a text says that there is no value yet.
        let is_required = self.content().is_none() && !self.wrapper.is_present();
        let required = is_required.then(Cond::always).unwrap_or_default();
        Ok(quote!(crate::rules::Member {
            name: #name,
            inline: &[],
            role: #role,
            holds: #holds,
            only: #only,
            forbidden: #forbidden,
            values: &[],
            format: #format,
            required: #required,
            expected: &[],
            plain: &[],
            most: &[],
            unique: false,
            essential: &[],
            links: &[],
        }))
    }

    fn binding(&self) -> Tokens {
        let path = valued(self.path.as_deref(), |t| Ok(path(t)))?;
        let (wrapper, bare) = (self.wrapper.is_present(), self.bare.is_present());
        let variants = self.content().map_or_else(
            || quote!(|| &[]),
            |ty| {
                let value = quote!(<#ty as crate::xml::read::ReadField>::Value);
                quote!(|| <#value as crate::xml::binding::Bindings>::BINDINGS)
            },
        );
        Ok(quote! {
            path: #path,
            raw: false,
            wrapper: #wrapper,
            shared: false,
            before: &[],
            bare: #bare,
            variants: #variants,
        })
    }

    /// The texts of a variant of a value list: a table with their conditions, and a
    /// plain list. The last text applies where no condition holds.
    pub(crate) fn texts_by_place(&self) -> syn::Result<Option<(TokenStream, Vec<String>)>> {
        let Some(value) = self.value.as_ref().or(self.texts.as_ref()) else {
            return Ok(None);
        };
        let rule = valued(Some(value), |text| Ok(quote!(#text)));
        let rule = rule.map_err(|e| Error::new(self.ident.span(), e))?;
        let texts = value.split('|').map(|part| {
            let text = part.split_once(": ").map_or(part, |(_, text)| text);
            text.trim().to_owned()
        });
        Ok(Some((rule, texts.collect())))
    }

    /// Where the text of a variant of a value list may be written.
    pub(crate) fn allowed(&self) -> syn::Result<Cond> {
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
