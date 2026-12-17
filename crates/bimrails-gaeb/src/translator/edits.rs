//! Applies `BillEdit` operations to positions and categories of the central model.
//! An edit fails if it breaks the schema or introduces an OZ, element reference
//! or category tax finding the document did not have before.

use super::{Document, Node, award::framework_item, error, fields::token, parse};
use crate::{
    Diagnostic, SchemaValidator,
    generated::central as c,
    model::{self, Origin},
    rules::Issue,
};
use std::collections::{HashMap, HashSet};

fn unique<'a>(root: Node<'a, 'a>, id: &str) -> Result<Node<'a, 'a>, Diagnostic> {
    let id = token(id);
    let ns = root.tag_name().namespace();
    let mut matches = root
        .descendants()
        .filter(|n| n.tag_name().namespace() == ns)
        .filter(|n| n.attribute("ID").map(token) == Some(id));
    let element = matches
        .next()
        .ok_or_else(|| error(root, "edit.id", "unknown ID"))?;
    if matches.next().is_some() {
        return Err(error(element, "edit.id", "ambiguous ID"));
    }
    Ok(element)
}

fn container(name: &str) -> Option<&'static str> {
    match name {
        "BoQCtgy" => Some("BoQBody"),
        "Item" | "MarkupItem" => Some("Itemlist"),
        _ => framework_item(name).map(|_| "MastAgrItems"),
    }
}

// Identify a finding independently of byte offsets, which shift with every
// edit: by rule, the nearest element carrying an ID (GAEB xs:ID, unique in
// the document) and the path below it by element name and same-name position.
#[derive(Debug, Eq, Hash, PartialEq)]
struct Finding<'a> {
    code: &'static str,
    anchor: Option<&'a str>,
    path: Vec<(&'a str, usize)>,
}

struct Locator<'a> {
    root: Node<'a, 'a>,
    starts: HashMap<usize, Node<'a, 'a>>,
}

impl<'a> Locator<'a> {
    fn new(xml: &'a roxmltree::Document<'a>) -> Self {
        let root = xml.root_element();
        let starts = root
            .descendants()
            .filter(Node::is_element)
            .map(|n| (n.range().start, n))
            .collect();
        Self { root, starts }
    }

    fn element(&self, offset: usize) -> Node<'a, 'a> {
        if let Some(&node) = self.starts.get(&offset) {
            return node;
        }
        let mut node = self.root;
        while let Some(inner) = node
            .children()
            .find(|n| n.is_element() && n.range().contains(&offset))
        {
            node = inner;
        }
        node
    }

    fn finding(&self, issue: &Issue) -> Finding<'a> {
        let mut node = self.element(issue.offset.offset);
        let mut path = Vec::new();
        let anchor = loop {
            if let Some(id) = node.attribute("ID") {
                break Some(token(id));
            }
            let Some(parent) = node.parent_element() else {
                break None;
            };
            let name = node.tag_name().name();
            let index = node
                .prev_siblings()
                .filter(|n| n.is_element() && n.tag_name().name() == name)
                .count();
            path.push((name, index));
            node = parent;
        };
        Finding {
            code: issue.code,
            anchor,
            path,
        }
    }
}

// Each finding before the edit excuses one equal finding after it.
fn introduced<'a>(
    prior: &'a roxmltree::Document<'a>,
    before: &[Issue],
    current: &'a roxmltree::Document<'a>,
    after: Vec<Issue>,
) -> Option<Issue> {
    let mut known: HashMap<Finding<'a>, usize> = HashMap::new();
    let locator = Locator::new(prior);
    for issue in before {
        let count = known.entry(locator.finding(issue)).or_default();
        *count = count.saturating_add(1);
    }
    let locator = Locator::new(current);
    after
        .into_iter()
        .find(|issue| match known.get_mut(&locator.finding(issue)) {
            Some(count) if *count > 0 => {
                *count = count.saturating_sub(1);
                false
            }
            _ => true,
        })
}

