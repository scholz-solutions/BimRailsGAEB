//! Reading the `#[gaeb(...)]` annotations of the model and checking them.

use std::collections::BTreeMap;
use std::fmt;

use darling::util::{Flag, Override};
use darling::{FromDeriveInput, FromField, FromVariant};
use proc_macro2::Span;
use syn::spanned::Spanned;

use crate::condition::{self, Cond, Valued, Versions};
use crate::{Error, Res};

/// Place of an annotation: file, line and column.
#[derive(Clone, Debug)]
pub(crate) struct Loc {
    file: String,
    line: usize,
    column: usize,
}

impl Loc {
    fn of(file: &str, span: Span) -> Self {
        let start = span.start();
        Self {
            file: file.to_owned(),
            line: start.line,
            column: start.column + 1,
        }
    }
}

impl fmt::Display for Loc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}", self.file, self.line, self.column)
    }
}

#[derive(FromField)]
#[darling(attributes(gaeb))]
struct FieldAnn {
    ident: Option<syn::Ident>,
    ty: syn::Type,
    path: Option<String>,
    attr: Option<String>,
    text: Flag,
    raw: Flag,
    children: Flag,
    one_of: Flag,
    flatten: Flag,
    since: Option<String>,
    until: Option<String>,
    required: Option<Override<String>>,
    forbidden: Option<String>,
    min: Option<syn::Lit>,
    max: Option<syn::Lit>,
    max_len: Option<syn::Lit>,
    format: Option<String>,
    digits: Option<String>,
    range: Option<String>,
    requires: Option<String>,
    excludes: Option<String>,
    either: Option<String>,
    values: Option<String>,
    plain: Option<String>,
}

#[derive(FromVariant)]
#[darling(attributes(gaeb))]
struct VariantAnn {
    name: Option<String>,
    value: Option<String>,
    path: Option<String>,
    other: Option<Override<String>>,
    #[darling(default)]
    delegate: bool,
    since: Option<String>,
    until: Option<String>,
    forbidden: Option<String>,
}

#[derive(FromDeriveInput)]
#[darling(attributes(gaeb), forward_attrs(allow, doc))]
struct TypeAnn {
    name: Option<String>,
    #[darling(default)]
    choice: bool,
    #[darling(default)]
    one_of: bool,
}

/// A type of the model as written.
#[derive(Clone, Debug)]
pub(crate) enum Ty {
    Str,
    Param,
    Named(String, Option<Box<Ty>>),
    Opt(Box<Ty>),
    Vec(Box<Ty>),
}

/// Where a field lives in the XML.
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Map {
    Element(String),
    /// Attribute; `raw` keeps white space.
    Attr {
        name: String,
        raw: bool,
    },
    /// The element's own text; `raw` keeps white space.
    Text {
        raw: bool,
    },
    Children,
    OneOf(String),
    /// The fields of a struct inline, below the path.
    Flatten(String),
}

/// How a field depends on other fields of its struct.
#[derive(Clone, Copy)]
pub(crate) enum LinkKind {
    /// One of the others is present too.
    Requires,
    /// This or one of the others is present.
    Either,
    /// The other is not present too.
    Excludes,
}

/// A link of a field to other fields, where `when` holds.
pub(crate) struct Link {
    pub(crate) kind: LinkKind,
    pub(crate) when: Cond,
    pub(crate) others: Vec<String>,
}

pub(crate) struct FieldDef {
    pub(crate) loc: Loc,
    pub(crate) ident: String,
    pub(crate) ty: Ty,
    pub(crate) map: Map,
    pub(crate) span: Versions,
    pub(crate) required: Cond,
    pub(crate) forbidden: Cond,
    pub(crate) min: Valued<usize>,
    pub(crate) max: Valued<usize>,
    pub(crate) max_len: Valued<usize>,
    /// One of [`FORMATS`].
    pub(crate) format: Valued<String>,
    pub(crate) digits: Valued<(usize, usize)>,
    pub(crate) range: Valued<(i64, Option<i64>)>,
    pub(crate) values: Valued<Vec<String>>,
    pub(crate) links: Vec<Link>,
    /// Versions in which the struct is written as plain text.
    pub(crate) plain: Cond,
}

