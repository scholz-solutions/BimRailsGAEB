//! Generates the version models of the central GAEB model from its
//! `#[gaeb(...)]` annotations.
//!
//! The build script of `bimrails-gaeb` calls [`generate`] with the model
//! sources. The result is Rust code with
//! - `mod read`: one tolerant model for all versions, deserialized with serde;
//! - `mod v3_1_2007` … `mod v3_4`: one model per version in the exact form of its
//!   XML schema, serialized with serde;
//! - conversions from the read model and to the version models, with all checks
//!   of the annotations.
//!
//! # Mapping of struct fields
//! - `path = "A/B"`: child element path
//! - `attr = "ID"`: attribute
//! - `text`: the element's own text, trimmed
//! - `raw`: with `attr` or `text`, keeps white space instead of trimming
//! - `children`: `Vec` of a `choice` enum, read from all children in document order
//! - `one_of`: a `one_of` enum, read at `path` (default: the element itself)
//! - `flatten`: the fields of a struct inline, below `path` if given; a `Vec`
//!   of them is a repeated group of elements, read in document order, where
//!   a new group starts at an element that comes earlier in the struct or
//!   repeats though it is single
//! - `plain = "3.1"`: in these versions the struct is written as plain text,
//!   held in its `children` choice by the variant whose struct has `text`
//!
//! # Rules
//! Conditions are described in the module `condition`. Valued rules take `cond: value`
//! clauses and an unconditional value.
//! - `since = "3.3"`, `until = "3.1"`: versions the field exists in
//! - `required`, `required = "cond"`, `forbidden = "cond"`
//! - `min = "cond: 1 | 0"`, `max = 7`: number of elements or children
//! - `max_len = 60`, `max_len = "3.1-2007: 20 | 60"`
//! - `format = "date"`, `format = "3.4: iban | alphanumeric"`: a variant of
//!   `Format` in the crate's module `xml`, in snake case, e.g. `year_month`;
//!   `idref` names an ID of the document
//! - `digits = "13,2"`, `range = "1..14"`, `range = "1.."`
//! - `values = "3.2..: Yes"`: the allowed texts, separated by spaces
//! - links, each `;`-separated part with an optional `cond:` in front:
//!   `requires = "a"` or `"a|b"` (one of them is present too), `either = "a"`
//!   (this or one of them is present), `excludes = "a b"` (none of them is
//!   present too), e.g. `requires = "3.1: a; 3.2..: b"`
//!
//! # Types
//! - struct: element content; `#[gaeb(name = "X")]` also makes it a choice of element `X`
//! - `#[gaeb(choice)]` enum: one child element per variant, `name = "p"`;
//!   unit variants are empty elements, `delegate` variants hold another choice
//! - `#[gaeb(one_of)]` enum: the first variant whose `path` is present
//! - value enum: unit variants with `value = "…"` and an optional
//!   `#[gaeb(other)] Other(String)` that is never written, or written where
//!   the condition of `#[gaeb(other = "3.3..")]` holds

mod annotations;
mod condition;
mod layout;
mod read;
mod write;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use proc_macro2::{Ident, TokenStream};
use quote::{format_ident, quote};

use annotations::{FieldDef, Kind, Loc, Map, Model, Ty, TypeDef, VarDef};
use condition::{Cond, CondCx};
use layout::{Mode, Node};

/// A version: its variant of `crate::Version`, the module of its write model
/// and its name in annotations.
struct Ver {
    variant: &'static str,
    module: &'static str,
    name: &'static str,
}

/// All versions, in order; the generator needs no other change for a new
/// version.
const VERSIONS: [Ver; 5] = [
    Ver {
        variant: "V3_1_2007",
        module: "v3_1_2007",
        name: "3.1-2007",
    },
    Ver {
        variant: "V3_1_2009",
        module: "v3_1_2009",
        name: "3.1-2009",
    },
    Ver {
        variant: "V3_2",
        module: "v3_2",
        name: "3.2",
    },
    Ver {
        variant: "V3_3",
        module: "v3_3",
        name: "3.3",
    },
    Ver {
        variant: "V3_4",
        module: "v3_4",
        name: "3.4",
    },
];
/// Index of the last version.
const LAST: usize = VERSIONS.len() - 1;
const ROOT: &str = "Document";
const PHASE: &str = "Phase";
const VERSION: &str = "Version";