// A schema violation independently of the indexes in its path, which shift
// with every insertion and removal: by code and message, the nearest element
// carrying an ID and the path below it.
#[derive(Debug, Eq, Hash, PartialEq)]
struct Violation {
    code: &'static str,
    message: String,
    anchor: Option<String>,
    below: Vec<String>,
}

fn violation(xml: &roxmltree::Document<'_>, issue: &Diagnostic) -> Violation {
    let mut anchor = None;
    let mut below = Vec::new();
    let mut node = Some(xml.root());
    for step in issue.path.as_deref().unwrap_or_default().split('/').skip(1) {
        let (name, position) = match step.split_once('[') {
            Some((name, rest)) => (
                name,
                rest.trim_end_matches(']').parse::<usize>().unwrap_or(1),
            ),
            None => (step, 1),
        };
        node = node.and_then(|parent| {
            parent
                .children()
                .filter(|n| n.is_element() && n.tag_name().name() == name)
                .nth(position.saturating_sub(1))
        });
        match node.and_then(|n| n.attribute("ID")) {
            Some(id) => {
                anchor = Some(token(id).to_owned());
                below.clear();
            }
            None => below.push(step.to_owned()),
        }
    }
    Violation {
        code: issue.code,
        message: issue.message.clone(),
        anchor,
        below,
    }
}

impl Document {
    // A document may already violate OZ or reference rules. Reject only
    // findings the edit introduces, so single edits can repair such files.
    fn new_finding(&self, result: &Self) -> Result<Option<Issue>, Diagnostic> {
        let context = result.identified()?.rules();
        let after = result.content.observations.check_edit(context);
        if after.is_empty() {
            return Ok(None);
        }
        let before = self.content.observations.check_edit(context);
        if before.is_empty() {
            return Ok(after.into_iter().next());
        }
        let (prior, current) = (parse(self)?, parse(result)?);
        Ok(introduced(&prior, &before, &current, after))
    }

    // K9: a document may already break its XSD. Reject only the violations
    // the edit introduces. The document is validated only when the result
    // has violations, so an edit of a valid document costs one validation.
    fn new_violation(
        &self,
        schema: &dyn SchemaValidator,
        result: &Self,
    ) -> Result<Option<Diagnostic>, Diagnostic> {
        let after = schema.validate(result);
        if after.is_empty() {
            return Ok(None);
        }
        let before = schema.validate(self);
        if before.is_empty() {
            return Ok(after.into_iter().next());
        }
        let (prior, current) = (parse(self)?, parse(result)?);
        let mut known: HashMap<Violation, usize> = HashMap::new();
        for issue in &before {
            let count = known.entry(violation(&prior, issue)).or_default();
            *count = count.saturating_add(1);
        }
        Ok(after
            .into_iter()
            .find(|issue| match known.get_mut(&violation(&current, issue)) {
                Some(count) if *count > 0 => {
                    *count = count.saturating_sub(1);
                    false
                }
                _ => true,
            }))
    }

    fn accept_edit(
        &self,
        schema: Option<&dyn SchemaValidator>,
        model: &c::Root,
    ) -> Result<Self, Diagnostic> {
        let result = self.rewrite(model)?;
        if let Some(schema) = schema
            && let Some(issue) = self.new_violation(schema, &result)?
        {
            return Err(issue);
        }
        if let Some(issue) = self.new_finding(&result)? {
            return Err(result.diagnostic(issue));
        }
        Ok(result)
    }

    /// The model written with this document's XSD.
    pub(super) fn rewrite(&self, model: &c::Root) -> Result<Self, Diagnostic> {
        let xsd = self
            .xsd
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no XSD for this document"))?;
        let mut to = model::To::new(xsd);
        let mut w =
            crate::xml::Writer::around(xsd.namespace(), self.prefix.as_deref(), &self.outside);
        xsd.write(model, &mut to, &mut w);
        if let Some(invalid) = to.invalid.first() {
            return Err(Diagnostic::unlocated("edit.schema", invalid.reason.clone()));
        }
        let result = Self::read(w.finish().as_bytes());
        result.identified()?;
        Ok(result)
    }
}

pub(crate) mod editor;

