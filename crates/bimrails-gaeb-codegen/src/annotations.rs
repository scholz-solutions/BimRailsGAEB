//! Reading the `#[gaeb(...)]` annotations of the model and checking them.

use std::collections::BTreeMap;
use std::fmt;

use darling::util::Override;
use darling::{FromDeriveInput, FromField, FromVariant};
use proc_macro2::Span;
use syn::spanned::Spanned;

use crate::condition::{self, Clause};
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
    text: Option<Override<String>>,
    #[darling(default)]
    children: bool,
    #[darling(default)]
    one_of: bool,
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
}

#[derive(FromVariant)]
#[darling(attributes(gaeb))]
struct VariantAnn {
    name: Option<String>,
    value: Option<String>,
    path: Option<String>,
    #[darling(default)]
    other: bool,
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
    Attr(String),
    Text(bool),
    Children,
    OneOf(String),
}

pub(crate) struct FieldDef {
    pub(crate) loc: Loc,
    pub(crate) ident: String,
    pub(crate) ty: Ty,
    pub(crate) map: Map,
    pub(crate) since: Option<String>,
    pub(crate) until: Option<String>,
    pub(crate) required: Option<String>,
    pub(crate) forbidden: Option<String>,
    pub(crate) min: Option<String>,
    pub(crate) max: Option<String>,
    pub(crate) max_len: Option<String>,
    pub(crate) format: Option<String>,
    pub(crate) digits: Option<String>,
    pub(crate) range: Option<String>,
    pub(crate) requires: Option<String>,
    pub(crate) excludes: Option<String>,
}

impl FieldDef {
    /// Path or attribute name.
    pub(crate) fn name(&self) -> &str {
        match &self.map {
            Map::Element(n) | Map::Attr(n) | Map::OneOf(n) => n,
            Map::Text(_) | Map::Children => "",
        }
    }

