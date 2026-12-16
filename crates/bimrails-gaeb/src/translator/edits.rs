//! Applies `BillEdit` operations to positions and categories on the document's XML tree.
//! An edit fails if it breaks the schema or introduces an OZ, element reference
//! or category tax finding the document did not have before.

use super::{
    Document, Node,
    award::framework_item,
    error,
    fields::token,
    parse,
    tree::{Id, Place, Tree},
    written,
};
use crate::{Diagnostic, SchemaValidator, rules::Issue};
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

fn target<'a>(element: Node<'a, 'a>, ns: &str) -> Result<Node<'a, 'a>, Diagnostic> {
    let numbered = container(element.tag_name().name()).is_some_and(|parent| {
        element
            .parent_element()
            .is_some_and(|n| n.has_tag_name((ns, parent)))
    });
    if !numbered {
        return Err(error(
            element,
            "edit.kind",
            "expected a category or position",
        ));
    }
    Ok(element)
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
        let mut node = self.element(issue.offset);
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

    fn accept_edit(
        &self,
        schema: Option<&dyn SchemaValidator>,
        tree: &Tree,
    ) -> Result<Self, Diagnostic> {
        let result = written(tree)?;
        if let Some(schema) = schema
            && let Some(issue) = schema.validate(&result).into_iter().next()
        {
            return Err(issue);
        }
        if let Some(issue) = self.new_finding(&result)? {
            return Err(result.diagnostic(issue));
        }
        Ok(result)
    }
}

pub(super) mod append;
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

fn renumber(
    tree: &mut Tree,
    element: Node<'_, '_>,
    number: &str,
    index: Option<&str>,
) -> Result<(), Diagnostic> {
    if !element.has_attribute("RNoPart") {
        return Err(error(element, "edit.oz", "missing RNoPart"));
    }
    let id = Tree::node(element);
    tree.set_attribute(id, "RNoPart", number);
    match index {
        Some(index) => tree.set_attribute_after(id, "RNoPart", "RNoIndex", index),
        None => tree.remove_attribute(id, "RNoIndex"),
    }
    Ok(())
}

mod entry;
pub use entry::BillEntry;

// All GAEB XSD define tgRNoPart and tgRNoIndex as restricted xs:token.
// Replacing existing attributes cannot change the element's content model.
fn preserves_schema(node: Node<'_, '_>, part: &str, index: Option<&str>) -> bool {
    let valid = |text: &str, limit| {
        let value = token(text);
        !value.is_empty()
            && value.len() <= limit
            && value
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_')
    };
    valid(part, 14) && index.is_none_or(|i| node.has_attribute("RNoIndex") && valid(i, 1))
}

/// What an edit puts in place: a new entry or an existing subtree.
#[derive(Clone, Copy)]
pub(super) enum Content<'a> {
    Fragment(&'a str),
    Moved(Id),
}

// A fragment is parsed in the namespace scope of its new place; a moved
// subtree keeps the namespaces it resolved in (Namespaces in XML §6).
pub(super) fn put(
    tree: &mut Tree,
    content: Content<'_>,
    place: Place,
    at: Node<'_, '_>,
) -> Result<(), Diagnostic> {
    match content {
        Content::Moved(id) => tree.relocate(id, place),
        Content::Fragment(text) => {
            let scope = match place {
                Place::End(parent) => parent,
                Place::Before(sibling) | Place::After(sibling) => {
                    tree.parent(sibling).unwrap_or(sibling)
                }
            };
            let nodes = tree
                .parse(scope, text)
                .map_err(|e| error(at, "edit.fragment", &e.0))?;
            let mut place = place;
            for node in nodes {
                tree.attach(node, place);
                place = Place::After(node);
            }
        }
    }
    Ok(())
}

// A new GAEB element named for its place, attached there.
pub(super) fn open(tree: &mut Tree, ns: &str, name: &str, place: Place) -> Id {
    let scope = match place {
        Place::End(parent) => parent,
        Place::Before(s) | Place::After(s) => tree.parent(s).unwrap_or(s),
    };
    let element = tree.new_in(scope, ns, name);
    tree.attach(element, place);
    element
}