/// One bill operation. All identifiers address the same input document.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum BillEdit {
    /// Give a position or category a new local OZ part.
    Renumber {
        /// ID of the position or category.
        id: String,
        /// New local OZ part.
        number: String,
        /// New final index of a position, if any.
        index: Option<String>,
    },
    /// ID of a position or category.
    Remove(String),
    /// ID and a replacement preserving its kind and ID.
    Replace(String, BillEntry),
    /// Anchor ID and a new position or category.
    InsertBefore(String, BillEntry),
    /// Parent ID and a new position or category.
    Append(String, BillEntry),
    /// Move a position or category before another one.
    MoveBefore {
        /// ID of the moved position or category.
        id: String,
        /// ID of the entry it is placed before.
        anchor_id: String,
    },
    /// Move a position or category to the end of a bill or category.
    MoveTo {
        /// ID of the moved position or category.
        id: String,
        /// ID of the new parent.
        parent_id: String,
    },
}

mod entry;
pub use entry::BillEntry;

// All GAEB XSD define tgRNoPart and tgRNoIndex as restricted xs:token.
// Replacing existing attributes cannot change the element's content model.
fn preserves_schema(indexed: bool, part: &str, index: Option<&str>) -> bool {
    let valid = |text: &str, limit| {
        let value = token(text);
        !value.is_empty()
            && value.len() <= limit
            && value
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_')
    };
    valid(part, 14) && index.is_none_or(|i| indexed && valid(i, 1))
}

/// Where a numbered entry sits in the bill: the categories leading to it
/// and, for a position, its place in the item list and in a framework group.
#[derive(Clone, Debug, PartialEq)]
enum Loc {
    Category(Vec<usize>),
    Row(Vec<usize>, usize),
    Framework(Vec<usize>, usize, usize),
}

impl Loc {
    // The categories of the body it is in, and the entry itself for a category.
    fn path(&self) -> &[usize] {
        match self {
            Self::Category(path) | Self::Row(path, _) | Self::Framework(path, ..) => path,
        }
    }

    // Whether this entry lies in the subtree of the category at `outer`.
    fn within(&self, outer: &Self) -> bool {
        matches!(outer, Self::Category(path) if self.path().starts_with(path))
    }
}

/// A position or category taken out of the bill or read from an entry.
enum Part {
    Category(Box<c::BoQCtgy>),
    Row(c::ItemlistMember),
    Framework(c::MastAgrItemsMember),
}

fn row_id(row: &c::ItemlistMember) -> Option<&str> {
    match row {
        c::ItemlistMember::Item(x) => x.id.as_deref(),
        c::ItemlistMember::MarkupItem(x) => x.id.as_deref(),
        _ => None,
    }
}

fn framework_id(member: &c::MastAgrItemsMember) -> Option<&str> {
    match member {
        c::MastAgrItemsMember::HourItem(x) => x.id.as_deref(),
        c::MastAgrItemsMember::MaterialItem(x) => x.id.as_deref(),
        c::MastAgrItemsMember::MarkupItemOWN(x) => x.id.as_deref(),
        c::MastAgrItemsMember::MarkupItemCTR(x) => x.id.as_deref(),
    }
}

fn locate(body: &c::BoQBody, id: &str, path: &mut Vec<usize>) -> Option<Loc> {
    for (i, member) in body.items.iter().enumerate() {
        if let c::BoQBodyMember::BoQCtgy(group) = member {
            path.push(i);
            if group.id.as_deref().map(token) == Some(id) {
                return Some(Loc::Category(path.clone()));
            }
            if let Some(inner) = group.boq_body.as_deref()
                && let Some(found) = locate(inner, id, path)
            {
                return Some(found);
            }
            path.pop();
        }
    }
    for (r, row) in body.itemlist.iter().flat_map(|l| &l.items).enumerate() {
        if row_id(row).map(token) == Some(id) {
            return Some(Loc::Row(path.clone(), r));
        }
        if let c::ItemlistMember::MastAgrItems(group) = row
            && let Some(k) = group
                .items
                .iter()
                .position(|m| framework_id(m).map(token) == Some(id))
        {
            return Some(Loc::Framework(path.clone(), r, k));
        }
    }
    None
}