impl FieldDef {
    /// Path or attribute name.
    pub(crate) fn name(&self) -> &str {
        match &self.map {
            Map::Element(n) | Map::Attr { name: n, .. } | Map::OneOf(n) | Map::Flatten(n) => n,
            Map::Text { .. } | Map::Children => "",
        }
    }

    /// Name in errors: path, or `@` and attribute name.
    pub(crate) fn label(&self) -> String {
        match &self.map {
            Map::Attr { name, .. } => format!("@{name}"),
            _ => self.name().to_owned(),
        }
    }
}

pub(crate) struct VarDef {
    pub(crate) loc: Loc,
    pub(crate) ident: String,
    pub(crate) ty: Option<Ty>,
    pub(crate) name: Option<String>,
    pub(crate) value: Option<String>,
    pub(crate) path: Option<String>,
    /// `other` variant; it is written where the condition holds.
    pub(crate) other: Option<Cond>,
    pub(crate) delegate: bool,
    pub(crate) span: Versions,
    pub(crate) forbidden: Cond,
}

pub(crate) enum Kind {
    Struct(Vec<FieldDef>),
    Choice(Vec<VarDef>),
    OneOf(Vec<VarDef>),
    Value(Vec<VarDef>),
}

pub(crate) struct TypeDef {
    pub(crate) loc: Loc,
    pub(crate) name: String,
    pub(crate) param: Option<String>,
    pub(crate) default_arg: Option<String>,
    pub(crate) elem_name: Option<String>,
    pub(crate) kind: Kind,
}

/// All annotated types of the model.
pub(crate) struct Model {
    pub(crate) types: BTreeMap<String, TypeDef>,
}

fn has_gaeb_derive(attrs: &[syn::Attribute]) -> bool {
    attrs
        .iter()
        .filter(|a| a.path().is_ident("derive"))
        .any(|a| {
            let mut found = false;
            let _ = a.parse_nested_meta(|m| {
                found |= m.path.is_ident("Gaeb");
                Ok(())
            });
            found
        })
}

/// The first error of darling, at its place or else at `fallback`.
fn darling_error(file: &str, fallback: &Loc, error: darling::Error) -> Error {
    let Some(first) = error.flatten().into_iter().next() else {
        return Error::at(fallback, "wrong annotation");
    };
    let span = first.span();
    let loc = if span.start().line == 0 {
        fallback.clone()
    } else {
        Loc::of(file, span)
    };
    Error::at(&loc, first.to_string())
}

fn lit(l: &syn::Lit) -> Result<String, String> {
    match l {
        syn::Lit::Str(s) => Ok(s.value()),
        syn::Lit::Int(i) => Ok(i.base10_digits().to_owned()),
        _ => Err("expected a string or a number".to_owned()),
    }
}

fn parse_ty(t: &syn::Type, param: Option<&str>) -> Result<Ty, String> {
    let syn::Type::Path(p) = t else {
        return Err("unsupported type".to_owned());
    };
    let seg = p.path.segments.last().ok_or("empty type path")?;
    let name = seg.ident.to_string();
    let arg = match &seg.arguments {
        syn::PathArguments::AngleBracketed(a) => match a.args.first() {
            Some(syn::GenericArgument::Type(t)) => Some(parse_ty(t, param)?),
            _ => return Err(format!("unsupported arguments of `{name}`")),
        },
        _ => None,
    };
    Ok(match (name.as_str(), arg) {
        ("Option", Some(a)) => Ty::Opt(Box::new(a)),
        ("Vec", Some(a)) => Ty::Vec(Box::new(a)),
        ("String", None) => Ty::Str,
        (n, None) if Some(n) == param => Ty::Param,
        (_, a) => Ty::Named(name, a.map(Box::new)),
    })
}

impl Model {
    /// Reads the annotated types of all sources: `(path, content)`.
    pub(crate) fn parse(sources: &[(&str, &str)]) -> Res<Self> {
        let mut types = BTreeMap::new();
        for (file, source) in sources {
            let parsed = syn::parse_file(source)
                .map_err(|e| Error::at(&Loc::of(file, e.span()), e.to_string()))?;
            for item in parsed.items {
                let input: syn::DeriveInput = match item {
                    syn::Item::Struct(s) => s.into(),
                    syn::Item::Enum(e) => e.into(),
                    _ => continue,
                };
                if has_gaeb_derive(&input.attrs) {
                    let def = Self::type_def(file, &input)?;
                    types.insert(def.name.clone(), def);
                }
            }
        }
        Ok(Self { types })
    }

