//! Element trees: where each member of a type lives in the XML of the read
//! model and of each write model.
//!
//! Fields that share an element are merged into it, e.g. `GAEBInfo` holds
//! the version and the creation data. Reading merges all elements of the same
//! name; writing merges only consecutive ones, so that the element order of
//! the model is kept.

use crate::annotations::{FieldDef, Map};
use crate::condition::{CondCx, available};
use crate::{CTy, Gen, Inst, Kind, Res, Shape};

/// Which model a tree is built for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Read,
    /// Write model of the version with this index.
    Write(usize),
}

/// Identifies a member: struct field or `one_of` variant.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Tag {
    /// Number of the struct or `one_of` enum within its tree.
    pub(crate) layout: usize,
    /// Field or variant index.
    pub(crate) member: usize,
    /// Variant of a `one_of` field without path, inlined into the struct.
    pub(crate) variant: Option<usize>,
}

impl Tag {
    pub(crate) fn new(layout: usize, member: usize) -> Self {
        Self {
            layout,
            member,
            variant: None,
        }
    }
}

/// Content of an element that belongs to one member.
#[derive(Clone, Debug)]
pub(crate) enum LeafTy {
    Text,
    Struct(Inst),
    OneOf(Inst),
    Version,
}

#[derive(Clone, Debug)]
pub(crate) struct Leaf {
    pub(crate) tag: Tag,
    pub(crate) ty: LeafTy,
    /// Repeated element.
    pub(crate) vec: bool,
    /// Always written in this version (write model only).
    pub(crate) always: bool,
}

#[derive(Debug)]
pub(crate) enum Item {
    Attr {
        xml: String,
        slot: String,
        tag: Tag,
        always: bool,
    },
    Text {
        tag: Tag,
    },
    /// Children of a choice, in document order.
    Value {
        tag: Tag,
        choice: String,
        inst: Inst,
    },
    Elem(Elem),
}

#[derive(Debug, Default)]
pub(crate) struct Elem {
    pub(crate) xml: String,
    pub(crate) slot: String,
    pub(crate) leaves: Vec<Leaf>,
    /// Elements below, for paths like `Award/BoQ`.
    pub(crate) sub: Node,
    pub(crate) merged: Option<Merged>,
}

/// Content of an element shared by several members.
#[derive(Debug, Default)]
pub(crate) struct Merged {
    pub(crate) node: Node,
    /// Layout of each leaf, in the order of the leaves.
    pub(crate) layouts: Vec<usize>,
}

#[derive(Debug, Default)]
pub(crate) struct Node {
    pub(crate) items: Vec<Item>,
}

/// Where a member lives: the slots from the node to the item.
pub(crate) struct Access<'a> {
    pub(crate) slots: Vec<&'a str>,
    pub(crate) item: &'a Item,
}

impl Access<'_> {
    /// Name of the generated struct that holds the element of the access.
    pub(crate) fn parent(&self, owner: &str) -> String {
        nested(owner, &self.slots[..self.slots.len() - 1])
    }
}

impl Elem {
    pub(crate) fn is_merged(&self) -> bool {
        self.leaves.len() > 1
            || self.leaves.iter().any(|l| matches!(l.ty, LeafTy::Version))
            || (!self.leaves.is_empty() && !self.sub.items.is_empty())
    }

    pub(crate) fn is_wrapper(&self) -> bool {
        self.leaves.is_empty()
    }

    /// Generated struct of the element's content: merged node or wrapper.
    pub(crate) fn content_node(&self) -> Option<&Node> {
        match &self.merged {
            Some(m) => Some(&m.node),
            None if self.is_wrapper() => Some(&self.sub),
            None => None,
        }
    }
}

impl Node {
    fn slot_name(&self, base: &str) -> String {
        let taken = |s: &str| {
            self.items.iter().any(|i| match i {
                Item::Attr { slot, .. } => slot == s,
                Item::Elem(e) => e.slot == s,
                Item::Text { .. } => s == "text",
                Item::Value { .. } => s == "value",
            })
        };
        let mut name = base.to_owned();
        let mut k = 2;
        while taken(&name) {
            name = format!("{base}_{k}");
            k += 1;
        }
        name
    }