fn body_mut<'m>(boq: &'m mut c::BoQ, path: &[usize]) -> Option<&'m mut c::BoQBody> {
    let mut body = boq.boq_body.as_deref_mut()?;
    for &i in path {
        let c::BoQBodyMember::BoQCtgy(group) = body.items.get_mut(i)? else {
            return None;
        };
        body = group.boq_body.as_deref_mut()?;
    }
    Some(body)
}

fn group_mut<'m>(
    boq: &'m mut c::BoQ,
    path: &[usize],
    row: usize,
) -> Option<&'m mut c::MastAgrItems> {
    match body_mut(boq, path)?
        .itemlist
        .as_deref_mut()?
        .items
        .get_mut(row)?
    {
        c::ItemlistMember::MastAgrItems(group) => Some(group),
        _ => None,
    }
}

fn take(boq: &mut c::BoQ, at: &Loc) -> Option<Part> {
    match at {
        Loc::Category(path) => {
            let (&last, parent) = path.split_last()?;
            let body = body_mut(boq, parent)?;
            match (last < body.items.len()).then(|| body.items.remove(last))? {
                c::BoQBodyMember::BoQCtgy(group) => Some(Part::Category(group)),
                _ => None,
            }
        }
        Loc::Row(path, r) => {
            let list = body_mut(boq, path)?.itemlist.as_deref_mut()?;
            (*r < list.items.len()).then(|| Part::Row(list.items.remove(*r)))
        }
        Loc::Framework(path, r, k) => {
            let group = group_mut(boq, path, *r)?;
            (*k < group.items.len()).then(|| Part::Framework(group.items.remove(*k)))
        }
    }
}

fn wrapped(member: c::MastAgrItemsMember) -> c::ItemlistMember {
    c::ItemlistMember::MastAgrItems(Box::new(c::MastAgrItems {
        items: vec![member],
        ..c::MastAgrItems::default()
    }))
}

// Put `part` before the entry at `at`, or in its place once that entry was
// taken out. Returns false if the bill cannot hold it there.
fn put_before(boq: &mut c::BoQ, at: &Loc, part: Part) -> bool {
    match (part, at) {
        (Part::Category(group), Loc::Category(path)) => {
            let Some((&last, parent)) = path.split_last() else {
                return false;
            };
            body_mut(boq, parent).is_some_and(|body| {
                body.items
                    .insert(last.min(body.items.len()), c::BoQBodyMember::BoQCtgy(group));
                true
            })
        }
        (Part::Row(row), Loc::Row(path, r)) => list_insert(boq, path, *r, row),
        (Part::Framework(member), Loc::Framework(path, r, k)) => group_mut(boq, path, *r)
            .is_some_and(|group| {
                group.items.insert((*k).min(group.items.len()), member);
                true
            }),
        (Part::Framework(member), Loc::Row(path, r)) => list_insert(boq, path, *r, wrapped(member)),
        // X83Z 3.2 tgItemlist, tgMastAgrItems: the wrapper is an unnumbered
        // grouping of siblings. Split it and keep both halves.
        (Part::Row(row), Loc::Framework(path, r, k)) => {
            let Some(group) = group_mut(boq, path, *r) else {
                return false;
            };
            if *k == 0 {
                return list_insert(boq, path, *r, row);
            }
            let rest = c::MastAgrItems {
                items: group.items.split_off((*k).min(group.items.len())),
                ..c::MastAgrItems::default()
            };
            list_insert(
                boq,
                path,
                r.saturating_add(1),
                c::ItemlistMember::MastAgrItems(Box::new(rest)),
            ) && list_insert(boq, path, r.saturating_add(1), row)
        }
        _ => false,
    }
}

fn list_insert(boq: &mut c::BoQ, path: &[usize], at: usize, row: c::ItemlistMember) -> bool {
    body_mut(boq, path)
        .and_then(|body| body.itemlist.as_deref_mut())
        .is_some_and(|list| {
            list.items.insert(at.min(list.items.len()), row);
            true
        })
}

