//! Element trees: where each member of a type lives in the XML of the read
//! model and of each write model.
//!
//! Fields that share an element are merged into it, e.g. `GAEBInfo` holds
//! the version and the creation data. Reading merges all elements of the same
//! name; writing merges only consecutive ones, so that the element order of
//! the model is kept.

use crate::annotations::{FieldDef, Map};
use crate::condition::CondCx;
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
    /// A struct written as plain text (`plain`).
    Plain(Inst),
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
    /// The fields of a struct inlined into this node by `flatten`, with
    /// their layout. Reading also places repeated groups so.
    Flat {
        tag: Tag,
        layout: usize,
    },
    /// Repeated groups of elements in the write model: their own node, and
    /// in the XML one element after the other.
    Group {
        tag: Tag,
        slot: String,
        layout: usize,
        node: Node,
    },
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
                Item::Attr { slot, .. } | Item::Group { slot, .. } => slot == s,
                Item::Elem(e) => e.slot == s,
                Item::Text { .. } => s == "text",
                Item::Value { .. } => s == "value",
                Item::Flat { .. } => false,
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
                Item::Text { tag: t } | Item::Value { tag: t, .. } | Item::Flat { tag: t, .. }
                    if *t == tag =>
                {
                    return Some(Access {
                        slots: Vec::new(),
                        item,
                    });
                }
                Item::Group { tag: t, slot, .. } if *t == tag => {
                    return Some(Access {
                        slots: vec![slot],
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

    /// The node of the wrapper elements at `slots`.
    pub(crate) fn at(&self, slots: &[&str]) -> Res<&Node> {
        let mut cur = self;
        for s in slots {
            cur = cur
                .items
                .iter()
                .find_map(|i| match i {
                    Item::Elem(e) if e.slot == *s => Some(&e.sub),
                    _ => None,
                })
                .ok_or("internal: wrapper expected")?;
        }
        Ok(cur)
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
    Attr {
        xml: String,
        tag: Tag,
        always: bool,
    },
    Text(Tag),
    Value(Tag, String, Inst),
    Elem(Vec<String>, Leaf),
    /// The fields of a struct below the wrappers at `segs`.
    Flat {
        segs: Vec<String>,
        inner: Inst,
        repeated: bool,
        tag: Tag,
    },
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

/// Index of the element `xml` in `node` to add to, created if needed. Reading
/// merges all elements of a name; writing only consecutive ones, and only
/// wrappers or single elements.
fn elem_index(node: &mut Node, xml: &str, wrapper: bool, vec: bool, mode: Mode) -> usize {
    let pos = match mode {
        Mode::Write(_) => match node.items.last() {
            Some(Item::Elem(e))
                if e.xml == xml && (wrapper || (!vec && !e.leaves.iter().any(|l| l.vec))) =>
            {
                Some(node.items.len() - 1)
            }
            _ => None,
        },
        Mode::Read => node
            .items
            .iter()
            .position(|i| matches!(i, Item::Elem(e) if e.xml == xml)),
    };
    pos.unwrap_or_else(|| {
        let slot = node.slot_name(&format!("e_{}", sanitize(xml)));
        node.items.push(Item::Elem(Elem {
            xml: xml.to_owned(),
            slot,
            ..Elem::default()
        }));
        node.items.len() - 1
    })
}

/// The node inside the wrapper elements `segs`, created if needed.
fn sub_node<'a>(mut node: &'a mut Node, segs: &[String], mode: Mode) -> Res<&'a mut Node> {
    for seg in segs {
        let idx = elem_index(node, seg, true, false, mode);
        let Some(Item::Elem(e)) = node.items.get_mut(idx) else {
            return Err("internal: element expected".into());
        };
        node = &mut e.sub;
    }
    Ok(node)
}

fn add_elem(node: &mut Node, segs: &[String], leaf: Leaf, mode: Mode) -> Res<()> {
    let (last, wrappers) = segs.split_last().ok_or("empty path")?;
    let node = sub_node(node, wrappers, mode)?;
    let idx = elem_index(node, last, false, leaf.vec, mode);
    let Some(Item::Elem(e)) = node.items.get_mut(idx) else {
        return Err("internal: element expected".into());
    };
    e.leaves.push(leaf);
    Ok(())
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
            LeafTy::Text | LeafTy::Plain(_) => "String".to_owned(),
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
                && !var.span.has(v)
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
                if !f.span.has(v) {
                    return Ok(Vec::new());
                }
                let cx = CondCx {
                    v,
                    tc: self.tc(inst),
                };
                shape == Shape::One || cx.always(&f.required, &self.phases(v)?)
            }
        };
        Ok(match &f.map {
            Map::Attr { name, .. } => vec![Plan::Attr {
                xml: name.clone(),
                tag,
                always,
            }],
            Map::Text { .. } => vec![Plan::Text(tag)],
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
            Map::Flatten(n) => {
                let CTy::Inst(i) = inner else {
                    return Err("`flatten` needs a struct".into());
                };
                if shape == Shape::Opt {
                    return Err("`flatten` needs a struct or a Vec of structs".into());
                }
                vec![Plan::Flat {
                    segs: segments(n),
                    inner: i.clone(),
                    repeated: shape == Shape::Vec,
                    tag,
                }]
            }
            Map::Element(n) | Map::OneOf(n) => vec![Plan::Elem(
                segments(n),
                Leaf {
                    tag,
                    ty: match (mode, inner) {
                        (Mode::Write(version), CTy::Inst(plain)) if Self::plain_in(f, version) => {
                            LeafTy::Plain(plain.clone())
                        }
                        _ => self.leaf_ty(inner, matches!(f.map, Map::OneOf(_)))?,
                    },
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
        self.apply(node, plan, mode)?;
        Ok(layout)
    }

    /// Adds the alternatives of a `one_of` enum to `node`; returns its layout.
    fn add_one_of(&mut self, node: &mut Node, inst: &Inst, mode: Mode) -> Res<usize> {
        let layout = self.layout();
        let plan = self.one_of_plan(inst, mode, |j| Tag::new(layout, j))?;
        self.apply(node, plan, mode)?;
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
            if let Item::Group { node: group, .. } = item {
                self.finalize(group, mode)?;
                continue;
            }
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
                    LeafTy::Text | LeafTy::Plain(_) => {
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

    /// Adds the planned members to `node`.
    fn apply(&mut self, node: &mut Node, plan: Vec<Plan>, mode: Mode) -> Res<()> {
        for p in plan {
            match p {
                Plan::Attr { xml, tag, always } => {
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
                Plan::Value(tag, choice, inst) => {
                    node.items.push(Item::Value { tag, choice, inst });
                }
                Plan::Elem(segs, leaf) => add_elem(node, &segs, leaf, mode)?,
                Plan::Flat {
                    segs,
                    inner,
                    repeated,
                    tag,
                } => {
                    let sub = sub_node(node, &segs, mode)?;
                    if repeated && mode != Mode::Read {
                        let mut group = Node::default();
                        let layout = self.add_struct(&mut group, &inner, mode)?;
                        let slot = sub.slot_name(&format!("g_{}", sanitize(&inner.name)));
                        sub.items.push(Item::Group {
                            tag,
                            slot,
                            layout,
                            node: group,
                        });
                    } else {
                        let layout = self.add_struct(sub, &inner, mode)?;
                        sub.items.push(Item::Flat { tag, layout });
                    }
                }
            }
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