    /// The item of a tag, not looking into merged elements.
    pub(crate) fn find(&self, tag: Tag) -> Option<Access<'_>> {
        for item in &self.items {
            match item {
                Item::Attr { tag: t, slot, .. } if *t == tag => {
                    return Some(Access {
                        slots: vec![slot],
                        item,
                    });
                }
                Item::Text { tag: t } | Item::Value { tag: t, .. } if *t == tag => {
                    return Some(Access {
                        slots: Vec::new(),
                        item,
                    });
                }
                Item::Elem(e) => {
                    if e.leaves.iter().any(|l| l.tag == tag) {
                        return Some(Access {
                            slots: vec![&e.slot],
                            item,
                        });
                    }
                    if let Some(mut found) = e.sub.find(tag) {
                        found.slots.insert(0, &e.slot);
                        return Some(found);
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// Like [`Node::find`], but an error if the member has no item.
    pub(crate) fn get(&self, tag: Tag) -> Res<Access<'_>> {
        self.find(tag)
            .ok_or_else(|| format!("internal: no item for {tag:?}").into())
    }

    /// The access of a member with an element, the element and its leaf.
    pub(crate) fn leaf(&self, tag: Tag) -> Res<(Access<'_>, &Elem, Leaf)> {
        let acc = self.get(tag)?;
        let Item::Elem(elem) = acc.item else {
            return Err("internal: element expected".into());
        };
        let leaf = elem
            .leaves
            .iter()
            .find(|l| l.tag == tag)
            .ok_or("internal: leaf expected")?;
        Ok((acc, elem, leaf.clone()))
    }
}

/// Name of the generated struct of the element at `slots` below `owner`.
pub(crate) fn nested(owner: &str, slots: &[&str]) -> String {
    let mut out = owner.to_owned();
    for s in slots {
        out.push_str("__");
        out.push_str(s);
    }
    out
}

/// An XML name as part of a Rust identifier.
fn sanitize(xml: &str) -> String {
    xml.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

fn segments(path: &str) -> Vec<String> {
    path.split('/')
        .filter(|s| *s != ".")
        .map(str::to_owned)
        .collect()
}

/// A member to add to a node, collected before the node is changed.
enum Plan {
    Attr(String, Tag, bool),
    Text(Tag),
    Value(Tag, String, Inst),
    Elem(Vec<String>, Leaf),
}

/// How a write model holds an element.
pub(crate) enum Container {
    Plain,
    Opt,
    Vec,
}

pub(crate) fn container(e: &Elem) -> Container {
    if e.is_wrapper() {
        Container::Opt
    } else if e.leaves.iter().any(|l| l.vec) {
        Container::Vec
    } else if e.leaves.iter().any(|l| l.always) {
        Container::Plain
    } else {
        Container::Opt
    }
}

fn add_elem(node: &mut Node, segs: &[String], leaf: Leaf, mode: Mode) -> Res<()> {
    let (first, rest) = segs.split_first().ok_or("empty path")?;
    let pos = match mode {
        Mode::Write(_) => match node.items.last() {
            Some(Item::Elem(e))
                if &e.xml == first
                    && (!rest.is_empty() || (!leaf.vec && !e.leaves.iter().any(|l| l.vec))) =>
            {
                Some(node.items.len() - 1)
            }
            _ => None,
        },
        Mode::Read => node
            .items
            .iter()
            .position(|i| matches!(i, Item::Elem(e) if &e.xml == first)),
    };
    let idx = if let Some(i) = pos {
        i
    } else {
        let slot = node.slot_name(&format!("e_{}", sanitize(first)));
        node.items.push(Item::Elem(Elem {
            xml: first.clone(),
            slot,
            ..Elem::default()
        }));
        node.items.len() - 1
    };
    let Some(Item::Elem(e)) = node.items.get_mut(idx) else {
        return Err("internal: element expected".into());
    };
    if rest.is_empty() {
        e.leaves.push(leaf);
        Ok(())
    } else {
        add_elem(&mut e.sub, rest, leaf, mode)
    }
}

impl Gen {
    fn layout(&mut self) -> usize {
        self.next_layout += 1;
        self.next_layout
    }

    /// Type of the content of `e` in the struct `owner`: the generated struct
    /// `{owner}__{slot}` of a merged or wrapper element, returned with its node,
    /// or the type of the only leaf.
    pub(crate) fn elem_content<'a>(
        &self,
        e: &'a Elem,
        owner: &str,
    ) -> Res<(String, Option<&'a Node>)> {
        if let Some(n) = e.content_node() {
            return Ok((format!("{owner}__{}", e.slot), Some(n)));
        }
        let ty = match &e.leaves[0].ty {
            LeafTy::Text => "String".to_owned(),
            LeafTy::Struct(i) | LeafTy::OneOf(i) => self.ident(i),
            LeafTy::Version => return Err("internal: Version not merged".into()),
        };
        Ok((ty, None))
    }

    pub(crate) fn leaf_ty(&self, t: &CTy, one_of: bool) -> Res<LeafTy> {
        Ok(match t {
            CTy::Str => LeafTy::Text,
            CTy::Version => LeafTy::Version,
            CTy::Inst(i) if one_of => LeafTy::OneOf(i.clone()),
            CTy::Inst(i) => match &self.def(&i.name)?.kind {
                Kind::Value(_) => LeafTy::Text,
                Kind::Struct(_) => LeafTy::Struct(i.clone()),
                _ => return Err(format!("`{}` cannot be an element", i.name).into()),
            },
            CTy::Opt(_) | CTy::Vec(_) => return Err("nested Option or Vec".into()),
        })
    }

    /// The `one_of` variants of `e` as elements, tagged by `tag(j)`.
    fn one_of_plan(&self, e: &Inst, mode: Mode, tag: impl Fn(usize) -> Tag) -> Res<Vec<Plan>> {
        let mut plan = Vec::new();
        for (j, var) in self.vars(e)?.iter().enumerate() {
            if let Mode::Write(v) = mode
                && !available(var.since.as_ref(), var.until.as_ref(), v)
            {
                continue;
            }
            let ty = var.ty.as_ref().ok_or("`one_of` variants hold a field")?;
            let vt = self.resolve(ty, e.arg.as_ref())?;
            let (vs, vi) = vt.shape();
            let path = var.path.as_ref().ok_or("`one_of` variants need `path`")?;
            plan.push(Plan::Elem(
                segments(path),
                Leaf {
                    tag: tag(j),
                    ty: self.leaf_ty(vi, false)?,
                    vec: vs == Shape::Vec,
                    always: false,
                },
            ));
        }
        Ok(plan)
    }

    /// The members of one field.
    fn field_plan(&self, f: &FieldDef, inst: &Inst, mode: Mode, tag: Tag) -> Res<Vec<Plan>> {
        let t = self.resolve(&f.ty, inst.arg.as_ref())?;
        let (shape, inner) = t.shape();
        let always = match mode {
            Mode::Read => false,
            Mode::Write(v) => {
                if !available(f.since.as_ref(), f.until.as_ref(), v) {
                    return Ok(Vec::new());
                }
                let cx = CondCx {
                    v,
                    tc: self.tc(inst),
                };
                shape == Shape::One || cx.always(f.required.as_deref(), &self.phases(v)?)?
            }
        };
        Ok(match &f.map {
            Map::Attr(n) => vec![Plan::Attr(n.clone(), tag, always)],
            Map::Text(_) => vec![Plan::Text(tag)],
            Map::Children => {
                let CTy::Inst(i) = inner else {
                    return Err("`children` needs a Vec of a choice".into());
                };
                vec![Plan::Value(tag, self.choice_ident(i)?, i.clone())]
            }
            Map::OneOf(p) if p == "." => {
                let CTy::Inst(e) = inner else {
                    return Err("`one_of` needs an enum".into());
                };
                self.one_of_plan(e, mode, |j| Tag {
                    variant: Some(j),
                    ..tag
                })?
            }
            Map::Element(n) | Map::OneOf(n) => vec![Plan::Elem(
                segments(n),
                Leaf {
                    tag,
                    ty: self.leaf_ty(inner, matches!(f.map, Map::OneOf(_)))?,
                    vec: shape == Shape::Vec,
                    always,
                },
            )],
        })
    }

    /// Adds the members of a struct to `node`; returns its layout.
    fn add_struct(&mut self, node: &mut Node, inst: &Inst, mode: Mode) -> Res<usize> {
        let layout = self.layout();
        let mut plan = Vec::new();
        for (m, f) in self.fields(inst)?.iter().enumerate() {
            let p = self
                .field_plan(f, inst, mode, Tag::new(layout, m))
                .map_err(|e| e.or_at(&f.loc))?;
            plan.extend(p);
        }
        apply(node, plan, mode)?;
        Ok(layout)
    }

    /// Adds the alternatives of a `one_of` enum to `node`; returns its layout.
    fn add_one_of(&mut self, node: &mut Node, inst: &Inst, mode: Mode) -> Res<usize> {
        let layout = self.layout();
        let plan = self.one_of_plan(inst, mode, |j| Tag::new(layout, j))?;
        apply(node, plan, mode)?;
        Ok(layout)
    }

    /// The two elements of the version, number and date, as members 0 and 1.
    fn add_version(&mut self, node: &mut Node, mode: Mode) -> Res<usize> {
        let layout = self.layout();
        for (member, xml) in ["Version", "VersDate"].into_iter().enumerate() {
            let leaf = Leaf {
                tag: Tag::new(layout, member),
                ty: LeafTy::Text,
                vec: false,
                always: mode != Mode::Read,
            };
            add_elem(node, &[xml.to_owned()], leaf, mode)?;
        }
        Ok(layout)
    }

    /// Builds the content of merged elements.
    fn finalize(&mut self, node: &mut Node, mode: Mode) -> Res<()> {
        for item in &mut node.items {
            let Item::Elem(e) = item else { continue };
            self.finalize(&mut e.sub, mode)?;
            if !e.is_merged() {
                continue;
            }
            if e.leaves.iter().any(|l| l.vec) {
                return Err(format!("element `{}` is shared by a repeated field", e.xml).into());
            }
            let mut m = std::mem::take(&mut e.sub);
            let mut layouts = Vec::new();
            for leaf in &e.leaves {
                let layout = match &leaf.ty {
                    LeafTy::Version => self.add_version(&mut m, mode)?,
                    LeafTy::Struct(i) => self.add_struct(&mut m, i, mode)?,
                    LeafTy::OneOf(i) => self.add_one_of(&mut m, i, mode)?,
                    LeafTy::Text => {
                        return Err(format!("text element `{}` is shared", e.xml).into());
                    }
                };
                layouts.push(layout);
            }
            self.finalize(&mut m, mode)?;
            e.merged = Some(Merged { node: m, layouts });
        }
        Ok(())
    }

    /// The element tree of a struct or `one_of` enum and its layout.
    pub(crate) fn top(&mut self, inst: &Inst, mode: Mode) -> Res<(Node, usize)> {
        let mut node = Node::default();
        let layout = match &self.def(&inst.name)?.kind {
            Kind::Struct(_) => self.add_struct(&mut node, inst, mode)?,
            Kind::OneOf(_) => self.add_one_of(&mut node, inst, mode)?,
            _ => return Err("internal: no element content".into()),
        };
        self.finalize(&mut node, mode)?;
        Ok((node, layout))
    }
}

fn apply(node: &mut Node, plan: Vec<Plan>, mode: Mode) -> Res<()> {
    for p in plan {
        match p {
            Plan::Attr(xml, tag, always) => {
                let slot = format!("a_{}", sanitize(&xml));
                let twice = node
                    .items
                    .iter()
                    .any(|i| matches!(i, Item::Attr { slot: s, .. } if *s == slot));
                if twice {
                    return Err(format!("attribute `{xml}` twice in one element").into());
                }
                node.items.push(Item::Attr {
                    xml,
                    slot,
                    tag,
                    always,
                });
            }
            Plan::Text(tag) => node.items.push(Item::Text { tag }),
            Plan::Value(tag, choice, inst) => node.items.push(Item::Value { tag, choice, inst }),
            Plan::Elem(segs, leaf) => add_elem(node, &segs, leaf, mode)?,
        }
    }
    Ok(())
}