/// Where an entry is added at the end: the bill itself or a category.
enum Owner {
    Bill,
    Category(Vec<usize>),
}

// tgBoQBody chooses between subcategories and one Itemlist, never both.
fn add(boq: &mut c::BoQ, owner: &Owner, part: Part) -> Result<(), &'static str> {
    let body = match owner {
        Owner::Bill => &mut boq.boq_body,
        Owner::Category(path) => {
            let (&last, parent) = path
                .split_last()
                .ok_or("parent was removed in this batch")?;
            match body_mut(boq, parent).and_then(|b| b.items.get_mut(last)) {
                Some(c::BoQBodyMember::BoQCtgy(group)) => &mut group.boq_body,
                _ => return Err("parent was removed in this batch"),
            }
        }
    };
    let body = body.get_or_insert_default();
    match part {
        Part::Category(group) => {
            if body.itemlist.as_ref().is_some_and(|l| !l.items.is_empty()) {
                return Err("category cannot coexist with an item list");
            }
            body.itemlist = None;
            body.items.push(c::BoQBodyMember::BoQCtgy(group));
        }
        Part::Row(row) => body.itemlist.get_or_insert_default().items.push(row),
        // X83Z 3.2 tgMastAgrItems groups framework items inside the Itemlist.
        Part::Framework(member) => body
            .itemlist
            .get_or_insert_default()
            .items
            .push(wrapped(member)),
    }
    Ok(())
}

// The numbered element at `at`, to change its attributes.
fn element_mut<'m>(boq: &'m mut c::BoQ, at: &Loc) -> Option<c::ElementMut<'m>> {
    match at {
        Loc::Category(path) => {
            let (&last, parent) = path.split_last()?;
            match body_mut(boq, parent)?.items.get_mut(last)? {
                c::BoQBodyMember::BoQCtgy(group) => Some(c::ElementMut::BoQCtgy(group)),
                _ => None,
            }
        }
        Loc::Row(path, r) => match body_mut(boq, path)?
            .itemlist
            .as_deref_mut()?
            .items
            .get_mut(*r)?
        {
            c::ItemlistMember::Item(x) => Some(c::ElementMut::Item(x)),
            c::ItemlistMember::MarkupItem(x) => Some(c::ElementMut::MarkupItem(x)),
            _ => None,
        },
        Loc::Framework(path, r, k) => match group_mut(boq, path, *r)?.items.get_mut(*k)? {
            c::MastAgrItemsMember::HourItem(x) => Some(c::ElementMut::HourItem(x)),
            c::MastAgrItemsMember::MaterialItem(x) => Some(c::ElementMut::MaterialItem(x)),
            c::MastAgrItemsMember::MarkupItemOWN(x) => Some(c::ElementMut::MarkupItemOWN(x)),
            c::MastAgrItemsMember::MarkupItemCTR(x) => Some(c::ElementMut::MarkupItemCTR(x)),
        },
    }
}

/// An element of the document as read: its name and origin, by ID.
#[derive(Clone, Copy)]
struct Known {
    name: &'static str,
    at: Origin,
    // The element does not fit its XSD and is written as it was read, so
    // a change inside it would be lost. It can be removed or replaced.
    kept: bool,
    // An element above it is written as it was read.
    under_kept: bool,
    // The list that holds its entries is written as it was read.
    list_kept: bool,
}

// Elements by ID; `None` marks an ID that occurs more than once.
fn identifiers(model: &c::Root) -> HashMap<String, Option<Known>> {
    let mut ids = HashMap::new();
    let mut lists = Vec::new();
    let (name, root) = model.element();
    model::walk(name, root, &mut |trail| {
        let Some((&(name, element), above)) = trail.split_last() else {
            return;
        };
        let own = element.kept().is_some();
        if own && matches!(name, "BoQBody" | "Itemlist" | "MastAgrItems") {
            lists.extend(
                above
                    .iter()
                    .rev()
                    .find_map(|(_, e)| model::attribute(*e, "ID"))
                    .map(|id| token(id).to_owned()),
            );
        }
        if let Some(id) = model::attribute(element, "ID") {
            let known = Known {
                name,
                at: element.at(),
                kept: own,
                under_kept: above.iter().any(|(_, e)| e.kept().is_some()),
                list_kept: false,
            };
            ids.entry(token(id).to_owned())
                .and_modify(|v| *v = None)
                .or_insert(Some(known));
        }
    });
    for id in lists {
        if let Some(Some(known)) = ids.get_mut(&id) {
            known.list_kept = true;
        }
    }
    ids
}

