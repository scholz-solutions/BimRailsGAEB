use super::{
    Document, Node,
    award::framework_item,
    error,
    fields::token,
    parse,
    rewrite::{self, Edit},
};
use crate::{Diagnostic, Schema, rules::structure::Observation};
use quick_xml::{Reader, escape::escape, events::Event};
use std::{borrow::Cow, collections::HashSet, fmt::Write};

fn unique<'a>(root: Node<'a, 'a>, id: &str) -> Result<Node<'a, 'a>, Diagnostic> {
    let id = token(id);
    let mut matches = root
        .descendants()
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

fn target<'a>(root: Node<'a, 'a>, id: &str, ns: &str) -> Result<Node<'a, 'a>, Diagnostic> {
    let element = unique(root, id)?;
    let numbered = container(element.tag_name().name()).is_some_and(|parent| {
        element
            .parent_element()
            .is_some_and(|n| n.has_tag_name((ns, parent)))
    });
    if element.tag_name().namespace() != Some(ns) || !numbered {
        return Err(error(
            element,
            "edit.kind",
            "expected a category or position",
        ));
    }
    Ok(element)
}

type SourcePoint = (usize, usize);
type TaxField<'a> = (String, &'a [u8]);

impl Document {
    // GAEB 3.1 §5.4 Totals 2. Musterdatei 2008-004.X86 already has
    // misplaced fields. An unrelated edit may change their byte offsets.
    fn category_taxes(&self) -> Result<Vec<(SourcePoint, TaxField<'_>)>, Diagnostic> {
        let offsets: HashSet<_> = self
            .content
            .observations
            .structure
            .iter()
            .filter_map(|(at, fact)| matches!(fact, Observation::CategoryTax).then_some(*at))
            .collect();
        if offsets.is_empty() {
            return Ok(Vec::new());
        }
        let xml = parse(self)?;
        Ok(xml
            .descendants()
            .filter(|node| node.is_element() && offsets.contains(&node.range().start))
            .filter_map(|field| {
                let category = field.parent_element()?.parent_element()?;
                let id = token(category.attribute("ID")?);
                let key = (id.to_owned(), self.xml_bytes().get(field.range())?);
                Some((self.position(field.range().start), key))
            })
            .collect())
    }

    fn accept_edit(&self, schema: &Schema, changes: Vec<Edit<'_>>) -> Result<Self, Diagnostic> {
        let result = rewrite::write(self, changes)?;
        if let Some(issue) = schema.validate(&result).into_iter().next() {
            return Err(issue);
        }
        let issues = result.check_rules()?;
        let mut unchanged = HashSet::new();
        if issues.iter().any(|d| d.code == "total.category-tax") {
            let previous: HashSet<_> = self
                .category_taxes()?
                .into_iter()
                .map(|(_, key)| key)
                .collect();
            unchanged.extend(
                result
                    .category_taxes()?
                    .into_iter()
                    .filter_map(|(point, key)| previous.contains(&key).then_some(point)),
            );
        }
        if let Some(issue) = issues.into_iter().find(|d| {
            d.code.starts_with("oz.")
                || d.code.starts_with("ref.")
                || (d.code == "total.category-tax" && !unchanged.contains(&(d.line, d.column)))
        }) {
            return Err(issue);
        }
        Ok(result)
    }

