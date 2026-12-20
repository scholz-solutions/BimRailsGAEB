//! The write models, one per version, and the conversion from the central
//! model with all checks of the annotations.
//!
//! A write model has the exact form of the XML schema of its version: fields
//! that are always written are plain values, the others `Option` or `Vec`;
//! attributes come first and sorted. The conversion stops at the first
//! violation with the path of the element and the reason.

use proc_macro2::{Ident, TokenStream};
use quote::{format_ident, quote};

use crate::annotations::{FieldDef, LinkKind, Map, VarDef};
use crate::condition::{Cond, CondCx};
use crate::layout::{Container, Elem, Item, LeafTy, Node, Tag, container, nested};
use crate::{Arm, ArmContent, CTy, Gen, Inst, Kind, ROOT, Res, Shape, VERSIONS, id, version_paths};

/// The values of a member and the name of its element.
struct Member<'a> {
    /// Iterator over the values.
    items: TokenStream,
    /// The field or variant value itself, for repeated elements.
    all: TokenStream,
    /// Element name in this version, for error paths.
    name: &'a str,
}

/// The node a member is written into.
struct At<'a> {
    node: &'a Node,
    /// Type name of the node.
    owner: &'a str,
    /// Index of the version.
    v: usize,
}

/// Calls the statements `fill`, which write `x` of type `rust` into `n` of
/// type `node`, with the arguments `x` and `n`.
fn fill_call(
    rust: &TokenStream,
    node: &TokenStream,
    fill: &TokenStream,
    x: &TokenStream,
    n: &TokenStream,
) -> TokenStream {
    quote! {
        (|x: &#rust, n: &mut #node| -> Result<(), Error> {
            #fill
            Ok(())
        })(#x, #n)
    }
}