fn placement(
    tree: &mut Tree,
    anchor: Node<'_, '_>,
    required: &str,
    content: Content<'_>,
) -> Result<(), Diagnostic> {
    let incompatible = || {
        error(
            anchor,
            "edit.kind",
            "incompatible position or category parent",
        )
    };
    let ns = anchor.tag_name().namespace().ok_or_else(incompatible)?;
    let at = Tree::node(anchor);
    let parent = tree
        .parent(at)
        .ok_or_else(|| error(anchor, "edit.conflict", "anchor was removed in this batch"))?;
    let name = tree.local(parent).ok_or_else(incompatible)?.to_owned();
    if tree.namespace(parent).as_deref() != Some(ns) {
        return Err(incompatible());
    }
    match (required, name.as_str()) {
        (a, b) if a == b => put(tree, content, Place::Before(at), anchor),
        ("MastAgrItems", "Itemlist") => {
            let group = open(tree, ns, required, Place::Before(at));
            put(tree, content, Place::End(group), anchor)
        }
        // X83Z 3.2 tgItemlist, tgMastAgrItems: the wrapper is an unnumbered
        // grouping of siblings. Split it and keep its name and attributes on both sides.
        ("Itemlist", "MastAgrItems") => {
            let group = parent;
            if !tree
                .parent(group)
                .is_some_and(|list| tree.is(list, ns, "Itemlist"))
            {
                return Err(incompatible());
            }
            if tree.previous_element(at).is_none() {
                return put(tree, content, Place::Before(group), anchor);
            }
            let rest = tree.new_like(group);
            tree.attach(rest, Place::After(group));
            let moved: Vec<Id> = std::iter::successors(Some(at), |&n| {
                tree.children(group).skip_while(|&c| c != n).nth(1)
            })
            .collect();
            for node in moved {
                tree.detach(node);
                tree.attach(node, Place::End(rest));
            }
            put(tree, content, Place::Before(rest), anchor)
        }
        _ => Err(incompatible()),
    }
}

fn relocate(
    tree: &mut Tree,
    node: Node<'_, '_>,
    next: Node<'_, '_>,
    ns: &str,
    append: bool,
) -> Result<(), Diagnostic> {
    if node.range().contains(&next.range().start) {
        return Err(error(
            node,
            "edit.move",
            "destination lies inside the moved subtree",
        ));
    }
    let kind = node
        .parent_element()
        .ok_or_else(|| error(node, "edit.kind", "missing parent"))?
        .tag_name()
        .name();
    let content = Content::Moved(Tree::node(node));
    if append {
        append::addition(tree, append::destination(next, ns)?, kind, content)
    } else {
        placement(tree, target(next, ns)?, kind, content)
    }
}

// Elements by ID; `None` marks an ID that occurs more than once.
fn identifiers<'a>(root: Node<'a, 'a>, ns: &str) -> HashMap<&'a str, Option<Node<'a, 'a>>> {
    let mut ids = HashMap::new();
    for n in root
        .descendants()
        .filter(|n| n.tag_name().namespace() == Some(ns))
    {
        if let Some(id) = n.attribute("ID").map(token) {
            ids.entry(id).and_modify(|v| *v = None).or_insert(Some(n));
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

    fn apply_edits<'e>(
        &self,
        schema: &dyn SchemaValidator,
        mut validated: bool,
        edits: impl IntoIterator<Item = &'e BillEdit>,
    ) -> Result<Self, crate::Error> {
        use BillEdit::{Append, InsertBefore, MoveBefore, MoveTo, Remove, Renumber, Replace};
        let ns = self.editable_namespace()?;
        let xml = parse(self)?;
        let root = xml.root_element();
        let ids = identifiers(root, ns);
        let lookup = |id: &str| {
            ids.get(token(id))
                .ok_or_else(|| error(root, "edit.id", "unknown ID"))?
                .ok_or_else(|| error(root, "edit.id", "ambiguous ID"))
        };
        let mut tree = Tree::read(&xml);
        let mut used = HashSet::new();
        let mut change = |id: &str| {
            let node = target(lookup(id)?, ns)?;
            if !used.insert(node.id()) {
                return Err(error(
                    node,
                    "edit.conflict",
                    "multiple changes to the same ID",
                ));
            }
            Ok(node)
        };
        for edit in edits {
            if !matches!(edit, Renumber { .. }) {
                validated = false;
            }
            match edit {
                Append(parent, entry) => {
                    let parent = append::destination(lookup(parent)?, ns)?;
                    let (text, kind) = entry.for_target(ns, parent, false)?;
                    append::addition(&mut tree, parent, kind, Content::Fragment(text))?;
                }
                Renumber { id, number, index } => {
                    let node = change(id)?;
                    validated = validated && preserves_schema(node, number, index.as_deref());
                    renumber(&mut tree, node, number, index.as_deref())?;
                }
                Remove(id) => tree.detach(Tree::node(change(id)?)),
                Replace(id, entry) | InsertBefore(id, entry) => {
                    let replace = matches!(edit, Replace(..));
                    let node = if replace {
                        change(id)?
                    } else {
                        target(lookup(id)?, ns)?
                    };
                    let (text, kind) = entry.for_target(ns, node, replace)?;
                    placement(&mut tree, node, kind, Content::Fragment(text))?;
                    if replace {
                        tree.detach(Tree::node(node));
                    }
                }
                MoveTo {
                    id,
                    parent_id: next,
                }
                | MoveBefore {
                    id,
                    anchor_id: next,
                } => {
                    let node = change(id)?;
                    relocate(
                        &mut tree,
                        node,
                        lookup(next)?,
                        ns,
                        matches!(edit, MoveTo { .. }),
                    )?;
                }
            }
        }
        self.accept_edit((!validated).then_some(schema), &tree)
            .map_err(Into::into)
    }
}
