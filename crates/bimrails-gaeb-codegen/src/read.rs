//! The read model and its conversion into the central model.
//!
//! Each read struct holds its attributes, its text and one list of all child
//! elements, so that element order, repetition and unknown elements do not
//! matter. No rule is checked; the first of repeated single elements wins.

use std::collections::BTreeSet;

use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use crate::annotations::Map;
use crate::layout::{Elem, Item, Leaf, LeafTy, Node, Tag, nested};
use crate::{Arm, ArmContent, CTy, Gen, Inst, Kind, ROOT, Res, Shape, VERSION, id};

impl Gen {
    /// Struct of a read node and of the nodes below it, with an enum of its
    /// child elements.
    pub(crate) fn read_node_types(
        &self,
        out: &mut Vec<TokenStream>,
        name: &str,
        node: &Node,
        plain: bool,
    ) -> Res<()> {
        let mut fields = Vec::new();
        let mut variants = Vec::new();
        if plain {
            variants.push(quote!(
                #[serde(rename = "$text")]
                x_text(String)
            ));
        }
        let mut nested_nodes = Vec::new();
        let mut names = BTreeSet::new();
        let child = format_ident!("{name}__Child");
        for item in &node.items {
            match item {
                Item::Attr { xml, slot, .. } => {
                    let (rename, slot) = (format!("@{xml}"), id(slot));
                    fields.push(quote! {
                        #[serde(rename = #rename)]
                        pub(crate) #slot: Option<String>
                    });
                }
                Item::Text { .. } => fields.push(quote! {
                    #[serde(rename = "$text")]
                    pub(crate) text: String
                }),
                Item::Value { inst, .. } => {
                    let arms = self.read_arms(inst)?;
                    let arms = arms.iter().filter(|arm| names.insert(arm.xml.clone()));
                    variants.extend(
                        arms.map(|arm| self.arm_variant(arm, &format_ident!("c_{}", arm.ident()))),
                    );
                }
                Item::Elem(e) => {
                    if !names.insert(e.xml.clone()) {
                        return Err(format!(
                            "element `{}` is both a field and a choice in `{name}`",
                            e.xml
                        )
                        .into());
                    }
                    let (content, n) = self.elem_content(e, name)?;
                    nested_nodes.extend(n.map(|n| (content.clone(), n)));
                    let (xml, var, content) = (&e.xml, id(&e.slot), id(&content));
                    variants.push(quote!(#[serde(rename = #xml)] #var(#content)));
                }
                Item::Flat { .. } => {}
                Item::Group { .. } => return Err("internal: group in the read model".into()),
            }
        }
        if !variants.is_empty() {
            fields.push(quote! {
                #[serde(rename = "$value")]
                pub(crate) value: Vec<#child>
            });
            out.push(quote! {
                #[derive(serde::Deserialize)]
                pub(crate) enum #child {
                    #(#variants,)*
                    #[serde(other)]
                    Unknown,
                }
            });
        }
        let name_id = id(name);
        out.push(quote! {
            #[derive(Default, serde::Deserialize)]
            #[serde(default)]
            pub(crate) struct #name_id {
                #(#fields,)*
            }
        });
        for (n, node) in nested_nodes {
            self.read_node_types(out, &n, node, false)?;
        }
        Ok(())
    }

    /// The elements of a choice as read: the first variant of each element
    /// name.
    fn read_arms(&self, c: &Inst) -> Res<Vec<Arm>> {
        let mut seen = BTreeSet::new();
        let mut arms = self.arms(c)?;
        arms.retain(|arm| seen.insert(arm.xml.clone()));
        Ok(arms)
    }