    fn type_def(file: &str, input: &syn::DeriveInput) -> Res<TypeDef> {
        let loc = Loc::of(file, input.ident.span());
        let ann = TypeAnn::from_derive_input(input).map_err(|e| darling_error(file, &loc, e))?;
        let tp = input.generics.type_params().next();
        let param = tp.map(|p| p.ident.to_string());
        let default_arg = tp
            .and_then(|p| p.default.as_ref())
            .map(|(_, t)| match parse_ty(t, None) {
                Ok(Ty::Named(n, None)) => Ok(n),
                _ => Err(Error::at(&loc, "unsupported default type")),
            })
            .transpose()?;
        let kind = match &input.data {
            syn::Data::Struct(s) => {
                let fields = s
                    .fields
                    .iter()
                    .map(|f| Self::field_def(file, f, param.as_deref()))
                    .collect::<Res<Vec<_>>>()?;
                let unknown = fields.iter().find_map(|f| {
                    let mut names = f.links.iter().flat_map(|l| &l.others);
                    let name = names.find(|n| !fields.iter().any(|g| g.ident == **n))?;
                    Some(Error::at(&f.loc, format!("unknown field `{name}`")))
                });
                if let Some(error) = unknown {
                    return Err(error);
                }
                Kind::Struct(fields)
            }
            syn::Data::Enum(e) => {
                let vars = e
                    .variants
                    .iter()
                    .map(|v| Self::var_def(file, v, param.as_deref()))
                    .collect::<Res<Vec<_>>>()?;
                if ann.choice && ann.one_of {
                    return Err(Error::at(&loc, "`choice` and `one_of` exclude each other"));
                }
                if ann.choice {
                    Kind::Choice(vars)
                } else if ann.one_of {
                    Kind::OneOf(vars)
                } else {
                    Kind::Value(vars)
                }
            }
            syn::Data::Union(_) => return Err(Error::at(&loc, "unions are not supported")),
        };
        Ok(TypeDef {
            loc,
            name: input.ident.to_string(),
            param,
            default_arg,
            elem_name: ann.name,
            kind,
        })
    }

    fn field_def(file: &str, f: &syn::Field, param: Option<&str>) -> Res<FieldDef> {
        let loc = Loc::of(
            file,
            f.ident.as_ref().map_or_else(|| f.span(), syn::Ident::span),
        );
        let a = FieldAnn::from_field(f).map_err(|e| darling_error(file, &loc, e))?;
        let at = |e: String| Error::at(&loc, e);
        let ident = a
            .ident
            .as_ref()
            .ok_or_else(|| at("only named fields".to_owned()))?;
        let map = if a.flatten.is_present() {
            Map::Flatten(a.path.clone().unwrap_or_else(|| ".".to_owned()))
        } else if let Some(p) = &a.path {
            if a.one_of.is_present() {
                Map::OneOf(p.clone())
            } else {
                Map::Element(p.clone())
            }
        } else if let Some(n) = &a.attr {
            Map::Attr {
                name: n.clone(),
                raw: a.raw.is_present(),
            }
        } else if a.text.is_present() {
            Map::Text {
                raw: a.raw.is_present(),
            }
        } else if a.children.is_present() {
            Map::Children
        } else if a.one_of.is_present() {
            Map::OneOf(".".to_owned())
        } else {
            return Err(at(
                "missing `path`, `attr`, `text`, `children` or `one_of`".to_owned()
            ));
        };
        if a.raw.is_present() && !matches!(map, Map::Attr { .. } | Map::Text { .. }) {
            return Err(at("`raw` needs `attr` or `text`".to_owned()));
        }
        let generic = param.is_some();
        let text = |l: &Option<syn::Lit>| l.as_ref().map(lit).transpose().map_err(at);
        let (min, max, max_len) = (text(&a.min)?, text(&a.max)?, text(&a.max_len)?);
        let number = |text: Option<&str>| Valued::parse(text, generic, condition::number);
        let plain = cond(a.plain.as_deref(), generic).map_err(at)?;
        if plain.beyond_versions() {
            return Err(at("`plain` holds versions only".to_owned()));
        }
        let rules = || -> Result<FieldDef, String> {
            Ok(FieldDef {
                ident: ident.to_string(),
                ty: parse_ty(&a.ty, param)?,
                map,
                span: Versions::parse(a.since.as_deref(), a.until.as_deref())?,
                required: match &a.required {
                    None => Cond::Never,
                    Some(Override::Inherit) => Cond::Always,
                    Some(Override::Explicit(t)) => Cond::parse(t, generic)?,
                },
                forbidden: cond(a.forbidden.as_deref(), generic)?,
                min: number(min.as_deref())?,
                max: number(max.as_deref())?,
                max_len: number(max_len.as_deref())?,
                format: Valued::parse(a.format.as_deref(), generic, |s| {
                    if FORMATS.contains(&s) {
                        Ok(s.to_owned())
                    } else {
                        Err(format!("unknown format `{s}`"))
                    }
                })?,
                digits: Valued::parse(a.digits.as_deref(), generic, condition::digits)?,
                range: Valued::parse(a.range.as_deref(), generic, condition::range)?,
                values: Valued::parse(a.values.as_deref(), generic, |s| {
                    Ok(s.split_whitespace().map(str::to_owned).collect())
                })?,
                links: links(&a, generic)?,
                plain,
                loc: loc.clone(),
            })
        };
        rules().map_err(at)
    }