impl Gen {
    /// `pt_*`: the plain text of a struct, if it holds nothing else.
    pub(crate) fn plain_fn(&self, i: &Inst) -> Res<TokenStream> {
        let p = self.plain_text(i)?;
        let (rust, choice, holder) = (Self::rust(i), Self::rust(&p.choice), Self::rust(&p.holder));
        let (variant, text) = (id(&p.variant), id(&p.text));
        let mut empty = Vec::new();
        for (k, f) in self.fields(i)?.iter().enumerate() {
            let field = id(&f.ident);
            if k != p.children {
                empty.push(match self.resolve(&f.ty, i.arg.as_ref())?.shape().0 {
                    Shape::Opt => quote!(x.#field.is_none()),
                    Shape::Vec => quote!(x.#field.is_empty()),
                    Shape::One => quote!(true),
                });
            }
        }
        let children = id(&self.fields(i)?[p.children].ident);
        let f = format_ident!("pt_{}", self.ident(i));
        Ok(quote! {
            pub(crate) fn #f(x: &#rust) -> Result<String, String> {
                let refused = || "only plain text allowed in this version".to_owned();
                if !(true #(&& #empty)*) {
                    return Err(refused());
                }
                let mut out = String::new();
                for c in &x.#children {
                    match c {
                        #choice::#variant(s)
                            if *s == #holder { #text: s.#text.clone(), ..Default::default() } =>
                        {
                            out.push_str(&s.#text);
                        }
                        _ => return Err(refused()),
                    }
                }
                Ok(out)
            }
        })
    }

    /// Struct of a write node and of the nodes below it.
    pub(crate) fn write_node_types(
        &self,
        out: &mut Vec<TokenStream>,
        name: &str,
        node: &Node,
        root: bool,
    ) -> Res<()> {
        let mut fields = Vec::new();
        let mut nested_nodes = Vec::new();
        if root {
            fields.push(quote! {
                #[serde(rename = "@xmlns")]
                pub(crate) a_xmlns: String
            });
        }
        let mut attrs: Vec<&Item> = node
            .items
            .iter()
            .filter(|i| matches!(i, Item::Attr { .. }))
            .collect();
        attrs.sort_by_key(|i| match i {
            Item::Attr { xml, .. } => xml.as_str(),
            _ => "",
        });
        let others = node
            .items
            .iter()
            .filter(|i| !matches!(i, Item::Attr { .. }));
        for item in attrs.into_iter().chain(others) {
            fields.push(match item {
                Item::Flat { .. } => continue,
                Item::Group { slot, node: g, .. } => {
                    let group = format!("{name}__{slot}");
                    out.push(self.write_group_type(&group, g)?);
                    nested_nodes.push((group.clone(), g));
                    let (items, slot) = (format_ident!("{group}__Item"), id(slot));
                    quote! {
                        #[serde(rename = "$value", skip_serializing_if = "Vec::is_empty")]
                        pub(crate) #slot: Vec<#items>
                    }
                }
                Item::Attr {
                    xml, slot, always, ..
                } => {
                    let (rename, slot) = (format!("@{xml}"), id(slot));
                    if *always {
                        quote!(#[serde(rename = #rename)] pub(crate) #slot: String)
                    } else {
                        quote! {
                            #[serde(rename = #rename, skip_serializing_if = "Option::is_none")]
                            pub(crate) #slot: Option<String>
                        }
                    }
                }
                Item::Text { .. } => quote!(#[serde(rename = "$text")] pub(crate) text: String),
                Item::Value { choice, .. } => {
                    let choice = id(choice);
                    quote! {
                        #[serde(rename = "$value", skip_serializing_if = "Vec::is_empty")]
                        pub(crate) value: Vec<#choice>
                    }
                }
                Item::Elem(e) => {
                    let (content, n) = self.elem_content(e, name)?;
                    nested_nodes.extend(n.map(|n| (content.clone(), n)));
                    elem_field(e, &id(&content))
                }
            });
        }
        let name_id = id(name);
        out.push(quote! {
            #[derive(Default, serde::Serialize)]
            pub(crate) struct #name_id {
                #(#fields,)*
            }
        });
        for (n, node) in nested_nodes {
            self.write_node_types(out, &n, node, false)?;
        }
        Ok(())
    }

    /// Enum of the elements of a repeated group, written one after the other;
    /// choices are written as they are.
    fn write_group_type(&self, group: &str, node: &Node) -> Res<TokenStream> {
        let mut variants = Vec::new();
        let mut untagged = Vec::new();
        for item in &node.items {
            variants.push(match item {
                Item::Elem(e) => {
                    let (content, _) = self.elem_content(e, group)?;
                    let (xml, slot, content) = (&e.xml, id(&e.slot), id(&content));
                    quote!(#[serde(rename = #xml)] #slot(#content))
                }
                Item::Value { choice, .. } => {
                    // serde wants untagged variants last; the order of
                    // variants does not matter.
                    let choice = id(choice);
                    untagged.push(quote!(#[serde(untagged)] value(#choice)));
                    continue;
                }
                _ => return Err("a repeated group holds elements only".into()),
            });
        }
        let name = format_ident!("{group}__Item");
        Ok(quote! {
            #[derive(serde::Serialize)]
            pub(crate) enum #name {
                #(#variants,)*
                #(#untagged,)*
            }
        })
    }

    /// Statements writing a `flatten` field: a struct into the same node, or
    /// each group into its own node and then its elements in order.
    fn write_flat(
        &self,
        inner: &CTy,
        values: &Member<'_>,
        tag: Tag,
        at: &At<'_>,
    ) -> Res<TokenStream> {
        let CTy::Inst(inst) = inner else {
            return Err("`flatten` needs a struct".into());
        };
        let (rust, module) = (Self::rust(inst), id(VERSIONS[at.v].module));
        let acc = at.node.get(tag)?;
        let Member { items, all, .. } = values;
        match acc.item {
            Item::Flat { layout, .. } => {
                let fill = self.fill_struct(inst, *layout, at)?;
                let owner = id(at.owner);
                let call = fill_call(
                    &rust,
                    &quote!(#module::#owner),
                    &fill,
                    &quote!(item),
                    &quote!(&mut *n),
                );
                Ok(quote!(for item in #items { #call?; }))
            }
            Item::Group {
                layout, node: g, ..
            } => {
                let group = format!(
                    "{}__{}",
                    acc.parent(at.owner),
                    acc.slots[acc.slots.len() - 1]
                );
                let place = Self::place(at.node, &acc.slots);
                let fill = self.fill_struct(
                    inst,
                    *layout,
                    &At {
                        node: g,
                        owner: &group,
                        v: at.v,
                    },
                )?;
                let item_ty = format_ident!("{group}__Item");
                let mut pushes = Vec::new();
                for item in &g.items {
                    pushes.push(match item {
                        Item::Elem(e) => {
                            let slot = id(&e.slot);
                            let push = quote!(#place.push(#module::#item_ty::#slot(w)));
                            match container(e) {
                                Container::Plain => quote!({ let w = g.#slot; #push; }),
                                Container::Opt => quote!(if let Some(w) = g.#slot { #push; }),
                                Container::Vec => quote!(for w in g.#slot { #push; }),
                            }
                        }
                        Item::Value { .. } => {
                            quote!(for w in g.value { #place.push(#module::#item_ty::value(w)); })
                        }
                        _ => return Err("a repeated group holds elements only".into()),
                    });
                }
                let group = id(&group);
                let call = fill_call(
                    &rust,
                    &quote!(#module::#group),
                    &fill,
                    &quote!(item),
                    &quote!(&mut g),
                );
                Ok(quote! {
                    for item in &#all {
                        let mut g = #module::#group::default();
                        #call?;
                        #(#pushes)*
                    }
                })
            }
            _ => Err("internal: flat item expected".into()),
        }
    }

    /// Enum of a choice in version `v`: one variant per element.
    pub(crate) fn write_choice_type(&self, c: &Inst, v: usize) -> Res<TokenStream> {
        let name = id(&self.choice_ident(c)?);
        let vars = match self.def(&c.name)?.kind {
            Kind::Struct(_) => None,
            _ => Some(self.vars(c)?),
        };
        let mut variants = Vec::new();
        for arm in self.arms(c)? {
            if let (Some(vars), Some(j)) = (vars, arm.variant)
                && !vars[j].span.has(v)
            {
                continue;
            }
            variants.push(self.arm_variant(&arm, &arm.ident()));
        }
        Ok(quote! {
            #[derive(serde::Serialize)]
            pub(crate) enum #name {
                #(#variants,)*
            }
        })
    }

    /// `t_*` (text), `code_*` (value without `Other`) and `k_*` (check per
    /// version) of a value enum.
    pub(crate) fn value_fns(&self, i: &Inst) -> Res<TokenStream> {
        let rust = Self::rust(i);
        let ident = self.ident(i);
        let vars = self.vars(i)?;
        let mut texts = Vec::new();
        let mut codes = Vec::new();
        let mut other = false;
        for var in vars {
            let v = id(&var.ident);
            match &var.value {
                _ if var.other.is_some() => {
                    other = true;
                    texts.push(quote!(#rust::#v(t) => t.clone()));
                }
                Some(value) => {
                    texts.push(quote!(#rust::#v => #value.to_owned()));
                    codes.push(quote!(#rust::#v => #value));
                }
                None => return Err(crate::Error::at(&var.loc, "needs `value` or `other`")),
            }
        }
        let t_fn = format_ident!("t_{ident}");
        let mut out = quote! {
            pub(crate) fn #t_fn(x: &#rust) -> String {
                match x { #(#texts,)* }
            }
        };
        if !other {
            let code_fn = format_ident!("code_{ident}");
            out.extend(quote! {
                pub(crate) fn #code_fn(x: &#rust) -> &'static str {
                    match x { #(#codes,)* }
                }
            });
        }
        for (v, version) in VERSIONS.iter().enumerate() {
            let cx = CondCx { v, tc: None };
            let mut checks = Vec::new();
            for var in vars {
                let ident = id(&var.ident);
                if let Some(when) = &var.other {
                    let written = cx.flag(when);
                    checks.push(quote! {
                        #rust::#ident(t) => if #written {
                            Ok(())
                        } else {
                            Err(format!("value {t:?} not allowed"))
                        }
                    });
                    continue;
                }
                let value = var.value.clone().unwrap_or_default();
                let refused = quote!(Err(crate::xml::value_not_allowed(#value)));
                checks.push(if var.span.has(v) {
                    let forbidden = cx.flag(&var.forbidden);
                    quote!(#rust::#ident => if #forbidden { #refused } else { Ok(()) })
                } else {
                    quote!(#rust::#ident => #refused)
                });
            }
            let k_fn = format_ident!("k_{}_{ident}", version.module);
            out.extend(quote! {
                pub(crate) fn #k_fn(x: &#rust, cx: &Ctx) -> Result<(), String> {
                    match x { #(#checks,)* }
                }
            });
        }
        Ok(out)
    }

    /// Mutable place of the slot at `slots` in `n`, creating wrappers.
    fn place(node: &Node, slots: &[&str]) -> TokenStream {
        let mut out = quote!(n);
        let mut cur = node;
        for (k, s) in slots.iter().enumerate() {
            let slot = id(s);
            out = quote!(#out.#slot);
            if k + 1 < slots.len()
                && let Some(Item::Elem(e)) = cur
                    .items
                    .iter()
                    .find(|i| matches!(i, Item::Elem(e) if e.slot == *s))
            {
                out = quote!(#out.get_or_insert_with(Default::default));
                cur = &e.sub;
            }
        }
        out
    }

    /// The text of a value `x`: a string or a value enum.
    fn text_of(&self, inner: &CTy, x: &TokenStream) -> Res<TokenStream> {
        Ok(match inner {
            CTy::Str => quote!(#x.clone()),
            CTy::Inst(i) if self.is_value(i) => {
                let t = format_ident!("t_{}", self.ident(i));
                quote!(#t(#x))
            }
            _ => return Err("value checks need a text or value field".into()),
        })
    }

    /// `Result<(), Error>` expression: whether a value enum `x` may be
    /// written in this version and phase; `None` for other types.
    fn check_value(
        &self,
        inner: &CTy,
        x: &TokenStream,
        label: &str,
        v: usize,
    ) -> Option<TokenStream> {
        match inner {
            CTy::Inst(i) if self.is_value(i) => {
                let k = format_ident!("k_{}_{}", VERSIONS[v].module, self.ident(i));
                Some(quote!(#k(#x, cx).map_err(|r| Error::invalid(#label, r))))
            }
            _ => None,
        }
    }

    /// Statements writing all fields of `inst` from `x` into the node `n`.
    fn fill_struct(&self, inst: &Inst, layout: usize, at: &At<'_>) -> Res<TokenStream> {
        let fields = self.fields(inst)?;
        let cx = CondCx {
            v: at.v,
            tc: self.tc(inst),
        };
        let types = fields
            .iter()
            .map(|f| self.resolve(&f.ty, inst.arg.as_ref()))
            .collect::<Res<Vec<_>>>()?;
        let mut out = Vec::new();
        for (f, ty) in fields.iter().zip(&types) {
            let (count, field) = (count(f), id(&f.ident));
            out.push(match ty.shape().0 {
                Shape::One => quote!(let #count = 1usize;),
                Shape::Opt => quote!(let #count = usize::from(x.#field.is_some());),
                Shape::Vec => quote!(let #count = x.#field.len();),
            });
        }
        out.push(Self::links(fields, &cx));
        for (member, (f, ty)) in fields.iter().zip(&types).enumerate() {
            let avail = f.span.has(at.v);
            let label = f.label();
            let forbidden = cx.flag(&f.forbidden);
            let required = cx.flag(&f.required);
            let min = cx.valued(&f.min, |n| quote!(#n));
            let max = cx.valued(&f.max, |n| quote!(#n));
            let count = count(f);
            out.push(quote! {
                crate::xml::Rules {
                    available: #avail,
                    forbidden: #forbidden,
                    required: #required,
                    min: #min,
                    max: #max,
                }
                .check(#count)
                .map_err(|r| Error::invalid(#label, r))?;
            });
            if !avail {
                continue;
            }
            let field = id(&f.ident);
            let values = Member {
                items: if ty.shape().0 == Shape::One {
                    quote!(std::iter::once(&x.#field))
                } else {
                    quote!(x.#field.iter())
                },
                all: quote!(x.#field),
                name: f.name(),
            };
            let checks = self
                .value_checks(f, ty.shape().1, &cx, &values.items)
                .map_err(|e| e.or_at(&f.loc))?;
            let tag = Tag::new(layout, member);
            let write = self
                .write_field(&f.map, ty.shape(), &values, tag, at)
                .map_err(|e| e.or_at(&f.loc))?;
            out.push(quote! {
                if #count > 0 {
                    #checks
                    #write
                }
            });
        }
        Ok(quote!(#(#out)*))
    }

    /// The links between fields: `requires`, `either`, then `excludes`;
    /// each holds where its condition does.
    fn links(fields: &[FieldDef], cx: &CondCx) -> TokenStream {
        let mut out = Vec::new();
        for f in fields {
            for link in &f.links {
                let when = cx.flag(&link.when);
                // The names are checked when the annotations are read.
                let others: Vec<&FieldDef> = link
                    .others
                    .iter()
                    .filter_map(|n| fields.iter().find(|o| o.ident == *n))
                    .collect();
                let counts = others.iter().map(|o| count(o));
                let names: Vec<String> = others.iter().map(|o| o.label()).collect();
                let names = names.join(" or ");
                let (present, label) = (count(f), f.label());
                let (violated, reason) = match link.kind {
                    LinkKind::Requires => (
                        quote!(#present > 0 #(&& #counts == 0)*),
                        format!("requires {names}"),
                    ),
                    LinkKind::Either => (
                        quote!(#present == 0 #(&& #counts == 0)*),
                        format!("missing, or {names}"),
                    ),
                    LinkKind::Excludes => (
                        quote!(#present > 0 #(&& #counts > 0)*),
                        format!("not together with {names}"),
                    ),
                };
                out.push(quote! {
                    if #when && #violated {
                        return Err(Error::invalid(#label, #reason));
                    }
                });
            }
        }
        quote!(#(#out)*)
    }

    /// Length, format, digits and range of each value of a field.
    fn value_checks(
        &self,
        f: &FieldDef,
        inner: &CTy,
        cx: &CondCx,
        items: &TokenStream,
    ) -> Res<TokenStream> {
        if !(f.max_len.is_set()
            || f.format.is_set()
            || f.digits.is_set()
            || f.range.is_set()
            || f.values.is_set())
        {
            return Ok(TokenStream::new());
        }
        if matches!(f.map, Map::Children | Map::OneOf(_) | Map::Flatten(_)) {
            return Err("value checks need a value field".into());
        }
        let label = f.label();
        let text = match inner {
            CTy::Inst(i) if !matches!(f.plain, Cond::Never) => {
                if !Self::plain_in(f, cx.v) {
                    return Ok(TokenStream::new());
                }
                let pt = format_ident!("pt_{}", self.ident(i));
                quote!(#pt(item).map_err(|r| Error::invalid(#label, r))?)
            }
            _ => self.text_of(inner, &quote!(item))?,
        };
        let invalid = quote!(.map_err(|r| Error::invalid(#label, r))?;);
        let mut checks = Vec::new();
        if f.max_len.is_set() {
            let n = cx.valued(&f.max_len, |n| quote!(#n));
            checks.push(quote!(crate::xml::check_max_len(&text, #n) #invalid));
        }
        if f.format.is_set() {
            let format = cx.valued(&f.format, |name| {
                let variant: String = name
                    .split('_')
                    .flat_map(|w| {
                        let mut c = w.chars();
                        c.next()
                            .map(|h| h.to_ascii_uppercase())
                            .into_iter()
                            .chain(c)
                    })
                    .collect();
                let variant = id(&variant);
                quote!(crate::xml::Format::#variant)
            });
            checks.push(quote!(if let Some(format) = #format { format.check(&text, cx) #invalid }));
        }
        if f.values.is_set() {
            let values = cx.valued(&f.values, |list| quote!(&[#(#list),*][..]));
            checks.push(quote!(crate::xml::check_values(&text, #values) #invalid));
        }
        if f.digits.is_set() {
            let d = cx.valued(&f.digits, |(total, fraction)| quote!((#total, #fraction)));
            checks.push(quote!(crate::xml::check_digits(&text, #d) #invalid));
        }
        if f.range.is_set() {
            let r = cx.valued(&f.range, |(min, max)| {
                let max = max.map_or_else(|| quote!(None), |max| quote!(Some(#max)));
                quote!((#min, #max))
            });
            checks.push(quote!(crate::xml::check_range(&text, #r) #invalid));
        }
        Ok(quote! {
            for item in #items {
                let text = #text;
                #(#checks)*
            }
        })
    }

    /// Statements writing the values of one field.
    fn write_field(
        &self,
        map: &Map,
        (shape, inner): (Shape, &CTy),
        values: &Member<'_>,
        tag: Tag,
        at: &At<'_>,
    ) -> Res<TokenStream> {
        let items = &values.items;
        let item = quote!(item);
        Ok(match map {
            Map::Attr { .. } => {
                let acc = at.node.get(tag)?;
                let Item::Attr { always, .. } = acc.item else {
                    return Err("internal: attribute expected".into());
                };
                let slot = id(acc.slots[0]);
                let check = self
                    .check_value(inner, &item, &format!("@{}", values.name), at.v)
                    .map(|c| quote!(#c?;));
                let text = self.text_of(inner, &item)?;
                let value = if *always { text } else { quote!(Some(#text)) };
                quote!(for item in #items { #check n.#slot = #value; })
            }
            Map::Text { .. } => {
                let check = self
                    .check_value(inner, &item, "", at.v)
                    .map(|c| quote!(#c?;));
                let text = self.text_of(inner, &item)?;
                quote!(for item in #items { #check n.text = #text; })
            }
            Map::Children => {
                let CTy::Inst(choice) = inner else {
                    return Err("`children` needs a Vec of a choice".into());
                };
                let write = format_ident!(
                    "wc_{}_{}",
                    VERSIONS[at.v].module,
                    self.choice_ident(choice)?
                );
                let all = &values.all;
                quote!(for item in &#all { n.value.push(#write(item, cx)?); })
            }
            Map::OneOf(path) if path == "." => {
                let CTy::Inst(e) = inner else {
                    return Err("`one_of` needs an enum".into());
                };
                let fill = self.fill_one_of(e, tag.layout, Some(tag.member), at)?;
                let (module, owner) = (id(VERSIONS[at.v].module), id(at.owner));
                let call = fill_call(
                    &Self::rust(e),
                    &quote!(#module::#owner),
                    &fill,
                    &quote!(item),
                    &quote!(&mut *n),
                );
                quote!(for item in #items { #call.map_err(|e| e.within("."))?; })
            }
            Map::Flatten(_) => self.write_flat(inner, values, tag, at)?,
            Map::Element(_) | Map::OneOf(_) => {
                self.write_elements((shape, inner), values, tag, at)?
            }
        })
    }

    /// Statements writing the elements of a member.
    fn write_elements(
        &self,
        (shape, inner): (Shape, &CTy),
        values: &Member<'_>,
        tag: Tag,
        at: &At<'_>,
    ) -> Res<TokenStream> {
        let module = id(VERSIONS[at.v].module);
        let Member { items, all, name } = values;
        let (acc, elem, leaf) = at.node.leaf(tag)?;
        let place = Self::place(at.node, &acc.slots);
        if let Some(merged) = &elem.merged {
            let pos = elem
                .leaves
                .iter()
                .position(|l| l.tag == tag)
                .ok_or("internal: leaf expected")?;
            let target = if let Container::Plain = container(elem) {
                quote!(&mut #place)
            } else {
                quote!(#place.get_or_insert_with(Default::default))
            };
            let at = At {
                node: &merged.node,
                owner: &nested(at.owner, &acc.slots),
                v: at.v,
            };
            return self.write_merged(&leaf.ty, merged.layouts[pos], values, &target, &at);
        }
        let value = match (&leaf.ty, inner) {
            (LeafTy::Text, CTy::Str) => quote!(Ok::<_, Error>(item.clone())),
            (LeafTy::Text, CTy::Inst(inst)) => {
                let text = format_ident!("t_{}", self.ident(inst));
                let check = self
                    .check_value(inner, &quote!(item), "", at.v)
                    .unwrap_or_else(|| quote!(Ok::<(), Error>(())));
                quote!(#check.map(|()| #text(item)))
            }
            (LeafTy::Struct(inst), _) => {
                let write = format_ident!("w_{module}_{}", self.ident(inst));
                quote!(#write(item, cx))
            }
            (LeafTy::Plain(inst), _) => {
                let pt = format_ident!("pt_{}", self.ident(inst));
                quote!(#pt(item).map_err(|r| Error::invalid("", r)))
            }
            (LeafTy::OneOf(inst), _) => {
                let ident = self.ident(inst);
                let (ty, write) = (id(&ident), format_ident!("wo_{module}_{ident}"));
                quote!({
                    let mut t = #module::#ty::default();
                    #write(item, &mut t, cx).map(|()| t)
                })
            }
            _ => return Err("internal: leaf type".into()),
        };
        if shape == Shape::Vec {
            return Ok(quote! {
                for (i, item) in #all.iter().enumerate() {
                    let w = #value.map_err(|e| e.within(&format!("{}[{}]", #name, i + 1)))?;
                    #place.push(w);
                }
            });
        }
        let store = match container(elem) {
            Container::Plain => quote!(#place = w;),
            Container::Opt => quote!(#place = Some(w);),
            Container::Vec => quote!(#place.push(w);),
        };
        Ok(quote! {
            for item in #items {
                let w = #value.map_err(|e| e.within(#name))?;
                #store
            }
        })
    }

    /// Statements writing a member into the element `target` that it shares
    /// with other members; `at` is that element.
    fn write_merged(
        &self,
        ty: &LeafTy,
        layout: usize,
        values: &Member<'_>,
        target: &TokenStream,
        at: &At<'_>,
    ) -> Res<TokenStream> {
        let Member { items, name, .. } = values;
        Ok(match ty {
            LeafTy::Version => {
                let slot =
                    |member| -> Res<_> { Ok(id(at.node.get(Tag::new(layout, member))?.slots[0])) };
                let (number, date) = (slot(0)?, slot(1)?);
                quote! {
                    for item in #items {
                        let m = #target;
                        m.#number = item.number().to_owned();
                        m.#date = item.edition().to_owned();
                    }
                }
            }
            LeafTy::Struct(inst) | LeafTy::OneOf(inst) => {
                let fill = if let LeafTy::Struct(_) = ty {
                    self.fill_struct(inst, layout, at)?
                } else {
                    self.fill_one_of(inst, layout, None, at)?
                };
                let (module, owner) = (id(VERSIONS[at.v].module), id(at.owner));
                let call = fill_call(
                    &Self::rust(inst),
                    &quote!(#module::#owner),
                    &fill,
                    &quote!(item),
                    &quote!(m),
                );
                quote! {
                    for item in #items {
                        let m = #target;
                        #call.map_err(|e| e.within(#name))?;
                    }
                }
            }
            LeafTy::Text | LeafTy::Plain(_) => return Err("internal: merged text".into()),
        })
    }

    /// Statements writing the `one_of` value `x` into `n`. With `member`, the
    /// alternatives are inlined into a struct as that field.
    fn fill_one_of(
        &self,
        e: &Inst,
        layout: usize,
        member: Option<usize>,
        at: &At<'_>,
    ) -> Res<TokenStream> {
        let rust = Self::rust(e);
        let cx = CondCx {
            v: at.v,
            tc: self.tc(e),
        };
        let mut arms = Vec::new();
        for (j, var) in self.vars(e)?.iter().enumerate() {
            let ident = id(&var.ident);
            let path = var.path.as_deref().unwrap_or_default();
            if !var.span.has(at.v) {
                arms.push(quote! {
                    #rust::#ident(_) => {
                        return Err(Error::invalid(#path, crate::xml::NOT_AVAILABLE));
                    }
                });
                continue;
            }
            let forbidden = cx.flag(&var.forbidden);
            let ty = var.ty.as_ref().ok_or("`one_of` variants hold a field")?;
            let ty = self.resolve(ty, e.arg.as_ref())?;
            let tag = match member {
                Some(member) => Tag {
                    variant: Some(j),
                    ..Tag::new(layout, member)
                },
                None => Tag::new(layout, j),
            };
            let values = Member {
                items: if ty.shape().0 == Shape::One {
                    quote!(std::iter::once(y))
                } else {
                    quote!(y.iter())
                },
                all: quote!(y),
                name: path,
            };
            let write = self.write_elements(ty.shape(), &values, tag, at)?;
            arms.push(quote! {
                #rust::#ident(y) => {
                    if #forbidden {
                        return Err(Error::invalid(#path, crate::xml::NOT_ALLOWED));
                    }
                    #write
                }
            });
        }
        Ok(quote!(match x { #(#arms)* }))
    }

    /// `w_*` for a struct, `wo_*` for a `one_of` enum, in version `v`.
    pub(crate) fn write_fn(
        &self,
        inst: &Inst,
        node: &Node,
        layout: usize,
        v: usize,
    ) -> Res<TokenStream> {
        let module = id(VERSIONS[v].module);
        let ident = self.ident(inst);
        let ty = id(&ident);
        let rust = Self::rust(inst);
        let at = At {
            node,
            owner: &ident,
            v,
        };
        Ok(match self.def(&inst.name)?.kind {
            Kind::Struct(_) => {
                let name = format_ident!("w_{module}_{ident}");
                let fill = self.fill_struct(inst, layout, &at)?;
                quote! {
                    pub(crate) fn #name(x: &#rust, cx: &Ctx) -> Result<#module::#ty, Error> {
                        let mut node = #module::#ty::default();
                        let n = &mut node;
                        #fill
                        Ok(node)
                    }
                }
            }
            Kind::OneOf(_) => {
                let name = format_ident!("wo_{module}_{ident}");
                let fill = self.fill_one_of(inst, layout, None, &at)?;
                quote! {
                    pub(crate) fn #name(
                        x: &#rust,
                        n: &mut #module::#ty,
                        cx: &Ctx,
                    ) -> Result<(), Error> {
                        #fill
                        Ok(())
                    }
                }
            }
            _ => TokenStream::new(),
        })
    }

    /// `wc_*`: one child element of a choice in version `v`.
    pub(crate) fn write_choice_fn(&self, choice: &Inst, v: usize) -> Res<TokenStream> {
        let module = id(VERSIONS[v].module);
        let ty = id(&self.choice_ident(choice)?);
        let rust = Self::rust(choice);
        let def = self.def(&choice.name)?;
        let name = format_ident!("wc_{module}_{ty}");
        let body = if let Kind::Struct(_) = def.kind {
            let xml = def.elem_name.as_deref().unwrap_or_default();
            let write = format_ident!("w_{module}_{}", self.ident(choice));
            quote!(#write(x, cx).map_err(|e| e.within(#xml)).map(#module::#ty::V))
        } else {
            let cx = CondCx {
                v,
                tc: self.tc(choice),
            };
            let arms = self.arms(choice)?;
            let mut matches = Vec::new();
            for (j, var) in self.vars(choice)?.iter().enumerate() {
                let arm = arms.iter().find(|a| a.variant == Some(j));
                matches.push(self.write_choice_arm(choice, var, arm, &cx)?);
            }
            quote!(match x { #(#matches,)* })
        };
        Ok(quote! {
            pub(crate) fn #name(x: &#rust, cx: &Ctx) -> Result<#module::#ty, Error> {
                #body
            }
        })
    }

    /// The match arm of `wc_*` for the variant `var` and its element `arm`.
    fn write_choice_arm(
        &self,
        choice: &Inst,
        var: &VarDef,
        arm: Option<&Arm>,
        cx: &CondCx,
    ) -> Res<TokenStream> {
        let module = id(VERSIONS[cx.v].module);
        let ty = id(&self.choice_ident(choice)?);
        let rust = Self::rust(choice);
        let ident = id(&var.ident);
        let label = if var.delegate {
            var.ident.clone()
        } else {
            var.name.clone().unwrap_or_default()
        };
        let Some(arm) = arm else {
            // A delegate to an empty choice holds no value.
            return Ok(quote!(#rust::#ident(y) => match *y {}));
        };
        let avail = var.span.has(cx.v);
        let pat = match (&var.ty, avail) {
            (None, _) => quote!(#rust::#ident),
            (Some(_), false) => quote!(#rust::#ident(_)),
            (Some(_), true) => quote!(#rust::#ident(y)),
        };
        if !avail {
            return Ok(quote! {
                #pat => Err(Error::invalid(#label, crate::xml::NOT_AVAILABLE))
            });
        }
        let forbidden = cx.flag(&var.forbidden);
        let (xml, variant) = (&arm.xml, arm.ident());
        let value = match &arm.content {
            ArmContent::Unit => quote!(Ok(#module::#ty::#variant)),
            ArmContent::Str => quote!(Ok(#module::#ty::#variant(y.clone()))),
            ArmContent::Value(inst) => {
                let text = format_ident!("t_{}", self.ident(inst));
                let check = self
                    .check_value(&CTy::Inst(inst.clone()), &quote!(y), "", cx.v)
                    .unwrap_or_else(|| quote!(Ok::<(), Error>(())));
                quote! {
                    #check.map_err(|e| e.within(#xml))?;
                    Ok(#module::#ty::#variant(#text(y)))
                }
            }
            ArmContent::Struct(inst) => {
                let write = format_ident!("w_{module}_{}", self.ident(inst));
                quote!(#write(y, cx).map_err(|e| e.within(#xml)).map(#module::#ty::#variant))
            }
        };
        Ok(quote! {
            #pat => {
                if #forbidden {
                    return Err(Error::invalid(#label, crate::xml::NOT_ALLOWED));
                }
                #value
            }
        })
    }

    /// `write_document`: the write model of the document's version,
    /// serialized with the namespace `xmlns`.
    pub(crate) fn write_document() -> TokenStream {
        let root = id(ROOT);
        let versions = version_paths();
        let writers = VERSIONS
            .iter()
            .map(|v| format_ident!("w_{}_{ROOT}", v.module));
        quote! {
            pub(crate) fn write_document(
                x: &crate::#root,
                cx: &Ctx,
                xmlns: &str,
            ) -> Result<String, Error> {
                match cx.version {
                    #(#versions => {
                        let mut w = #writers(x, cx)?;
                        crate::xml::check_refs(cx)?;
                        w.a_xmlns = xmlns.to_owned();
                        crate::xml::serialize(&w)
                    })*
                }
            }
        }
    }
}

/// Name of the counter of a field's values.
fn count(f: &FieldDef) -> Ident {
    format_ident!("c_{}", f.ident)
}

/// Field of the element `e` with the content type `content`.
fn elem_field(e: &Elem, content: &Ident) -> TokenStream {
    let (xml, slot) = (&e.xml, id(&e.slot));
    match container(e) {
        Container::Plain => quote!(#[serde(rename = #xml)] pub(crate) #slot: #content),
        Container::Opt => quote! {
            #[serde(rename = #xml, skip_serializing_if = "Option::is_none")]
            pub(crate) #slot: Option<#content>
        },
        Container::Vec => quote! {
            #[serde(rename = #xml, skip_serializing_if = "Vec::is_empty")]
            pub(crate) #slot: Vec<#content>
        },
    }
}