    /// Return a copy with a new OZ part (and optional index) at the given XML ID.
    /// An omitted index removes the existing one. All references keep their IDs.
    ///
    /// # Errors
    /// The ID must resolve uniquely and the result must satisfy the XSD and OZ rules.
    pub fn renumber(
        &self,
        schema: &Schema,
        id: &str,
        number: &str,
        index: Option<&str>,
    ) -> Result<Self, Diagnostic> {
        let ns = self.editable_namespace()?;
        let xml = parse(self)?;
        let element = target(xml.root_element(), id, ns)?;
        let part = element
            .attribute_node("RNoPart")
            .ok_or_else(|| error(element, "edit.oz", "missing RNoPart"))?;
        let value = escape(number);
        let mut changes = vec![];
        if part.value() != number {
            changes.push(Edit {
                range: part.range_value(),
                value: &value,
            });
        }
        let new_index;
        match (element.attribute_node("RNoIndex"), index) {
            (Some(attr), Some(s)) if attr.value() != s => {
                new_index = escape(s).into_owned();
                changes.push(Edit {
                    range: attr.range_value(),
                    value: &new_index,
                });
            }
            (None, Some(s)) => {
                new_index = format!(r#" RNoIndex="{}""#, escape(s));
                let end = part.range().end;
                changes.push(Edit {
                    range: end..end,
                    value: &new_index,
                });
            }
            (Some(attr), None) => {
                let mut range = attr.range();
                if range.start != 0 && self.xml_bytes()[range.start - 1] == b' ' {
                    range.start -= 1;
                }
                changes.push(Edit { range, value: "" });
            }
            _ => {}
        }
        self.accept_edit(schema, changes)
    }
}

pub(super) mod append;
pub(crate) mod editor;

#[derive(Clone, Copy)]
enum Change<'a> {
    Remove,
    Replace(&'a [u8]),
    Insert(&'a [u8]),
    Move(&'a str),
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
        .filter(|_| {
            tag.namespace().is_none_or(|uri| uri == ns) && text.trim() == &text[root.range()]
        })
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
    let raw = &group.document().input_text()[group.range()];
    let mut reader = Reader::from_str(raw);
    reader
        .read_event()
        .map_err(|e| error(group, "edit.kind", &e.to_string()))?;
    let opening = &raw[..raw.len() - reader.get_ref().len()];
    let closing = raw
        .rfind("</")
        .ok_or_else(|| error(group, "edit.kind", "missing end tag"))?;
    Ok(format!("{}{text}{opening}", &raw[closing..]))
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

impl Document {
    fn editable_namespace(&self) -> Result<&'static str, Diagnostic> {
        let profile = self.identified()?;
        if profile.family != "Award" || profile.phase == "84" {
            return Err(self.at(
                0,
                "edit.phase",
                "requires a bill with editable OZ (GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1)".into(),
            ));
        }
        Ok(profile.namespace)
    }

    fn change(&self, schema: &Schema, id: &str, change: Change<'_>) -> Result<Self, Diagnostic> {
        let ns = self.editable_namespace()?;
        let xml = parse(self)?;
        let root = xml.root_element();
        let node = target(root, id, ns)?;
        let range = node.range();
        let content;
        let changes = match change {
            Change::Remove => vec![Edit { range, value: "" }],
            Change::Replace(bytes) | Change::Insert(bytes) => {
                let replace = matches!(change, Change::Replace(_));
                let (text, required) = fragment(bytes, ns, replace.then_some(node))?;
                let start;
                (start, content) = placement(node, required, text, None)?;
                vec![Edit {
                    range: if replace { range } else { start..start },
                    value: &content,
                }]
            }
            Change::Move(anchor_id) => {
                let anchor = target(root, anchor_id, ns)?;
                if range.contains(&anchor.range().start) {
                    return Err(error(
                        node,
                        "edit.move",
                        "destination lies inside the moved subtree",
                    ));
                }
                let required = container(node.tag_name().name())
                    .ok_or_else(|| error(node, "edit.kind", "missing parent"))?;
                let start;
                (start, content) = placement(
                    anchor,
                    required,
                    &xml.input_text()[range.clone()],
                    Some(node),
                )?;
                vec![
                    Edit { range, value: "" },
                    Edit {
                        range: start..start,
                        value: &content,
                    },
                ]
            }
        };
        self.accept_edit(schema, changes)
    }

    /// Delete the subtree with this ID in a new document.
    ///
    /// # Errors
    /// Rejects unknown IDs, broken references, invalid schemas or OZ.
    pub fn remove(&self, schema: &Schema, id: &str) -> Result<Self, Diagnostic> {
        self.change(schema, id, Change::Remove)
    }

    /// Insert one XML position or category immediately before the given ID.
    ///
    /// # Errors
    /// Rejects invalid fragments and invalid resulting bills.
    pub fn insert_before(
        &self,
        schema: &Schema,
        id: &str,
        fragment: &[u8],
    ) -> Result<Self, Diagnostic> {
        self.change(schema, id, Change::Insert(fragment))
    }

    /// Replace an XML subtree, retaining its ID and element kind.
    ///
    /// # Errors
    /// Rejects invalid fragments and invalid resulting bills.
    pub fn replace(&self, schema: &Schema, id: &str, fragment: &[u8]) -> Result<Self, Diagnostic> {
        self.change(schema, id, Change::Replace(fragment))
    }

    /// Move a subtree before another ID, including across categories.
    ///
    /// # Errors
    /// Rejects cyclic moves and invalid resulting bills.
    pub fn move_before(
        &self,
        schema: &Schema,
        id: &str,
        anchor_id: &str,
    ) -> Result<Self, Diagnostic> {
        self.change(schema, id, Change::Move(anchor_id))
    }
}