    fn var_def(file: &str, v: &syn::Variant, param: Option<&str>) -> Res<VarDef> {
        let loc = Loc::of(file, v.ident.span());
        let a = VariantAnn::from_variant(v).map_err(|e| darling_error(file, &loc, e))?;
        let ty = match &v.fields {
            syn::Fields::Unit => None,
            syn::Fields::Unnamed(f) if f.unnamed.len() == 1 => {
                Some(parse_ty(&f.unnamed[0].ty, param).map_err(|e| Error::at(&loc, e))?)
            }
            _ => return Err(Error::at(&loc, "a variant holds one unnamed field or none")),
        };
        let generic = param.is_some();
        let rules = || -> Result<_, String> {
            let other = match a.other {
                None => None,
                Some(Override::Inherit) => Some(Cond::Never),
                Some(Override::Explicit(t)) => Some(Cond::parse(&t, generic)?),
            };
            let span = Versions::parse(a.since.as_deref(), a.until.as_deref())?;
            Ok((other, span, cond(a.forbidden.as_deref(), generic)?))
        };
        let (other, span, forbidden) = rules().map_err(|e| Error::at(&loc, e))?;
        Ok(VarDef {
            loc,
            ident: v.ident.to_string(),
            ty,
            name: a.name,
            value: a.value,
            path: a.path,
            other,
            delegate: a.delegate,
            span,
            forbidden,
        })
    }
}

/// A condition if given, else never.
fn cond(text: Option<&str>, generic: bool) -> Result<Cond, String> {
    text.map_or(Ok(Cond::Never), |t| Cond::parse(t, generic))
}

/// The links of a field: `;`-separated parts with an optional `cond:` in
/// front, alternatives separated by `|`; `excludes` names fields separated by
/// spaces, each its own link.
fn links(a: &FieldAnn, generic: bool) -> Result<Vec<Link>, String> {
    let mut out = Vec::new();
    for (kind, text) in [
        (LinkKind::Requires, &a.requires),
        (LinkKind::Either, &a.either),
        (LinkKind::Excludes, &a.excludes),
    ] {
        for part in text.iter().flat_map(|t| t.split(';')) {
            let (when, names) = match part.split_once(':') {
                Some((c, names)) => (Cond::parse(c, generic)?, names),
                None => (Cond::Always, part),
            };
            let groups: Vec<Vec<String>> = match kind {
                LinkKind::Excludes => names
                    .split_whitespace()
                    .map(|n| vec![n.to_owned()])
                    .collect(),
                LinkKind::Requires | LinkKind::Either => {
                    vec![names.split('|').map(|n| n.trim().to_owned()).collect()]
                }
            };
            for others in groups {
                out.push(Link {
                    kind,
                    when: when.clone(),
                    others,
                });
            }
        }
    }
    Ok(out)
}

/// The formats of `format`; each is the variant of `crate::xml::Format` with
/// its name in camel case, e.g. `year_month` is `YearMonth`.
pub(crate) const FORMATS: [&str; 13] = [
    "date",
    "time",
    "integer",
    "decimal",
    "float",
    "year_month",
    "id",
    "idref",
    "rno_part",
    "numeric",
    "alphanumeric",
    "iban",
    "takeoff_row",
];