impl Document {
    fn editable_namespace(&self) -> Result<&'static str, Diagnostic> {
        let profile = self.identified()?;
        if profile.phase == "84" {
            return Err(Diagnostic::unlocated(
                "edit.phase",
                "X84 must retain the X83 bill structure (GAEB 3.1 §4.3 D84, 3.2 §4.6.18, 3.3–3.4 §4.6.19)",
            ));
        }
        if profile.family != crate::Family::Award {
            return Err(Diagnostic::unlocated(
                "edit.phase",
                "requires a bill with editable OZ (GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1)",
            ));
        }
        Ok(profile.namespace)
    }

    // The entry as the bill's XSD reads it, in a document made only of the
    // elements that hold it.
    fn part(&self, xml: &str, container: &str) -> Result<Part, Diagnostic> {
        let xsd = self
            .xsd
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no XSD for this document"))?;
        let (open, close) = match container {
            "BoQBody" => ("", ""),
            "Itemlist" => ("<Itemlist>", "</Itemlist>"),
            _ => ("<Itemlist><MastAgrItems>", "</MastAgrItems></Itemlist>"),
        };
        let text = format!(
            r#"<GAEB xmlns="{}"><Award><BoQ><BoQBody>{open}{xml}{close}</BoQBody></BoQ></Award></GAEB>"#,
            xsd.namespace()
        );
        let parsed = super::parse_text(&text)?;
        let mut reader = crate::xml::Reader::new(xsd.namespace());
        let mut root = xsd.read(&mut reader, parsed.root_element());
        let (name, element) = root.element_mut();
        model::walk_mut(name, element, &mut |_, part| {
            part.reborrow().forget_origin();
        });
        let body = match root {
            c::Root::GAEB(gaeb) => gaeb.award.and_then(|a| a.boq).and_then(|b| b.boq_body),
            c::Root::GAEBCost(_) => None,
        };
        let missing =
            || Diagnostic::unlocated("edit.fragment", "expected one GAEB position or category");
        let mut body = body.ok_or_else(missing)?;
        match container {
            "BoQBody" => match body.items.pop() {
                Some(c::BoQBodyMember::BoQCtgy(group)) => Ok(Part::Category(group)),
                _ => Err(missing()),
            },
            "Itemlist" => match body.itemlist.and_then(|mut l| l.items.pop()) {
                Some(row @ (c::ItemlistMember::Item(_) | c::ItemlistMember::MarkupItem(_))) => {
                    Ok(Part::Row(row))
                }
                _ => Err(missing()),
            },
            _ => match body.itemlist.and_then(|mut l| l.items.pop()) {
                Some(c::ItemlistMember::MastAgrItems(mut group)) => {
                    group.items.pop().map(Part::Framework).ok_or_else(missing)
                }
                _ => Err(missing()),
            },
        }
    }

    fn apply_edits<'e>(
        &self,
        schema: &dyn SchemaValidator,
        mut validated: bool,
        edits: impl IntoIterator<Item = &'e BillEdit>,
    ) -> Result<Self, crate::Error> {
        let mut model = self
            .central()
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?
            .clone();
        let mut batch = Batch {
            doc: self,
            ns: self.editable_namespace()?,
            root: model.element().1.at(),
            ids: identifiers(&model),
            used: HashSet::new(),
        };
        let Some(boq) = (match &mut model {
            c::Root::GAEB(gaeb) => gaeb.award.as_deref_mut().and_then(|a| a.boq.as_deref_mut()),
            c::Root::GAEBCost(_) => None,
        }) else {
            return Err(batch
                .fail(batch.root, "gaeb.missing", "missing Award/BoQ")
                .into());
        };
        for edit in edits {
            if !matches!(edit, BillEdit::Renumber { .. }) {
                validated = false;
            }
            validated &= batch.apply(boq, edit)?;
        }
        self.accept_edit((!validated).then_some(schema), &model)
            .map_err(Into::into)
    }
}

