//! Applies `BillEdit` operations to positions and categories by splicing the original bytes.
//! An edit fails if it breaks the schema or introduces an OZ, element reference
//! or category tax finding the document did not have before.

use super::{
    Document, Node,
    award::framework_item,
    error,
    fields::token,
    parse,
    rewrite::{self, Changes},
};
use crate::{Diagnostic, SchemaValidator, rules::Issue};
use quick_xml::{Reader, escape::escape, events::Event};
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    fmt::Write,
};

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
        changes: &Changes,
    ) -> Result<Self, Diagnostic> {
        let result = rewrite::apply(self, changes)?;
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
    element: Node<'_, '_>,
    number: &str,
    index: Option<&str>,
    changes: &mut Changes,
) -> Result<(), Diagnostic> {
    let part = element
        .attribute_node("RNoPart")
        .ok_or_else(|| error(element, "edit.oz", "missing RNoPart"))?;
    if part.value() != number {
        changes.push((part.range_value(), escape(number).into_owned()));
    }
    match (element.attribute_node("RNoIndex"), index) {
        (Some(attr), Some(s)) if attr.value() != s => {
            changes.push((attr.range_value(), escape(s).into_owned()));
        }
        (None, Some(s)) => {
            let end = part.range().end;
            changes.push((end..end, format!(r#" RNoIndex="{}""#, escape(s))));
        }
        (Some(attr), None) => {
            let mut range = attr.range();
            if let Some(start) = range.start.checked_sub(1)
                && element.document().input_text().as_bytes().get(start) == Some(&b' ')
            {
                range.start = start;
            }
            changes.push((range, String::new()));
        }
        _ => {}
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

// Namespaces in XML §6. A move can leave inherited bindings behind.
// A newly created Itemlist or BoQBody already supplies the GAEB default.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "The lexer returns a subslice of this fragment starting at the parsed tag name"
)]
fn namespace_insert(
    text: &str,
    parent: Node<'_, '_>,
    origin: Option<Node<'_, '_>>,
    wrapped: bool,
) -> (usize, String) {
    let value = text.trim_start();
    let Ok(Event::Start(tag) | Event::Empty(tag)) = Reader::from_str(value).read_event() else {
        return (0, String::new());
    };
    let mut bindings = String::new();
    let mut bind = |prefix: Option<&str>, uri: &str| {
        let current = if wrapped && prefix.is_none() {
            parent.tag_name().namespace()
        } else {
            parent.lookup_namespace_uri(prefix)
        };
        if current.unwrap_or_default() == uri {
            return;
        }
        let name = prefix.map_or_else(|| "xmlns".to_owned(), |p| format!("xmlns:{p}"));
        if !tag.attributes().flatten().any(|a| a.key.0 == name) {
            let _ = write!(bindings, r#" {name}="{}""#, escape(uri));
        }
    };
    if let Some(node) = origin {
        bind(None, node.default_namespace().unwrap_or_default());
        for ns in node.namespaces().filter(|n| n.name().is_some()) {
            bind(ns.name(), ns.uri());
        }
    } else if tag.name().prefix().is_none() {
        bind(None, parent.tag_name().namespace().unwrap_or_default());
    }
    (text.len() - value.len() + 1 + tag.name().0.len(), bindings)
}

fn scoped<'a>(
    text: &'a str,
    parent: Node<'_, '_>,
    origin: Option<Node<'_, '_>>,
    wrapped: bool,
) -> Cow<'a, str> {
    let (at, bindings) = namespace_insert(text, parent, origin, wrapped);
    if bindings.is_empty() {
        return Cow::Borrowed(text);
    }
    let mut result = text.to_owned();
    result.insert_str(at, &bindings);
    Cow::Owned(result)
}

// X83Z 3.2 tgItemlist, tgMastAgrItems: the wrapper is an unnumbered
// grouping of siblings. Keep its original qualified name and bindings on both sides.
fn split_group(group: Node<'_, '_>, text: &str) -> Result<String, Diagnostic> {
    let raw = super::raw(group);
    let mut reader = Reader::from_str(raw);
    reader
        .read_event()
        .map_err(|e| error(group, "edit.kind", &e.to_string()))?;
    let opening = raw
        .get(..raw.len().saturating_sub(reader.get_ref().len()))
        .ok_or_else(|| error(group, "edit.kind", "invalid opening tag"))?;
    let closing = raw
        .rfind("</")
        .ok_or_else(|| error(group, "edit.kind", "missing end tag"))?;
    Ok(format!(
        "{}{text}{opening}",
        raw.get(closing..)
            .ok_or_else(|| error(group, "edit.kind", "invalid closing tag"))?
    ))
}

fn placement<'a>(
    anchor: Node<'_, '_>,
    required: &str,
    text: &'a str,
    origin: Option<Node<'_, '_>>,
) -> Result<(usize, Cow<'a, str>), Diagnostic> {
    let incompatible = || {
        error(
            anchor,
            "edit.kind",
            "incompatible position or category parent",
        )
    };
    let parent = anchor.parent_element().ok_or_else(incompatible)?;
    let start = anchor.range().start;
    match (required, parent.tag_name().name()) {
        (a, b) if a == b => Ok((start, scoped(text, parent, origin, false))),
        ("MastAgrItems", "Itemlist") => {
            let item = scoped(text, parent, origin, true);
            Ok((start, Cow::Owned(append::wrap(parent, required, &item))))
        }
        ("Itemlist", "MastAgrItems") => {
            let ns = parent.tag_name().namespace().ok_or_else(incompatible)?;
            let list = parent
                .parent_element()
                .filter(|n| n.has_tag_name((ns, "Itemlist")))
                .ok_or_else(incompatible)?;
            let item = scoped(text, list, origin, false);
            if anchor.prev_sibling_element().is_none() {
                Ok((parent.range().start, item))
            } else {
                Ok((start, Cow::Owned(split_group(parent, &item)?)))
            }
        }
        _ => Err(incompatible()),
    }
}

fn relocate(
    node: Node<'_, '_>,
    next: Node<'_, '_>,
    ns: &str,
    append: bool,
) -> Result<(std::ops::Range<usize>, String), Diagnostic> {
    let range = node.range();
    if range.contains(&next.range().start) {
        return Err(error(
            node,
            "edit.move",
            "destination lies inside the moved subtree",
        ));
    }
    let text = node
        .document()
        .input_text()
        .get(range)
        .ok_or_else(|| error(node, "edit.move", "invalid subtree range"))?;
    let kind = node
        .parent_element()
        .ok_or_else(|| error(node, "edit.kind", "missing parent"))?
        .tag_name()
        .name();
    if append {
        append::addition(append::destination(next, ns)?, kind, text, Some(node))
    } else {
        let (at, value) = placement(target(next, ns)?, kind, text, Some(node))?;
        Ok((at..at, value.into_owned()))
    }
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
        let mut ids = HashMap::new();
        for n in root
            .descendants()
            .filter(|n| n.tag_name().namespace() == Some(ns))
        {
            if let Some(id) = n.attribute("ID").map(token) {
                ids.entry(id).and_modify(|v| *v = None).or_insert(Some(n));
            }
        }
        let lookup = |id: &str| {
            ids.get(token(id))
                .ok_or_else(|| error(root, "edit.id", "unknown ID"))?
                .ok_or_else(|| error(root, "edit.id", "ambiguous ID"))
        };
        let mut changes = Changes::new();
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
                    changes.push(append::addition(parent, kind, text, None)?);
                }
                Renumber { id, number, index } => {
                    let node = change(id)?;
                    validated = validated && preserves_schema(node, number, index.as_deref());
                    renumber(node, number, index.as_deref(), &mut changes)?;
                }
                Remove(id) => changes.push((change(id)?.range(), String::new())),
                Replace(id, entry) | InsertBefore(id, entry) => {
                    let replace = matches!(edit, Replace(..));
                    let node = if replace {
                        change(id)?
                    } else {
                        target(lookup(id)?, ns)?
                    };
                    let (text, kind) = entry.for_target(ns, node, replace)?;
                    let (at, content) = placement(node, kind, text, None)?;
                    changes.push((
                        if replace { node.range() } else { at..at },
                        content.into_owned(),
                    ));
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
                    let insertion =
                        relocate(node, lookup(next)?, ns, matches!(edit, MoveTo { .. }))?;
                    changes.push((node.range(), String::new()));
                    changes.push(insertion);
                }
            }
        }
        self.accept_edit((!validated).then_some(schema), &changes)
            .map_err(Into::into)
    }
}