/// A wrong annotation of the model, at its place if known.
pub struct Error {
    loc: Option<Loc>,
    message: String,
}

impl Error {
    fn at(loc: &Loc, message: impl Into<String>) -> Self {
        Self {
            loc: Some(loc.clone()),
            message: message.into(),
        }
    }

    /// Puts the error at `loc` unless it has a place.
    fn or_at(self, loc: &Loc) -> Self {
        Self {
            loc: self.loc.or_else(|| Some(loc.clone())),
            message: self.message,
        }
    }
}

impl From<String> for Error {
    fn from(message: String) -> Self {
        Self { loc: None, message }
    }
}

impl From<&str> for Error {
    fn from(message: &str) -> Self {
        message.to_owned().into()
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.loc {
            Some(loc) => write!(f, "{loc}: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

/// Like [`Display`](fmt::Display), so that a build script returning the error
/// shows the place and the message.
impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl std::error::Error for Error {}

type Res<T> = Result<T, Error>;

/// Generates the version models from the sources of the model, given as
/// `(path, content)`; `path` is only used in messages.
///
/// # Errors
///
/// The first wrong annotation, with file, line and column.
pub fn generate(sources: &[(&str, &str)]) -> Result<String, Error> {
    let model = Model::parse(sources)?;
    let tokens = Gen::new(model)?.run()?;
    let file: syn::File = syn::parse2(tokens)
        .map_err(|e| Error::from(format!("generated code does not parse: {e}")))?;
    Ok(format!(
        "// Generated by bimrails-gaeb-codegen from the annotations of the model.\n\n{}",
        prettyplease::unparse(&file)
    ))
}

/// A type of the model with its type argument, if it has a parameter.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Inst {
    name: String,
    arg: Option<String>,
}

/// A type with the type parameter resolved.
#[derive(Clone, Debug)]
enum CTy {
    Str,
    Version,
    Inst(Inst),
    Opt(Box<CTy>),
    Vec(Box<CTy>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    One,
    Opt,
    Vec,
}

impl CTy {
    fn shape(&self) -> (Shape, &Self) {
        match self {
            Self::Opt(t) => (Shape::Opt, t),
            Self::Vec(t) => (Shape::Vec, t),
            other => (Shape::One, other),
        }
    }
}

/// A variant of a choice as an element.
struct Arm {
    /// Index of the variant; `None` for a struct used as a choice.
    variant: Option<usize>,
    xml: String,
    content: ArmContent,
}

impl Arm {
    /// Name of the variant in generated enums.
    fn ident(&self) -> Ident {
        match self.variant {
            Some(j) => format_ident!("V{j}"),
            None => format_ident!("V"),
        }
    }
}

enum ArmContent {
    Unit,
    Str,
    Value(Inst),
    Struct(Inst),
}

/// Where a struct written as plain text holds its text.
struct PlainText {
    /// Index of the `children` field.
    children: usize,
    choice: Inst,
    /// The variant whose struct holds the text.
    variant: String,
    holder: Inst,
    /// The `text` field of that struct.
    text: String,
}

/// An identifier from a generated name.
fn id(name: &str) -> Ident {
    format_ident!("{name}")
}

/// `crate::Version::…` for each version.
fn version_paths() -> Vec<TokenStream> {
    VERSIONS
        .iter()
        .map(|v| {
            let v = id(v.variant);
            quote!(crate::Version::#v)
        })
        .collect()
}

struct Gen {
    model: Model,
    /// Choices without variants, e.g. `NoComplement`.
    empty: BTreeSet<String>,
    /// All types reachable from the root.
    insts: BTreeSet<Inst>,
    /// Choices used by `children` fields.
    choices: BTreeSet<Inst>,
    /// Types also written as plain text in some versions (`plain`).
    plain: BTreeSet<Inst>,
    next_layout: usize,
}

impl Gen {
    fn new(model: Model) -> Res<Self> {
        let empty = model
            .types
            .values()
            .filter(|t| matches!(&t.kind, Kind::Choice(v) if v.is_empty()))
            .map(|t| t.name.clone())
            .collect();
        let mut g = Self {
            model,
            empty,
            insts: BTreeSet::new(),
            choices: BTreeSet::new(),
            plain: BTreeSet::new(),
            next_layout: 0,
        };
        g.collect(&Inst {
            name: ROOT.to_owned(),
            arg: None,
        })?;
        Ok(g)
    }

    fn def(&self, name: &str) -> Res<&TypeDef> {
        self.model
            .types
            .get(name)
            .ok_or_else(|| format!("type `{name}` has no `#[derive(Gaeb)]`").into())
    }

    fn resolve(&self, ty: &Ty, arg: Option<&String>) -> Res<CTy> {
        let param = || arg.cloned().ok_or("type parameter outside a generic type");
        Ok(match ty {
            Ty::Str => CTy::Str,
            Ty::Param => CTy::Inst(Inst {
                name: param()?,
                arg: None,
            }),
            Ty::Opt(t) => CTy::Opt(Box::new(self.resolve(t, arg)?)),
            Ty::Vec(t) => CTy::Vec(Box::new(self.resolve(t, arg)?)),
            Ty::Named(n, _) if n == VERSION => CTy::Version,
            Ty::Named(n, a) => {
                let d = self.def(n)?;
                let inst_arg = if d.param.is_some() {
                    Some(match a.as_deref() {
                        None => d
                            .default_arg
                            .clone()
                            .ok_or_else(|| format!("`{n}` needs a type argument"))?,
                        Some(Ty::Param) => param()?,
                        Some(Ty::Named(m, None)) => m.clone(),
                        Some(_) => return Err(format!("unsupported argument of `{n}`").into()),
                    })
                } else {
                    None
                };
                CTy::Inst(Inst {
                    name: n.clone(),
                    arg: inst_arg,
                })
            }
        })
    }

    /// Collects all types reachable from `inst`.
    fn collect(&mut self, inst: &Inst) -> Res<()> {
        if !self.insts.insert(inst.clone()) {
            return Ok(());
        }
        let d = self.def(&inst.name)?;
        let mut found = Vec::new();
        let mut choices = Vec::new();
        let mut plain = Vec::new();
        match &d.kind {
            Kind::Struct(fields) => {
                for f in fields {
                    let t = self
                        .resolve(&f.ty, inst.arg.as_ref())
                        .map_err(|e| e.or_at(&f.loc))?;
                    if f.map == Map::Children
                        && let (Shape::Vec, CTy::Inst(i)) = t.shape()
                    {
                        choices.push(i.clone());
                    }
                    if !matches!(f.plain, Cond::Never)
                        && let CTy::Inst(i) = t.shape().1
                    {
                        plain.push(i.clone());
                    }
                    found.push(t);
                }
            }
            Kind::Choice(vars) | Kind::OneOf(vars) | Kind::Value(vars) => {
                for v in vars {
                    if let Some(t) = &v.ty {
                        found.push(
                            self.resolve(t, inst.arg.as_ref())
                                .map_err(|e| e.or_at(&v.loc))?,
                        );
                    }
                }
            }
        }
        self.choices.extend(choices);
        self.plain.extend(plain);
        for mut t in &found {
            while let CTy::Opt(x) | CTy::Vec(x) = t {
                t = x;
            }
            if let CTy::Inst(i) = t {
                self.collect(i)?;
            }
        }
        Ok(())
    }

    /// Name of generated items for an instance.
    fn ident(&self, i: &Inst) -> String {
        match &i.arg {
            Some(a) if !self.empty.contains(a) => format!("{}Of{a}", i.name),
            _ => i.name.clone(),
        }
    }

    /// The central type, e.g. `crate::FormattedText::<crate::TextComplement>`.
    fn rust(i: &Inst) -> TokenStream {
        let name = id(&i.name);
        if let Some(arg) = &i.arg {
            let arg = id(arg);
            quote!(crate::#name::<crate::#arg>)
        } else {
            quote!(crate::#name)
        }
    }

    /// Whether `tc` holds; `None` for types without parameter.
    fn tc(&self, i: &Inst) -> Option<bool> {
        i.arg.as_ref().map(|a| !self.empty.contains(a))
    }

    fn fields(&self, i: &Inst) -> Res<&[FieldDef]> {
        match &self.def(&i.name)?.kind {
            Kind::Struct(f) => Ok(f),
            _ => Err(format!("`{}` is no struct", i.name).into()),
        }
    }

    fn vars(&self, i: &Inst) -> Res<&[VarDef]> {
        match &self.def(&i.name)?.kind {
            Kind::Choice(v) | Kind::OneOf(v) | Kind::Value(v) => Ok(v),
            Kind::Struct(_) => Err(format!("`{}` is no enum", i.name).into()),
        }
    }

    fn is_value(&self, i: &Inst) -> bool {
        matches!(self.def(&i.name).map(|d| &d.kind), Ok(Kind::Value(_)))
    }

    /// Phases that exist in version `v`, from the annotations of `Phase`.
    fn phases(&self, v: usize) -> Res<Vec<String>> {
        let inst = Inst {
            name: PHASE.to_owned(),
            arg: None,
        };
        let cx = CondCx { v, tc: None };
        let mut out = Vec::new();
        for var in self.vars(&inst)? {
            let Some(value) = &var.value else { continue };
            if var.span.has(v) && !cx.always(&var.forbidden, std::slice::from_ref(value)) {
                out.push(value.clone());
            }
        }
        Ok(out)
    }

    /// Whether the field is written as plain text in version `v`.
    fn plain_in(f: &FieldDef, v: usize) -> bool {
        CondCx { v, tc: None }.always(&f.plain, &[String::new()])
    }

    /// How plain text is held by the struct `i`: the variant of its
    /// `children` choice whose struct has a `text` field, e.g. a `span`.
    fn plain_text(&self, i: &Inst) -> Res<PlainText> {
        let error = || {
            format!(
                "`plain` needs `{}` to hold text in a `children` choice",
                i.name
            )
        };
        let (children, choice) = self
            .fields(i)?
            .iter()
            .enumerate()
            .find_map(|(k, f)| {
                let t = self.resolve(&f.ty, i.arg.as_ref()).ok()?;
                match (&f.map, t.shape()) {
                    (Map::Children, (Shape::Vec, CTy::Inst(c))) => Some((k, c.clone())),
                    _ => None,
                }
            })
            .ok_or_else(error)?;
        for var in self.vars(&choice)? {
            let Some(Ok(CTy::Inst(s))) = var
                .ty
                .as_ref()
                .map(|t| self.resolve(t, choice.arg.as_ref()))
            else {
                continue;
            };
            let Ok(fields) = self.fields(&s) else {
                continue;
            };
            if let Some(text) = fields.iter().find(|f| matches!(f.map, Map::Text { .. })) {
                return Ok(PlainText {
                    children,
                    choice: choice.clone(),
                    variant: var.ident.clone(),
                    holder: s.clone(),
                    text: text.ident.clone(),
                });
            }
        }
        Err(error().into())
    }

    /// Name of the generated enum of a choice.
    fn choice_ident(&self, i: &Inst) -> Res<String> {
        Ok(match &self.def(&i.name)?.kind {
            Kind::Struct(_) => format!("{}__Choice", self.ident(i)),
            _ => self.ident(i),
        })
    }

    /// Enum variant `var` of the element of `arm`, in the read model and in
    /// the write models alike.
    fn arm_variant(&self, arm: &Arm, var: &Ident) -> TokenStream {
        let xml = &arm.xml;
        match &arm.content {
            ArmContent::Unit => quote!(#[serde(rename = #xml)] #var),
            ArmContent::Str | ArmContent::Value(_) => quote!(#[serde(rename = #xml)] #var(String)),
            ArmContent::Struct(inst) => {
                let ty = id(&self.ident(inst));
                quote!(#[serde(rename = #xml)] #var(#ty))
            }
        }
    }

    /// The elements a choice consists of.
    fn arms(&self, inst: &Inst) -> Res<Vec<Arm>> {
        let d = self.def(&inst.name)?;
        if let Kind::Struct(_) = d.kind {
            let xml = d
                .elem_name
                .clone()
                .ok_or_else(|| Error::at(&d.loc, "needs `name` to be a choice"))?;
            return Ok(vec![Arm {
                variant: None,
                xml,
                content: ArmContent::Struct(inst.clone()),
            }]);
        }
        let mut arms = Vec::new();
        for (j, var) in self.vars(inst)?.iter().enumerate() {
            let at = |m: &str| Error::at(&var.loc, m);
            let t = var
                .ty
                .as_ref()
                .map(|t| self.resolve(t, inst.arg.as_ref()))
                .transpose()?;
            if var.delegate {
                let Some(CTy::Inst(i)) = t else {
                    return Err(at("`delegate` needs a field"));
                };
                if self.empty.contains(&i.name) {
                    continue;
                }
                let inner = self.def(&i.name)?;
                let (Kind::Struct(_), Some(xml)) = (&inner.kind, &inner.elem_name) else {
                    return Err(at("`delegate` needs a struct with `name`"));
                };
                arms.push(Arm {
                    variant: Some(j),
                    xml: xml.clone(),
                    content: ArmContent::Struct(i),
                });
                continue;
            }
            let xml = var
                .name
                .clone()
                .ok_or_else(|| at("needs `name` or `delegate`"))?;
            let content = match t {
                None => ArmContent::Unit,
                Some(CTy::Str) => ArmContent::Str,
                Some(CTy::Inst(i)) if self.is_value(&i) => ArmContent::Value(i),
                Some(CTy::Inst(i)) => ArmContent::Struct(i),
                Some(_) => return Err(at("unsupported field")),
            };
            arms.push(Arm {
                variant: Some(j),
                xml,
                content,
            });
        }
        Ok(arms)
    }

    /// Element trees of all types with element content.
    fn tops(&mut self, insts: &[Inst], mode: Mode) -> Res<BTreeMap<Inst, (Node, usize)>> {
        let mut tops = BTreeMap::new();
        for i in insts {
            let def = self.def(&i.name)?;
            if matches!(def.kind, Kind::Struct(_) | Kind::OneOf(_)) {
                let loc = def.loc.clone();
                tops.insert(i.clone(), self.top(i, mode).map_err(|e| e.or_at(&loc))?);
            }
        }
        Ok(tops)
    }

    /// The write model of version `v` as module; its functions go to `code`.
    fn write_module(
        &self,
        v: usize,
        tops: &BTreeMap<Inst, (Node, usize)>,
        choices: &[Inst],
        code: &mut Vec<TokenStream>,
    ) -> Res<TokenStream> {
        let mut types = Vec::new();
        for (inst, (node, layout)) in tops {
            self.write_node_types(&mut types, &self.ident(inst), node, inst.name == ROOT)?;
            code.push(self.write_fn(inst, node, *layout, v)?);
        }
        for choice in choices {
            types.push(self.write_choice_type(choice, v)?);
            code.push(self.write_choice_fn(choice, v)?);
        }
        let module = id(VERSIONS[v].module);
        Ok(quote!(pub(crate) mod #module { #(#types)* }))
    }

    fn run(mut self) -> Res<TokenStream> {
        let insts: Vec<Inst> = self.insts.iter().cloned().collect();
        let choices: Vec<Inst> = self.choices.iter().cloned().collect();
        let read_tops = self.tops(&insts, Mode::Read)?;
        let mut write_tops = Vec::new();
        for v in 0..VERSIONS.len() {
            write_tops.push(self.tops(&insts, Mode::Write(v))?);
        }

        let mut read_types = Vec::new();
        let mut code = Vec::new();
        for (i, (node, layout)) in &read_tops {
            self.read_node_types(
                &mut read_types,
                &self.ident(i),
                node,
                self.plain.contains(i),
            )?;
            code.push(self.read_fn(i, node, *layout)?);
        }
        code.push(self.read_document(&read_tops)?);
        for i in &self.plain {
            code.push(self.plain_fn(i)?);
        }
        for i in &insts {
            if self.is_value(i) {
                code.push(self.parse_value_fn(i)?);
                code.push(self.value_fns(i)?);
            }
        }

        let mut modules = Vec::new();
        for (v, tops) in write_tops.iter().enumerate() {
            modules.push(self.write_module(v, tops, &choices, &mut code)?);
        }
        code.push(Self::write_document());

        Ok(quote! {
            use crate::Error;
            use crate::xml::Ctx;

            pub(crate) mod read {
                #(#read_types)*
            }

            #(#modules)*

            #(#code)*
        })
    }
}