/// A batch of edits, as it applies them one by one to the bill.
struct Batch<'d> {
    doc: &'d Document,
    ns: &'d str,
    root: Origin,
    ids: HashMap<String, Option<Known>>,
    // The IDs that an edit of this batch changed.
    used: HashSet<String>,
}

fn find(boq: &c::BoQ, id: &str) -> Option<Loc> {
    boq.boq_body
        .as_deref()
        .and_then(|b| locate(b, token(id), &mut Vec::new()))
}

impl Batch<'_> {
    fn fail(&self, at: Origin, code: &'static str, message: &str) -> Diagnostic {
        self.doc.at(crate::At::of(at), code, message.into())
    }

    fn lookup(&self, id: &str) -> Result<Known, Diagnostic> {
        self.ids
            .get(token(id))
            .ok_or_else(|| self.fail(self.root, "edit.id", "unknown ID"))?
            .ok_or_else(|| self.fail(self.root, "edit.id", "ambiguous ID"))
    }

    // Plan: a part that does not fit its XSD is written unchanged and
    // cannot be edited.
    fn kept(&self, at: Origin) -> Diagnostic {
        self.fail(
            at,
            "edit.kept",
            "the element does not fit its XSD, is kept as written and cannot be edited",
        )
    }

    // A position or category, as an edit addresses it.
    fn numbered(&self, known: Known) -> Result<Known, Diagnostic> {
        if known.under_kept {
            Err(self.kept(known.at))
        } else if container(known.name).is_some() {
            Ok(known)
        } else {
            Err(self.fail(known.at, "edit.kind", "expected a category or position"))
        }
    }

    fn destination(&self, known: Known) -> Result<Known, Diagnostic> {
        if known.kept || known.under_kept || known.list_kept {
            Err(self.kept(known.at))
        } else if matches!(known.name, "BoQ" | "BoQCtgy") {
            Ok(known)
        } else {
            Err(self.fail(known.at, "edit.kind", "expected a bill or category"))
        }
    }

    // A position or category that this edit changes: only one edit of the
    // batch may.
    fn change(&mut self, id: &str) -> Result<Known, Diagnostic> {
        let known = self.numbered(self.lookup(id)?)?;
        if !self.used.insert(token(id).to_owned()) {
            return Err(self.fail(known.at, "edit.conflict", "multiple changes to the same ID"));
        }
        Ok(known)
    }

    fn incompatible(&self, at: Origin) -> Diagnostic {
        self.fail(at, "edit.kind", "incompatible position or category parent")
    }

    fn removed(&self, at: Origin, what: &str) -> Diagnostic {
        self.fail(
            at,
            "edit.conflict",
            &format!("{what} was removed in this batch"),
        )
    }

    // The bill or category with this ID, to add to.
    fn owner(&self, boq: &c::BoQ, id: &str, known: Known) -> Result<Owner, Diagnostic> {
        match find(boq, id) {
            _ if known.name == "BoQ" => Ok(Owner::Bill),
            Some(Loc::Category(path)) => Ok(Owner::Category(path)),
            _ => Err(self.removed(known.at, "parent")),
        }
    }

    fn add(
        &self,
        boq: &mut c::BoQ,
        owner: &Owner,
        part: Part,
        at: Origin,
    ) -> Result<(), Diagnostic> {
        add(boq, owner, part).map_err(|m| {
            let code = if m.starts_with("parent") {
                "edit.conflict"
            } else {
                "edit.kind"
            };
            self.fail(at, code, m)
        })
    }

    // The entry for the target, read into the central model.
    fn entry(
        &self,
        entry: &BillEntry,
        known: Known,
        id: Option<&str>,
        replace: bool,
    ) -> Result<Part, Diagnostic> {
        let (text, kind) = entry
            .for_target(self.ns, known.name, id, replace)
            .map_err(|m| self.fail(known.at, m.code, m.message))?;
        self.doc
            .part(text, kind)
            .map_err(|e| self.fail(known.at, "edit.fragment", &e.message))
    }

    /// Apply one edit. Returns whether it keeps a valid document valid.
    fn apply(&mut self, boq: &mut c::BoQ, edit: &BillEdit) -> Result<bool, Diagnostic> {
        use BillEdit::{Append, InsertBefore, MoveBefore, MoveTo, Remove, Renumber, Replace};
        match edit {
            Append(parent, entry) => {
                let known = self.destination(self.lookup(parent)?)?;
                let part = self.entry(entry, known, None, false)?;
                let owner = self.owner(boq, parent, known)?;
                self.add(boq, &owner, part, known.at)?;
            }
            Renumber { id, number, index } => {
                return self.renumber(boq, id, number, index.as_deref());
            }
            Remove(id) => {
                self.change(id)?;
                if let Some(at) = find(boq, id) {
                    take(boq, &at);
                }
            }
            Replace(id, entry) | InsertBefore(id, entry) => {
                let replace = matches!(edit, Replace(..));
                let known = if replace {
                    self.change(id)?
                } else {
                    self.numbered(self.lookup(id)?)?
                };
                let part = self.entry(entry, known, Some(token(id)), replace)?;
                let at = find(boq, id).ok_or_else(|| self.removed(known.at, "anchor"))?;
                if replace {
                    take(boq, &at);
                }
                if !put_before(boq, &at, part) {
                    return Err(self.incompatible(known.at));
                }
            }
            MoveTo {
                id,
                parent_id: next,
            } => self.relocate(boq, id, next, true)?,
            MoveBefore {
                id,
                anchor_id: next,
            } => self.relocate(boq, id, next, false)?,
        }
        Ok(true)
    }

    fn renumber(
        &mut self,
        boq: &mut c::BoQ,
        id: &str,
        number: &str,
        index: Option<&str>,
    ) -> Result<bool, Diagnostic> {
        let known = self.change(id)?;
        if known.kept {
            return Err(self.kept(known.at));
        }
        let Some(at) = find(boq, id) else {
            return Ok(true);
        };
        let Some(element) = element_mut(boq, &at) else {
            return Ok(true);
        };
        let shared = element.shared();
        if model::attribute(shared, "RNoPart").is_none() {
            return Err(self.fail(known.at, "edit.oz", "missing RNoPart"));
        }
        let indexed = model::attribute(shared, "RNoIndex").is_some();
        let valid = preserves_schema(indexed, number, index);
        if let Some(mut element) = element_mut(boq, &at) {
            element.reborrow().set("@RNoPart", Some(number));
            element.set("@RNoIndex", index);
        }
        Ok(valid)
    }

    // Move a position or category into a bill or category (`append`), or
    // before another.
    fn relocate(
        &mut self,
        boq: &mut c::BoQ,
        id: &str,
        next: &str,
        append: bool,
    ) -> Result<(), Diagnostic> {
        let known = self.change(id)?;
        let other = self.lookup(next)?;
        let other = if append {
            self.destination(other)?
        } else {
            self.numbered(other)?
        };
        let at = find(boq, id).ok_or_else(|| self.removed(known.at, "anchor"))?;
        let there = if other.name == "BoQ" {
            None
        } else {
            find(boq, next)
        };
        if there.as_ref().is_some_and(|t| t.within(&at)) {
            return Err(self.fail(
                known.at,
                "edit.move",
                "destination lies inside the moved subtree",
            ));
        }
        let part = take(boq, &at).ok_or_else(|| self.incompatible(known.at))?;
        if append {
            let owner = self.owner(boq, next, other)?;
            return self.add(boq, &owner, part, other.at);
        }
        let anchor = find(boq, next).ok_or_else(|| self.removed(other.at, "anchor"))?;
        if put_before(boq, &anchor, part) {
            Ok(())
        } else {
            Err(self.incompatible(other.at))
        }
    }
}