    /// Name in errors: path, or `@` and attribute name.
    pub(crate) fn label(&self) -> String {
        match &self.map {
            Map::Attr(n) => format!("@{n}"),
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
    pub(crate) other: bool,
    pub(crate) delegate: bool,
    pub(crate) since: Option<String>,
    pub(crate) until: Option<String>,
    pub(crate) forbidden: Option<String>,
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
        let model = Self { types };
        model.check()?;
        Ok(model)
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
            syn::Data::Struct(s) => Kind::Struct(
                s.fields
                    .iter()
                    .map(|f| Self::field_def(file, f, param.as_deref()))
                    .collect::<Res<_>>()?,
            ),
            syn::Data::Enum(e) => {
                let vars = e
                    .variants
                    .iter()
                    .map(|v| Self::var_def(file, v, param.as_deref()))
                    .collect::<Res<Vec<_>>>()?;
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
        let map = if let Some(p) = &a.path {
            if a.one_of {
                Map::OneOf(p.clone())
            } else {
                Map::Element(p.clone())
            }
        } else if let Some(n) = &a.attr {
            Map::Attr(n.clone())
        } else if let Some(t) = &a.text {
            Map::Text(matches!(t, Override::Explicit(s) if s == "raw"))
        } else if a.children {
            Map::Children
        } else if a.one_of {
            Map::OneOf(".".to_owned())
        } else {
            return Err(at(
                "missing `path`, `attr`, `text`, `children` or `one_of`".to_owned()
            ));
        };
        let opt_lit = |l: &Option<syn::Lit>| l.as_ref().map(lit).transpose().map_err(at);
        Ok(FieldDef {
            ident: ident.to_string(),
            ty: parse_ty(&a.ty, param).map_err(at)?,
            map,
            since: a.since.clone(),
            until: a.until.clone(),
            required: a.required.as_ref().map(|r| match r {
                Override::Inherit => String::new(),
                Override::Explicit(s) => s.clone(),
            }),
            forbidden: a.forbidden.clone(),
            min: opt_lit(&a.min)?,
            max: opt_lit(&a.max)?,
            max_len: opt_lit(&a.max_len)?,
            format: a.format.clone(),
            digits: a.digits.clone(),
            range: a.range.clone(),
            requires: a.requires.clone(),
            excludes: a.excludes.clone(),
            loc,
        })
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
        Ok(VarDef {
            loc,
            ident: v.ident.to_string(),
            ty,
            name: a.name,
            value: a.value,
            path: a.path,
            other: a.other,
            delegate: a.delegate,
            since: a.since,
            until: a.until,
            forbidden: a.forbidden,
        })
    }

    /// Checks the syntax of all rules, so that later errors cannot come from
    /// the annotations.
    fn check(&self) -> Res<()> {
        for def in self.types.values() {
            match &def.kind {
                Kind::Struct(fields) => {
                    let names: Vec<String> = fields.iter().map(|f| f.ident.clone()).collect();
                    for f in fields {
                        check_field(f, &names, def.param.is_some())
                            .map_err(|e| Error::at(&f.loc, e))?;
                    }
                }
                Kind::Choice(vars) | Kind::OneOf(vars) | Kind::Value(vars) => {
                    for v in vars {
                        check_versions(v.since.as_ref(), v.until.as_ref())
                            .and_then(|()| check_flag(v.forbidden.as_ref(), def.param.is_some()))
                            .map_err(|e| Error::at(&v.loc, e))?;
                    }
                }
            }
        }
        Ok(())
    }
}

fn check_versions(since: Option<&String>, until: Option<&String>) -> Result<(), String> {
    for v in [since, until].into_iter().flatten() {
        condition::span(v)?;
    }
    Ok(())
}

fn check_tc(clauses: &[Clause], generic: bool) -> Result<(), String> {
    if !generic && clauses.iter().any(|c| c.tc) {
        return Err("`tc` needs a type with a type parameter".to_owned());
    }
    Ok(())
}

fn check_flag(text: Option<&String>, generic: bool) -> Result<(), String> {
    match text {
        Some(t) if !t.is_empty() => check_tc(&condition::parse_cond(t)?, generic),
        _ => Ok(()),
    }
}

fn check_valued(
    text: Option<&String>,
    generic: bool,
    value: impl Fn(&str) -> Result<(), String>,
) -> Result<(), String> {
    let Some(text) = text else {
        return Ok(());
    };
    for (cond, v) in condition::valued_clauses(text) {
        if let Some(cond) = cond {
            check_tc(&[condition::parse_clause(cond)?], generic)?;
        }
        value(v)?;
    }
    Ok(())
}

fn check_field(f: &FieldDef, names: &[String], generic: bool) -> Result<(), String> {
    check_versions(f.since.as_ref(), f.until.as_ref())?;
    check_flag(f.required.as_ref(), generic)?;
    check_flag(f.forbidden.as_ref(), generic)?;
    let number = |s: &str| condition::number(s).map(drop);
    check_valued(f.min.as_ref(), generic, number)?;
    check_valued(f.max.as_ref(), generic, number)?;
    check_valued(f.max_len.as_ref(), generic, number)?;
    check_valued(f.digits.as_ref(), generic, |s| {
        condition::pair(s, ",").map(drop)
    })?;
    check_valued(f.range.as_ref(), generic, |s| {
        condition::pair(s, "..").map(drop)
    })?;
    if let Some(format) = &f.format
        && !matches!(
            format.as_str(),
            "date" | "time" | "integer" | "decimal" | "id" | "rno_part"
        )
    {
        return Err(format!("unknown format `{format}`"));
    }
    let known = |n: &str| {
        if names.iter().any(|x| x == n) {
            Ok(())
        } else {
            Err(format!("unknown field `{n}`"))
        }
    };
    if let Some(r) = &f.requires {
        r.split('|').try_for_each(|n| known(n.trim()))?;
    }
    if let Some(x) = &f.excludes {
        x.split_whitespace().try_for_each(known)?;
    }
    Ok(())
}