    /// `match c { … }` converting a child `c` of the read node `owner` into
    /// `Some` choice `c`, or `None` for other elements.
    fn read_choice_match(&self, c: &Inst, owner: &str) -> Res<TokenStream> {
        let rust = Self::rust(c);
        let child = format_ident!("{owner}__Child");
        let mut arms = Vec::new();
        for arm in self.read_arms(c)? {
            let var = format_ident!("c_{}", arm.ident());
            let ctor = match arm.variant {
                Some(j) => {
                    let v = id(&self.vars(c)?[j].ident);
                    Some(quote!(#rust::#v))
                }
                None => None,
            };
            let wrap = |inner: TokenStream| match &ctor {
                Some(ctor) => quote!(#inner.map(#ctor)),
                None => inner,
            };
            arms.push(match &arm.content {
                ArmContent::Unit => quote!(read::#child::#var => Some(Ok(#ctor))),
                ArmContent::Str => {
                    quote!(read::#child::#var(x) => Some(Ok(#ctor(x.trim().to_owned()))))
                }
                ArmContent::Value(i) => {
                    let p = format_ident!("p_{}", self.ident(i));
                    let conv = wrap(quote!(#p(x.trim())));
                    quote!(read::#child::#var(x) => Some(#conv))
                }
                ArmContent::Struct(i) => {
                    let r = format_ident!("r_{}", self.ident(i));
                    let conv = wrap(quote!(#r(x, v)));
                    quote!(read::#child::#var(x) => Some(#conv))
                }
            });
        }
        Ok(quote!(match c { #(#arms,)* _ => None }))
    }

    /// Iterator over the read elements at `slots` from `src`, a node of type
    /// `owner`.
    fn access_iter(src: &TokenStream, owner: &str, slots: &[&str]) -> TokenStream {
        let pick = |k: usize| {
            let child = format_ident!("{}__Child", nested(owner, &slots[..k]));
            let var = id(slots[k]);
            quote!(filter_map(|c| match c { read::#child::#var(x) => Some(x), _ => None }))
        };
        let first = pick(0);
        let mut out = quote!(#src.value.iter().#first);
        for k in 1..slots.len() {
            let next = pick(k);
            out = quote!(#out.flat_map(|a| a.value.iter().#next));
        }
        out
    }

    /// Expression converting one read element `x` of a leaf; `owner` is the
    /// read struct that holds the element.
    fn read_leaf(
        &self,
        leaf: &Leaf,
        elem: &Elem,
        inner: &CTy,
        x: &TokenStream,
        owner: &str,
    ) -> Res<TokenStream> {
        if let Some(m) = &elem.merged {
            let pos = elem
                .leaves
                .iter()
                .position(|l| l.tag == leaf.tag)
                .ok_or("internal: leaf expected")?;
            let layout = m.layouts[pos];
            let mname = format!("{owner}__{}", elem.slot);
            let mtype = id(&mname);
            return match &leaf.ty {
                LeafTy::Version => {
                    let text = |member| -> Res<TokenStream> {
                        let iter = Self::access_iter(
                            x,
                            &mname,
                            &m.node.get(Tag::new(layout, member))?.slots,
                        );
                        Ok(quote!(#iter.next().map_or("", |t| t.trim())))
                    };
                    let (number, date) = (text(0)?, text(1)?);
                    Ok(quote!(crate::Version::read_texts(#number, #date)))
                }
                LeafTy::Struct(i) => {
                    let body = self.read_struct_expr(i, &m.node, layout, &mname)?;
                    Ok(quote!((|r: &read::#mtype| -> Result<_, Error> { Ok(#body) })(#x)))
                }
                LeafTy::OneOf(i) => {
                    let body = self.read_one_of_body(i, &m.node, layout, &mname, None)?;
                    Ok(quote!((|r: &read::#mtype| -> Result<Option<_>, Error> { #body })(#x)))
                }
                LeafTy::Text | LeafTy::Plain(_) => Err("internal: text merged".into()),
            };
        }
        Ok(match (&leaf.ty, inner) {
            (LeafTy::Text, CTy::Str) => quote!(Ok::<_, Error>(#x.trim().to_owned())),
            (LeafTy::Text, CTy::Inst(i)) => {
                let p = format_ident!("p_{}", self.ident(i));
                quote!(#p(#x.trim()))
            }
            (LeafTy::Struct(i), _) => {
                let r = format_ident!("r_{}", self.ident(i));
                quote!(#r(#x, v))
            }
            (LeafTy::OneOf(i), _) => {
                let r = format_ident!("ro_{}", self.ident(i));
                quote!(#r(#x, v))
            }
            _ => return Err("internal: leaf type".into()),
        })
    }

    /// What a missing required element is read from: an empty element.
    fn empty_element(&self, elem: &Elem, owner: &str, leaf: &Leaf) -> TokenStream {
        if elem.merged.is_some() {
            let t = format_ident!("{owner}__{}", elem.slot);
            return quote!(&read::#t::default());
        }
        match &leaf.ty {
            LeafTy::Struct(i) | LeafTy::OneOf(i) => {
                let t = id(&self.ident(i));
                quote!(&read::#t::default())
            }
            _ => quote!(""),
        }
    }

    /// Converts the elements `found` (`Vec<&T>`) of a member by its shape.
    fn read_by_shape(
        &self,
        shape: Shape,
        (elem, leaf): (&Elem, &Leaf),
        inner: &CTy,
        owner: &str,
        missing: &str,
    ) -> Res<TokenStream> {
        let x = quote!(x);
        let conv = self.read_leaf(leaf, elem, inner, &x, owner)?;
        if let LeafTy::OneOf(_) = leaf.ty {
            return match shape {
                Shape::Opt => Ok(quote!(match found.first() { Some(x) => #conv?, None => None })),
                Shape::One => Ok(quote! {
                    match found.first() {
                        Some(x) => #conv?.unwrap_or_default(),
                        None => Default::default(),
                    }
                }),
                Shape::Vec => Err("`one_of` holds one value".into()),
            };
        }
        Ok(match shape {
            Shape::Opt => quote!(match found.first() { Some(x) => Some(#conv?), None => None }),
            Shape::Vec => quote!(found.iter().map(|x| #conv).collect::<Result<Vec<_>, Error>>()?),
            Shape::One => {
                let empty = match (&leaf.ty, inner, &elem.merged) {
                    (LeafTy::Text, CTy::Str, None) => quote!(Ok::<_, Error>(String::new())),
                    (LeafTy::Text, CTy::Inst(i), None) => {
                        let p = format_ident!("p_{}", self.ident(i));
                        quote!(#p(""))
                    }
                    _ => {
                        let e = self.empty_element(elem, owner, leaf);
                        self.read_leaf(leaf, elem, inner, &e, owner)?
                    }
                };
                quote! {
                    match found.first() {
                        Some(x) => #conv?,
                        None => #empty.map_err(|_| Error::Missing(#missing.to_owned()))?,
                    }
                }
            }
        })
    }

    /// Parses the text `t` of an attribute or of an element's own text.
    fn parse_text(&self, inner: &CTy, t: &TokenStream) -> Res<TokenStream> {
        Ok(match inner {
            CTy::Str => quote!(Ok::<_, Error>(#t.to_owned())),
            CTy::Inst(i) if self.is_value(i) => {
                let p = format_ident!("p_{}", self.ident(i));
                quote!(#p(#t))
            }
            _ => return Err("attributes and text hold strings or values".into()),
        })
    }

    /// The value of an attribute; trimmed unless `raw`.
    fn read_attr(
        &self,
        raw: bool,
        node: &Node,
        tag: Tag,
        shape: Shape,
        inner: &CTy,
    ) -> Res<TokenStream> {
        let slot = id(node.get(tag)?.slots[0]);
        let value = if raw {
            quote!(r.#slot.as_deref())
        } else {
            quote!(r.#slot.as_deref().map(str::trim))
        };
        let parse = self.parse_text(inner, &quote!(t))?;
        Ok(match shape {
            Shape::Opt => quote!(#value.map(|t| #parse).transpose()?),
            Shape::One => quote!({
                let t = #value.unwrap_or_default();
                #parse?
            }),
            Shape::Vec => return Err("an attribute holds one value".into()),
        })
    }

    /// The element's own text; trimmed unless `raw`, empty is `None`.
    fn read_text(&self, raw: bool, shape: Shape, inner: &CTy) -> Res<TokenStream> {
        let text = if raw {
            quote!(r.text.as_str())
        } else {
            quote!(r.text.trim())
        };
        let parse = self.parse_text(inner, &quote!(t))?;
        Ok(match shape {
            Shape::Opt => quote!({
                let t = #text;
                if t.is_empty() { None } else { Some(#parse?) }
            }),
            Shape::One => quote!({
                let t = #text;
                #parse?
            }),
            Shape::Vec => return Err("the text holds one value".into()),
        })
    }

    /// Struct expression converting the read node `r` of type `read::{owner}`.
    fn read_struct_expr(
        &self,
        inst: &Inst,
        node: &Node,
        layout: usize,
        owner: &str,
    ) -> Res<TokenStream> {
        let mut fields = Vec::new();
        for (m, f) in self.fields(inst)?.iter().enumerate() {
            let ty = self.resolve(&f.ty, inst.arg.as_ref())?;
            let (shape, inner) = ty.shape();
            let tag = Tag::new(layout, m);
            let expr = match &f.map {
                Map::Attr { raw, .. } => self.read_attr(*raw, node, tag, shape, inner)?,
                Map::Text { raw } => self.read_text(*raw, shape, inner)?,
                Map::Children => {
                    let CTy::Inst(c) = inner else {
                        return Err("`children` needs a Vec of a choice".into());
                    };
                    let mut pick = self.read_choice_match(c, owner)?;
                    if self.plain.contains(inst) {
                        // Plain text of a version without structure.
                        let p = self.plain_text(inst)?;
                        let (var, holder) = (id(&p.variant), Self::rust(&p.holder));
                        let (choice, text) = (Self::rust(&p.choice), id(&p.text));
                        let child = format_ident!("{owner}__Child");
                        pick = quote!(match c {
                            read::#child::x_text(t) => Some(Ok(#choice::#var(#holder {
                                #text: t.clone(),
                                ..Default::default()
                            }))),
                            c => #pick,
                        });
                    }
                    quote! {
                        r.value
                            .iter()
                            .filter_map(|c| #pick)
                            .collect::<Result<Vec<_>, Error>>()?
                    }
                }
                Map::OneOf(p) if p == "." => {
                    let CTy::Inst(e) = inner else {
                        return Err("`one_of` needs an enum".into());
                    };
                    let body = self.read_one_of_body(e, node, layout, owner, Some(m))?;
                    let owner_t = id(owner);
                    let call =
                        quote!((|r: &read::#owner_t| -> Result<Option<_>, Error> { #body })(r)?);
                    match shape {
                        Shape::Opt => call,
                        Shape::One => quote!(#call.unwrap_or_default()),
                        Shape::Vec => return Err("`one_of` holds one value".into()),
                    }
                }
                Map::Flatten(_) => self.read_flat(node, tag, shape, inner, owner)?,
                Map::Element(_) | Map::OneOf(_) => {
                    let (acc, elem, leaf) = node.leaf(tag)?;
                    let found = Self::access_iter(&quote!(r), owner, &acc.slots);
                    let parent = acc.parent(owner);
                    let conv =
                        self.read_by_shape(shape, (elem, &leaf), inner, &parent, f.name())?;
                    quote!({
                        let found = #found.collect::<Vec<_>>();
                        #conv
                    })
                }
            };
            let field = id(&f.ident);
            fields.push(quote!(#field: #expr));
        }
        let rust = Self::rust(inst);
        Ok(quote!(#rust { #(#fields,)* }))
    }

    /// A `flatten` field: a struct from the elements of `r`, or groups of
    /// them. A new group starts where an element comes before the previous
    /// one in the struct, or repeats though it is single.
    fn read_flat(
        &self,
        node: &Node,
        tag: Tag,
        shape: Shape,
        inner: &CTy,
        owner: &str,
    ) -> Res<TokenStream> {
        let CTy::Inst(inst) = inner else {
            return Err("`flatten` needs a struct".into());
        };
        let acc = node.get(tag)?;
        let Item::Flat { layout, .. } = acc.item else {
            return Err("internal: flat item expected".into());
        };
        if shape == Shape::One {
            if !acc.slots.is_empty() {
                return Err("a single `flatten` struct has no path".into());
            }
            return self.read_struct_expr(inst, node, *layout, owner);
        }
        let parent = nested(owner, &acc.slots);
        let pnode = node.at(&acc.slots)?;
        let child = format_ident!("{parent}__Child");
        let mut arms = Vec::new();
        for item in &pnode.items {
            match item {
                Item::Elem(e) if e.leaves.iter().any(|l| l.tag.layout == *layout) => {
                    let [leaf] = e.leaves.as_slice() else {
                        return Err(format!("element `{}` is also outside the group", e.xml).into());
                    };
                    let (var, member, vec) = (id(&e.slot), leaf.tag.member, leaf.vec);
                    arms.push(quote!(read::#child::#var(_) => Some((#member, #vec))));
                }
                Item::Value { tag: t, inst, .. } if t.layout == *layout => {
                    let member = t.member;
                    for arm in self.read_arms(inst)? {
                        let var = format_ident!("c_{}", arm.ident());
                        arms.push(quote!(read::#child::#var(..) => Some((#member, true))));
                    }
                }
                _ => {}
            }
        }
        let src = if acc.slots.is_empty() {
            quote!(Some(r))
        } else {
            let iter = Self::access_iter(&quote!(r), owner, &acc.slots);
            quote!(#iter.next())
        };
        let body = self.read_struct_expr(inst, pnode, *layout, &parent)?;
        Ok(quote!({
            struct G<'a> {
                value: Vec<&'a read::#child>,
            }
            let mut groups: Vec<Vec<&read::#child>> = Vec::new();
            if let Some(src) = #src {
                let mut last: Option<usize> = None;
                for c in &src.value {
                    let Some((pos, repeated)) = (match c { #(#arms,)* _ => None }) else {
                        continue;
                    };
                    let next = match last {
                        None => true,
                        Some(l) => pos < l || (pos == l && !repeated),
                    };
                    if next {
                        groups.push(Vec::new());
                    }
                    last = Some(pos);
                    if let Some(g) = groups.last_mut() {
                        g.push(c);
                    }
                }
            }
            groups
                .into_iter()
                .map(|value| -> Result<_, Error> {
                    let r = &G { value };
                    Ok(#body)
                })
                .collect::<Result<Vec<_>, Error>>()?
        }))
    }

    /// Statements returning the first variant of the `one_of` enum `e` whose
    /// elements are present in `r`, else `Ok(None)`. With `member`, the
    /// variants are inlined into a struct as that field.
    fn read_one_of_body(
        &self,
        e: &Inst,
        node: &Node,
        layout: usize,
        owner: &str,
        member: Option<usize>,
    ) -> Res<TokenStream> {
        let rust = Self::rust(e);
        let r = quote!(r);
        let mut tests = Vec::new();
        for (j, var) in self.vars(e)?.iter().enumerate() {
            let tag = match member {
                Some(m) => Tag {
                    variant: Some(j),
                    ..Tag::new(layout, m)
                },
                None => Tag::new(layout, j),
            };
            let (acc, elem, leaf) = node.leaf(tag)?;
            let ty = var.ty.as_ref().ok_or("`one_of` variants hold a field")?;
            let vt = self.resolve(ty, e.arg.as_ref())?;
            let (shape, inner) = vt.shape();
            let iter = Self::access_iter(&r, owner, &acc.slots);
            let parent = acc.parent(owner);
            let conv = match shape {
                Shape::Vec => {
                    let x = self.read_leaf(&leaf, elem, inner, &quote!(x), &parent)?;
                    quote!(found.iter().map(|x| #x).collect::<Result<Vec<_>, Error>>()?)
                }
                Shape::One => {
                    let x = self.read_leaf(&leaf, elem, inner, &quote!(found[0]), &parent)?;
                    quote!(#x?)
                }
                Shape::Opt => {
                    let x = self.read_leaf(&leaf, elem, inner, &quote!(found[0]), &parent)?;
                    quote!(Some(#x?))
                }
            };
            let var = id(&var.ident);
            tests.push(quote! {
                let found = #iter.collect::<Vec<_>>();
                if !found.is_empty() {
                    return Ok(Some(#rust::#var(#conv)));
                }
            });
        }
        Ok(quote!(#({ #tests })* Ok(None)))
    }

    /// `r_*` for a struct, `ro_*` for a `one_of` enum.
    pub(crate) fn read_fn(&self, i: &Inst, node: &Node, layout: usize) -> Res<TokenStream> {
        let ident = self.ident(i);
        let t = id(&ident);
        let rust = Self::rust(i);
        Ok(match self.def(&i.name)?.kind {
            Kind::Struct(_) => {
                let f = format_ident!("r_{ident}");
                let body = self.read_struct_expr(i, node, layout, &ident)?;
                quote! {
                    pub(crate) fn #f(r: &read::#t, v: crate::Version) -> Result<#rust, Error> {
                        Ok(#body)
                    }
                }
            }
            Kind::OneOf(_) => {
                let f = format_ident!("ro_{ident}");
                let body = self.read_one_of_body(i, node, layout, &ident, None)?;
                quote! {
                    pub(crate) fn #f(
                        r: &read::#t,
                        v: crate::Version,
                    ) -> Result<Option<#rust>, Error> {
                        #body
                    }
                }
            }
            _ => TokenStream::new(),
        })
    }

    /// `read_document`: parses the text, takes the version from `GAEBInfo`
    /// and converts the document.
    pub(crate) fn read_document(
        &self,
        tops: &std::collections::BTreeMap<Inst, (Node, usize)>,
    ) -> Res<TokenStream> {
        let root = Inst {
            name: ROOT.to_owned(),
            arg: None,
        };
        let (node, layout) = tops.get(&root).ok_or("no root type")?;
        let (m, f) = self
            .fields(&root)?
            .iter()
            .enumerate()
            .find(|(_, f)| matches!(&f.ty, crate::Ty::Named(n, None) if n == VERSION))
            .ok_or("the root needs a `Version` field")?;
        let (acc, elem, leaf) = node.leaf(Tag::new(*layout, m))?;
        let conv = self.read_leaf(&leaf, elem, &CTy::Version, &quote!(x), &acc.parent(ROOT))?;
        let iter = Self::access_iter(&quote!(r), ROOT, &acc.slots);
        let missing = f.name();
        let (root_t, root_r) = (id(ROOT), format_ident!("r_{ROOT}"));
        let bom = '\u{feff}';
        Ok(quote! {
            pub(crate) fn read_document(text: &str) -> Result<crate::#root_t, Error> {
                let r: read::#root_t =
                    quick_xml::de::from_str(text.strip_prefix(#bom).unwrap_or(text))?;
                let v = match #iter.next() {
                    Some(x) => #conv?,
                    None => return Err(Error::Missing(#missing.to_owned())),
                };
                #root_r(&r, v)
            }
        })
    }

    /// `p_*`: parses the text of a value enum.
    pub(crate) fn parse_value_fn(&self, i: &Inst) -> Res<TokenStream> {
        let rust = Self::rust(i);
        let f = format_ident!("p_{}", self.ident(i));
        let mut arms = Vec::new();
        let mut fallback = quote!(Err(Error::InvalidValue(t.to_owned())));
        for var in self.vars(i)? {
            let v = id(&var.ident);
            if var.other.is_some() {
                fallback = quote!(Ok(#rust::#v(t.to_owned())));
            } else {
                let value = var
                    .value
                    .as_ref()
                    .ok_or_else(|| crate::Error::at(&var.loc, "needs `value` or `other`"))?;
                arms.push(quote!(#value => Ok(#rust::#v)));
            }
        }
        Ok(quote! {
            pub(crate) fn #f(t: &str) -> Result<#rust, Error> {
                match t {
                    #(#arms,)*
                    _ => #fallback,
                }
            }
        })
    }
}
