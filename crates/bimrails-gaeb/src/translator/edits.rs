use super::{
    Document, Node,
    award::framework_item,
    error,
    fields::token,
    parse,
    rewrite::{self, Changes},
};
use crate::{Diagnostic, SchemaValidator, rules::structure::Observation};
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

impl Document {
    fn category_taxes(&self) -> impl Iterator<Item = (usize, (&str, &[u8]))> {
        self.content
            .observations
            .structure
            .iter()
            .filter_map(|(at, fact)| {
                let Observation::CategoryTax { category, end } = fact else {
                    return None;
                };
                let bytes = self.xml_bytes().get(*at..*end)?;
                Some((*at, (category.as_deref()?, bytes)))
            })
    }

    fn accept_edit(
        &self,
        schema: &dyn SchemaValidator,
        changes: &Changes,
    ) -> Result<Self, Diagnostic> {
        let result = rewrite::apply(self, changes)?;
        if let Some(issue) = schema.validate(&result).into_iter().next() {
            return Err(issue);
        }
        if let Some(issue) = result.content.observations.check_edit(
            result.identified()?.rules(),
            self.category_taxes().map(|(_, key)| key),
            result.category_taxes(),
        ) {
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
    /// ID, new local OZ part and optional final index.
    Renumber(String, String, Option<String>),
    /// ID of a position or category.
    Remove(String),
    /// ID and a replacement preserving its kind and ID.
    Replace(String, Vec<u8>),
    /// Anchor ID and a new position or category.
    InsertBefore(String, Vec<u8>),
    /// Parent ID and a new position or category.
    Append(String, Vec<u8>),
    /// Source and anchor IDs.
    MoveBefore(String, String),
    /// Source and parent IDs.
    MoveTo(String, String),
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

fn fragment<'a>(
    bytes: &'a [u8],
    ns: &str,
    previous: Option<Node<'_, '_>>,
) -> Result<(&'a str, &'static str), Diagnostic> {
    let xml = super::parse_bytes(bytes, None)?;
    let root = xml.root_element();
    let tag = root.tag_name();
    let text = xml.input_text();
    let parent = container(tag.name())
        .filter(|_| tag.namespace().is_none_or(|uri| uri == ns) && text.trim() == super::raw(root))
        .ok_or_else(|| {
            error(
                root,
                "edit.fragment",
                "expected one GAEB position or category",
            )
        })?;
    if let Some(node) = previous
        && (root.attribute("ID").map(token) != node.attribute("ID").map(token)
            || tag.name() != node.tag_name().name())
    {
        return Err(error(
            node,
            "edit.kind",
            "replacement must keep the ID and element kind",
        ));
    }
    Ok((text, parent))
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
            return Err(self.at(
                0,
                "edit.phase",
                "X84 must retain the X83 bill structure (GAEB 3.1 §4.3 D84, 3.2 §4.6.18, 3.3–3.4 §4.6.19)".into(),
            ));
        }
        if profile.family != crate::Family::Award {
            return Err(self.at(
                0,
                "edit.phase",
                "requires a bill with editable OZ (GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1)".into(),
            ));
        }
        Ok(profile.namespace)
    }

    /// Apply non-overlapping edits atomically. Only the combined result
    /// must satisfy XSD and OZ constraints, so numbers can be exchanged.
    ///
    /// # Errors
    /// Rejects ambiguous IDs, conflicting edits, and invalid results.
    pub fn apply_edits<'e>(
        &self,
        schema: &dyn SchemaValidator,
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
            match edit {
                Append(parent, bytes) => {
                    let parent = append::destination(lookup(parent)?, ns)?;
                    let (text, kind) = fragment(bytes, ns, None)?;
                    changes.push(append::addition(parent, kind, text, None)?);
                }
                Renumber(id, number, index) => {
                    renumber(change(id)?, number, index.as_deref(), &mut changes)?;
                }
                Remove(id) => changes.push((change(id)?.range(), String::new())),
                Replace(id, bytes) | InsertBefore(id, bytes) => {
                    let replace = matches!(edit, Replace(..));
                    let node = if replace {
                        change(id)?
                    } else {
                        target(lookup(id)?, ns)?
                    };
                    let (text, kind) = fragment(bytes, ns, replace.then_some(node))?;
                    let (at, content) = placement(node, kind, text, None)?;
                    changes.push((
                        if replace { node.range() } else { at..at },
                        content.into_owned(),
                    ));
                }
                MoveTo(id, next) | MoveBefore(id, next) => {
                    let node = change(id)?;
                    let insertion = relocate(node, lookup(next)?, ns, matches!(edit, MoveTo(..)))?;
                    changes.push((node.range(), String::new()));
                    changes.push(insertion);
                }
            }
        }
        self.accept_edit(schema, &changes).map_err(Into::into)
    }
}
