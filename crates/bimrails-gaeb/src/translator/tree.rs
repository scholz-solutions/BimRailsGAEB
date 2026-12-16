//! A mutable XML tree that every write path edits and one serializer writes out.
//!
//! The tree holds what Canonical XML 2.0 compares: elements with their names
//! and namespace declarations as written, attributes, decoded text and
//! processing instructions. Comments are not content in GAEB and are dropped
//! when the tree is built. Everything else that XML does not carry, such as
//! attribute order, quoting, character references, CDATA boundaries and the
//! encoding, is decided by the serializer alone.
//!
//! A tree built from a parsed document numbers its nodes like roxmltree does,
//! so code that finds a node in the parsed document addresses the same node
//! here with [`Tree::node`].

use roxmltree::{Document as Xml, Node, NodeType};
use std::fmt::Write;

/// A node handle, valid only for the tree that created it.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct Id(usize);

#[derive(Clone, Debug)]
enum Kind {
    Document,
    Element(Element),
    Text(String),
    Instruction { target: String, data: String },
    // Kept only so that tree and parser number nodes alike; never attached.
    Comment,
}

/// An element: its qualified name as written and its attributes, including
/// namespace declarations.
#[derive(Clone, Debug, Default)]
pub(crate) struct Element {
    pub(crate) name: String,
    pub(crate) attributes: Vec<(String, String)>,
}

#[derive(Clone, Debug)]
struct Slot {
    kind: Kind,
    parent: Option<Id>,
    first: Option<Id>,
    last: Option<Id>,
    prev: Option<Id>,
    next: Option<Id>,
}

/// The mutable tree. Detached nodes stay in the arena but are never written.
#[derive(Clone, Debug)]
pub(crate) struct Tree {
    slots: Vec<Slot>,
}

/// Where a node goes.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Place {
    /// As the last child of this node.
    End(Id),
    /// Right before this sibling.
    Before(Id),
    /// Right after this sibling.
    After(Id),
}

/// A fragment that does not parse as well-formed XML.
#[derive(Debug)]
pub(crate) struct Malformed(pub(crate) String);

fn written<'a>(node: Node<'_, 'a>) -> &'a str {
    let text = node.document().input_text();
    let start = node.range().start.saturating_add(1);
    let rest = text.get(start..).unwrap_or_default();
    let end = rest
        .find(|c: char| c.is_ascii_whitespace() || c == '/' || c == '>')
        .unwrap_or(rest.len());
    rest.get(..end).unwrap_or_default()
}

// Declarations that differ from the scope the node is placed in.
fn declarations(node: Node<'_, '_>, outer: &[(Option<&str>, &str)]) -> Vec<(String, String)> {
    let inner: Vec<_> = node
        .namespaces()
        .filter(|ns| ns.uri() != "http://www.w3.org/XML/1998/namespace")
        .map(|ns| (ns.name(), ns.uri()))
        .collect();
    let mut result = Vec::new();
    for &(prefix, uri) in &inner {
        if !outer.contains(&(prefix, uri)) {
            let name = prefix.map_or_else(|| "xmlns".to_owned(), |p| format!("xmlns:{p}"));
            result.push((name, uri.to_owned()));
        }
    }
    // Namespaces in XML 1.0 §6.2: only the default namespace can be undeclared.
    let had_default = outer.iter().any(|(p, u)| p.is_none() && !u.is_empty());
    if had_default && !inner.iter().any(|(p, _)| p.is_none()) {
        result.push(("xmlns".to_owned(), String::new()));
    }
    result
}

fn scope<'a>(node: Node<'a, '_>) -> Vec<(Option<&'a str>, &'a str)> {
    node.namespaces()
        .filter(|ns| ns.uri() != "http://www.w3.org/XML/1998/namespace")
        .map(|ns| (ns.name(), ns.uri()))
        .collect()
}

// The prefix a namespace declaration binds: `None` for the default namespace.
fn declared((name, value): &(String, String)) -> Option<(Option<String>, &str)> {
    if name == "xmlns" {
        Some((None, value))
    } else {
        name.strip_prefix("xmlns:")
            .map(|p| (Some(p.to_owned()), value.as_str()))
    }
}

/// Escape character data so that a parser reads it back unchanged.
/// A literal CR would be read as LF (XML 1.0 §2.11), so it becomes a reference.
pub(crate) fn escape_text(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' => out.push_str("&#13;"),
            c => out.push(c),
        }
    }
    out
}

/// Escape an attribute value so that a parser reads it back unchanged.
/// XML 1.0 §3.3.3 turns literal tabs and line breaks into spaces.
pub(crate) fn escape_attribute(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&#9;"),
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            c => out.push(c),
        }
    }
    out
}

impl Tree {
    /// An empty document.
    pub(crate) fn new() -> Self {
        Self {
            slots: vec![Self::slot(Kind::Document)],
        }
    }

    /// Build the tree of a parsed document, numbering nodes like the parser.
    pub(crate) fn read(xml: &Xml<'_>) -> Self {
        let mut tree = Self { slots: Vec::new() };
        for node in xml.root().descendants() {
            let kind = match node.node_type() {
                NodeType::Root => Kind::Document,
                NodeType::Element => {
                    let outer = node.parent_element().map_or_default(scope);
                    Kind::Element(Self::element(node, &outer))
                }
                NodeType::Text => Kind::Text(node.text().unwrap_or_default().to_owned()),
                NodeType::PI => Self::instruction(node),
                NodeType::Comment => Kind::Comment,
            };
            let id = Id(tree.slots.len());
            tree.slots.push(Self::slot(kind));
            debug_assert_eq!(node.id().get_usize(), id.0, "tree and parser disagree");
            if !node.is_comment()
                && let Some(parent) = node.parent()
            {
                tree.attach(id, Place::End(Id(parent.id().get_usize())));
            }
        }
        tree
    }

    fn slot(kind: Kind) -> Slot {
        Slot {
            kind,
            parent: None,
            first: None,
            last: None,
            prev: None,
            next: None,
        }
    }

    fn element(node: Node<'_, '_>, outer: &[(Option<&str>, &str)]) -> Element {
        let mut attributes = declarations(node, outer);
        let text = node.document().input_text();
        for attr in node.attributes() {
            let name = text.get(attr.range_qname()).unwrap_or(attr.name());
            attributes.push((name.to_owned(), attr.value().to_owned()));
        }
        Element {
            name: written(node).to_owned(),
            attributes,
        }
    }

    fn instruction(node: Node<'_, '_>) -> Kind {
        let pi = node.pi();
        Kind::Instruction {
            target: pi.map_or_default(|p| p.target).to_owned(),
            data: pi.and_then(|p| p.value).unwrap_or_default().to_owned(),
        }
    }

    /// The node that a parser node of the same document maps to.
    pub(crate) fn node(node: Node<'_, '_>) -> Id {
        Id(node.id().get_usize())
    }

    /// The document node.
    #[expect(
        clippy::unused_self,
        reason = "Node handles belong to one tree, so the root is asked of it"
    )]
    pub(crate) fn root(&self) -> Id {
        Id(0)
    }

    fn get(&self, id: Id) -> Option<&Slot> {
        self.slots.get(id.0)
    }

    fn get_mut(&mut self, id: Id) -> Option<&mut Slot> {
        self.slots.get_mut(id.0)
    }

    /// The element data of a node, if it is an element.
    pub(crate) fn element_ref(&self, id: Id) -> Option<&Element> {
        match &self.get(id)?.kind {
            Kind::Element(e) => Some(e),
            _ => None,
        }
    }

    fn element_mut(&mut self, id: Id) -> Option<&mut Element> {
        match &mut self.get_mut(id)?.kind {
            Kind::Element(e) => Some(e),
            _ => None,
        }
    }

    /// The parent of an attached node.
    pub(crate) fn parent(&self, id: Id) -> Option<Id> {
        self.get(id)?.parent
    }

    /// Children in order.
    pub(crate) fn children(&self, id: Id) -> impl Iterator<Item = Id> + '_ {
        std::iter::successors(self.get(id).and_then(|s| s.first), |&c| {
            self.get(c).and_then(|s| s.next)
        })
    }

    /// The previous sibling.
    pub(crate) fn previous(&self, id: Id) -> Option<Id> {
        self.get(id)?.prev
    }

    /// The text of a text node.
    pub(crate) fn text(&self, id: Id) -> Option<&str> {
        match &self.get(id)?.kind {
            Kind::Text(t) => Some(t),
            _ => None,
        }
    }

    fn push(&mut self, kind: Kind) -> Id {
        let id = Id(self.slots.len());
        self.slots.push(Self::slot(kind));
        id
    }

    /// A new detached element with a qualified name as written.
    pub(crate) fn new_element(&mut self, name: &str) -> Id {
        self.push(Kind::Element(Element {
            name: name.to_owned(),
            attributes: Vec::new(),
        }))
    }

    /// A new detached text node.
    pub(crate) fn new_text(&mut self, text: &str) -> Id {
        self.push(Kind::Text(text.to_owned()))
    }

    /// Remove a node with its subtree from its parent.
    pub(crate) fn detach(&mut self, id: Id) {
        let Some(slot) = self.get(id) else { return };
        let (parent, prev, next) = (slot.parent, slot.prev, slot.next);
        if let Some(p) = prev.and_then(|p| self.get_mut(p)) {
            p.next = next;
        } else if let Some(parent) = parent.and_then(|p| self.get_mut(p)) {
            parent.first = next;
        }
        if let Some(n) = next.and_then(|n| self.get_mut(n)) {
            n.prev = prev;
        } else if let Some(parent) = parent.and_then(|p| self.get_mut(p)) {
            parent.last = prev;
        }
        if let Some(slot) = self.get_mut(id) {
            slot.parent = None;
            slot.prev = None;
            slot.next = None;
        }
    }

    /// Put a detached node in place.
    pub(crate) fn attach(&mut self, id: Id, place: Place) {
        let (parent, prev, next) = match place {
            Place::End(parent) => (Some(parent), self.get(parent).and_then(|s| s.last), None),
            Place::Before(anchor) => {
                let slot = self.get(anchor);
                (
                    slot.and_then(|s| s.parent),
                    slot.and_then(|s| s.prev),
                    Some(anchor),
                )
            }
            Place::After(anchor) => {
                let slot = self.get(anchor);
                (
                    slot.and_then(|s| s.parent),
                    Some(anchor),
                    slot.and_then(|s| s.next),
                )
            }
        };
        let Some(parent) = parent else { return };
        if let Some(slot) = self.get_mut(id) {
            slot.parent = Some(parent);
            slot.prev = prev;
            slot.next = next;
        }
        match prev.and_then(|p| self.get_mut(p)) {
            Some(p) => p.next = Some(id),
            None => {
                if let Some(p) = self.get_mut(parent) {
                    p.first = Some(id);
                }
            }
        }
        match next.and_then(|n| self.get_mut(n)) {
            Some(n) => n.prev = Some(id),
            None => {
                if let Some(p) = self.get_mut(parent) {
                    p.last = Some(id);
                }
            }
        }
    }

    /// Move an attached node, keeping the namespaces its names resolve in.
    pub(crate) fn relocate(&mut self, id: Id, place: Place) {
        let before = self.bindings(id);
        self.detach(id);
        self.attach(id, place);
        let after = self.parent(id).map_or_default(|p| self.bindings(p));
        self.declare_missing(id, &before, &after);
    }

    fn declare_missing(
        &mut self,
        id: Id,
        needed: &[(Option<String>, String)],
        present: &[(Option<String>, String)],
    ) {
        let own: Vec<String> = self
            .element_ref(id)
            .map_or_default(|e| e.attributes.iter().map(|(n, _)| n.clone()).collect());
        let mut added = Vec::new();
        for (prefix, uri) in needed {
            let name = prefix
                .as_ref()
                .map_or_else(|| "xmlns".to_owned(), |p| format!("xmlns:{p}"));
            if own.contains(&name) {
                continue;
            }
            let current = present.iter().find(|(p, _)| p == prefix).map(|(_, u)| u);
            if current != Some(uri) && !(prefix.is_none() && uri.is_empty() && current.is_none()) {
                added.push((name, uri.clone()));
            }
        }
        if let Some(element) = self.element_mut(id) {
            for (index, declaration) in added.into_iter().enumerate() {
                element.attributes.insert(index, declaration);
            }
        }
    }

    /// The namespace bindings in scope at a node, innermost declaration first wins.
    pub(crate) fn bindings(&self, id: Id) -> Vec<(Option<String>, String)> {
        let mut result: Vec<(Option<String>, String)> = Vec::new();
        let mut current = Some(id);
        while let Some(node) = current {
            if let Some(element) = self.element_ref(node) {
                let fresh: Vec<_> = element
                    .attributes
                    .iter()
                    .filter_map(declared)
                    .filter(|(prefix, _)| !result.iter().any(|(p, _)| p == prefix))
                    .map(|(prefix, value)| (prefix, value.to_owned()))
                    .collect();
                result.extend(fresh);
            }
            current = self.parent(node);
        }
        result.retain(|(p, u)| p.is_some() || !u.is_empty());
        result
    }

    /// Whether a namespace is the default namespace at a node.
    pub(crate) fn is_default(&self, id: Id, uri: &str) -> bool {
        self.bindings(id)
            .iter()
            .any(|(p, u)| p.is_none() && u == uri)
    }

    /// A qualified name for a local name in a namespace at a place,
    /// with the declaration it needs, if any.
    pub(crate) fn qualify(&self, parent: Id, uri: &str, local: &str) -> (String, bool) {
        if self.is_default(parent, uri) {
            return (local.to_owned(), false);
        }
        let prefix = self
            .bindings(parent)
            .into_iter()
            .find_map(|(p, u)| p.filter(|_| u == uri));
        match prefix {
            Some(p) => (format!("{p}:{local}"), false),
            None => (local.to_owned(), true),
        }
    }

    /// A new detached element in a namespace, named to fit under `parent`.
    pub(crate) fn new_in(&mut self, parent: Id, uri: &str, local: &str) -> Id {
        let (name, declare) = self.qualify(parent, uri, local);
        let id = self.new_element(&name);
        if declare {
            self.set_attribute(id, "xmlns", uri);
        }
        id
    }

    /// The local part of an element name.
    pub(crate) fn local(&self, id: Id) -> Option<&str> {
        let name = &self.element_ref(id)?.name;
        Some(
            name.split_once(':')
                .map_or(name.as_str(), |(_, local)| local),
        )
    }

    /// The namespace an element name resolves to, empty for none.
    pub(crate) fn namespace(&self, id: Id) -> Option<String> {
        let name = &self.element_ref(id)?.name;
        let prefix = name.split_once(':').map(|(p, _)| p.to_owned());
        Some(
            self.bindings(id)
                .into_iter()
                .find(|(p, _)| *p == prefix)
                .map_or_default(|(_, uri)| uri),
        )
    }

    /// Whether an element has this namespace and local name.
    pub(crate) fn is(&self, id: Id, uri: &str, local: &str) -> bool {
        self.local(id) == Some(local) && self.namespace(id).as_deref() == Some(uri)
    }

    /// The first child element with this namespace and local name.
    pub(crate) fn child(&self, id: Id, uri: &str, local: &str) -> Option<Id> {
        self.children(id).find(|&c| self.is(c, uri, local))
    }

    /// Whether a node has element children.
    pub(crate) fn has_elements(&self, id: Id) -> bool {
        self.children(id).any(|c| self.element_ref(c).is_some())
    }

    /// The previous sibling element.
    pub(crate) fn previous_element(&self, id: Id) -> Option<Id> {
        std::iter::successors(self.previous(id), |&p| self.previous(p))
            .find(|&p| self.element_ref(p).is_some())
    }

    /// A new detached element with the name and attributes of another one.
    pub(crate) fn new_like(&mut self, id: Id) -> Id {
        let element = self.element_ref(id).cloned().unwrap_or_default();
        self.push(Kind::Element(element))
    }

    /// The whitespace text right before a node, for indenting a new sibling.
    pub(crate) fn indent(&self, id: Id) -> Option<String> {
        self.previous(id)
            .and_then(|p| self.text(p))
            .filter(|t| t.bytes().all(|b| b.is_ascii_whitespace()))
            .map(str::to_owned)
    }

    /// Attach a node next to a sibling, repeating the sibling's indentation.
    pub(crate) fn insert_indented(&mut self, id: Id, place: Place) {
        let indent = match place {
            Place::Before(s) | Place::After(s) => self.indent(s),
            Place::End(parent) => self.children(parent).last().and_then(|l| self.indent(l)),
        };
        let Some(indent) = indent else {
            return self.attach(id, place);
        };
        let space = self.new_text(&indent);
        match place {
            Place::After(sibling) => {
                self.attach(space, Place::After(sibling));
                self.attach(id, Place::After(space));
            }
            Place::Before(sibling) => {
                self.attach(id, Place::Before(sibling));
                self.attach(space, Place::Before(sibling));
            }
            Place::End(parent) => match self.children(parent).last() {
                Some(last) if self.text(last).is_some() => {
                    self.attach(space, Place::Before(last));
                    self.attach(id, Place::Before(last));
                }
                _ => {
                    self.attach(space, place);
                    self.attach(id, place);
                }
            },
        }
    }

    /// Detach a node together with the indentation right before it.
    pub(crate) fn remove_indented(&mut self, id: Id) {
        if self.indent(id).is_some()
            && let Some(space) = self.previous(id)
        {
            self.detach(space);
        }
        self.detach(id);
    }

    /// The value of an attribute by its qualified name as written.
    pub(crate) fn attribute(&self, id: Id, name: &str) -> Option<&str> {
        self.element_ref(id)?
            .attributes
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    /// Set an attribute, keeping its position if it exists.
    pub(crate) fn set_attribute(&mut self, id: Id, name: &str, value: &str) {
        let Some(element) = self.element_mut(id) else {
            return;
        };
        if let Some(slot) = element.attributes.iter_mut().find(|(n, _)| n == name) {
            value.clone_into(&mut slot.1);
        } else {
            element.attributes.push((name.to_owned(), value.to_owned()));
        }
    }

    /// Insert an attribute right after another one, or set it if it exists.
    pub(crate) fn set_attribute_after(&mut self, id: Id, after: &str, name: &str, value: &str) {
        if self.attribute(id, name).is_some() {
            return self.set_attribute(id, name, value);
        }
        let Some(element) = self.element_mut(id) else {
            return;
        };
        let at = element
            .attributes
            .iter()
            .position(|(n, _)| n == after)
            .map_or(element.attributes.len(), |i| i.saturating_add(1));
        element
            .attributes
            .insert(at, (name.to_owned(), value.to_owned()));
    }

    /// Remove an attribute by its qualified name as written.
    pub(crate) fn remove_attribute(&mut self, id: Id, name: &str) {
        if let Some(element) = self.element_mut(id) {
            element.attributes.retain(|(n, _)| n != name);
        }
    }

    /// Change the local part of an element name, keeping its prefix.
    pub(crate) fn rename(&mut self, id: Id, local: &str) {
        if let Some(element) = self.element_mut(id) {
            element.name = match element.name.split_once(':') {
                Some((prefix, _)) => format!("{prefix}:{local}"),
                None => local.to_owned(),
            };
        }
    }

    /// Replace the text of an element, keeping its other children.
    pub(crate) fn set_text(&mut self, id: Id, value: &str) {
        let texts: Vec<Id> = self
            .children(id)
            .filter(|&c| self.text(c).is_some())
            .collect();
        let mut texts = texts.into_iter();
        if let Some(first) = texts.next() {
            if let Some(Slot {
                kind: Kind::Text(t),
                ..
            }) = self.get_mut(first)
            {
                value.clone_into(t);
            }
        } else if !value.is_empty() {
            let text = self.new_text(value);
            self.attach(text, Place::End(id));
        }
        for rest in texts {
            self.detach(rest);
        }
    }

    /// Copy a subtree of another tree into this one, detached.
    pub(crate) fn copy_from(&mut self, other: &Self, id: Id) -> Id {
        let Some(slot) = other.get(id) else {
            return self.push(Kind::Text(String::new()));
        };
        let copy = self.push(slot.kind.clone());
        let children: Vec<Id> = other.children(id).collect();
        for child in children {
            let inner = self.copy_from(other, child);
            self.attach(inner, Place::End(copy));
        }
        copy
    }

    /// Copy a subtree of a tree into another place, declaring the namespaces
    /// it used in its old scope.
    pub(crate) fn graft(&mut self, other: &Self, id: Id, place: Place) -> Id {
        let copy = self.copy_from(other, id);
        self.attach(copy, place);
        let needed = other.bindings(id);
        let present = self.parent(copy).map_or_default(|p| self.bindings(p));
        self.declare_missing(copy, &needed, &present);
        copy
    }

    /// Parse a well-formed fragment in the namespace scope of `scope`.
    /// Returns its top-level nodes, detached.
    pub(crate) fn parse(&mut self, place: Id, fragment: &str) -> Result<Vec<Id>, Malformed> {
        let bindings = self.bindings(place);
        let mut wrapper = String::from("<w");
        for (prefix, uri) in &bindings {
            let name = prefix
                .as_ref()
                .map_or_else(|| "xmlns".to_owned(), |p| format!("xmlns:{p}"));
            let _ = write!(wrapper, r#" {name}="{}""#, escape_attribute(uri));
        }
        wrapper.push('>');
        wrapper.push_str(fragment);
        wrapper.push_str("</w>");
        let options = roxmltree::ParsingOptions {
            allow_dtd: false,
            ..roxmltree::ParsingOptions::default()
        };
        let xml =
            Xml::parse_with_options(&wrapper, options).map_err(|e| Malformed(e.to_string()))?;
        let top = xml.root_element();
        let outer = scope(top);
        Ok(top
            .children()
            .filter(|n| !n.is_comment())
            .map(|n| self.import(n, &outer))
            .collect())
    }

    fn import(&mut self, node: Node<'_, '_>, outer: &[(Option<&str>, &str)]) -> Id {
        let kind = match node.node_type() {
            NodeType::Element => Kind::Element(Self::element(node, outer)),
            NodeType::Text => Kind::Text(node.text().unwrap_or_default().to_owned()),
            NodeType::PI => Self::instruction(node),
            NodeType::Root | NodeType::Comment => Kind::Comment,
        };
        let id = self.push(kind);
        if node.is_element() {
            let inner = scope(node);
            for child in node.children().filter(|n| !n.is_comment()) {
                let copy = self.import(child, &inner);
                self.attach(copy, Place::End(id));
            }
        }
        id
    }

    /// Write the document as UTF-8 with an XML declaration.
    pub(crate) fn serialize(&self) -> Vec<u8> {
        let mut out = String::from(r#"<?xml version="1.0" encoding="UTF-8"?>"#);
        for child in self.children(self.root()) {
            out.push('\n');
            self.write(child, &mut out);
        }
        out.push('\n');
        out.into_bytes()
    }

    /// Write one subtree with the namespace declarations it inherits.
    pub(crate) fn fragment(&self, id: Id) -> String {
        let mut copy = Self::new();
        let root = copy.root();
        copy.graft(self, id, Place::End(root));
        let mut out = String::new();
        for child in copy.children(root) {
            copy.write(child, &mut out);
        }
        out
    }

    fn write(&self, id: Id, out: &mut String) {
        let Some(slot) = self.get(id) else { return };
        match &slot.kind {
            Kind::Element(element) => {
                out.push('<');
                out.push_str(&element.name);
                for (name, value) in &element.attributes {
                    out.push(' ');
                    out.push_str(name);
                    out.push_str("=\"");
                    out.push_str(&escape_attribute(value));
                    out.push('"');
                }
                if slot.first.is_none() {
                    out.push_str("/>");
                    return;
                }
                out.push('>');
                for child in self.children(id) {
                    self.write(child, out);
                }
                out.push_str("</");
                out.push_str(&element.name);
                out.push('>');
            }
            Kind::Text(text) => out.push_str(&escape_text(text)),
            Kind::Instruction { target, data } => {
                out.push_str("<?");
                out.push_str(target);
                if !data.is_empty() {
                    out.push(' ');
                    out.push_str(data);
                }
                out.push_str("?>");
            }
            Kind::Document | Kind::Comment => {}
        }
    }
}

/// Appends to a tree in document order, like a streaming writer.
#[derive(Debug)]
pub(crate) struct Builder {
    tree: Tree,
    open: Vec<Id>,
    broken: Option<String>,
}

impl Builder {
    /// A builder for a new document.
    pub(crate) fn new() -> Self {
        let tree = Tree::new();
        let root = tree.root();
        Self {
            tree,
            open: vec![root],
            broken: None,
        }
    }

    fn top(&self) -> Id {
        self.open.last().copied().unwrap_or(Id(0))
    }

    /// Start an element by its qualified name.
    pub(crate) fn open(&mut self, name: &str) {
        let element = self.tree.new_element(name);
        self.tree.attach(element, Place::End(self.top()));
        self.open.push(element);
    }

    /// Add an attribute to the element just started.
    pub(crate) fn attribute(&mut self, name: &str, value: &str) {
        let top = self.top();
        self.tree.set_attribute(top, name, value);
    }

    /// End the innermost open element.
    pub(crate) fn close(&mut self) {
        if self.open.len() > 1 {
            self.open.pop();
        }
    }

    /// Add character data.
    pub(crate) fn text(&mut self, value: &str) {
        let text = self.tree.new_text(value);
        self.tree.attach(text, Place::End(self.top()));
    }

    /// Add an element with text content.
    pub(crate) fn field(&mut self, name: &str, value: &str) {
        self.open(name);
        self.text(value);
        self.close();
    }

    /// Add well-formed markup, parsed in the scope of the open element.
    pub(crate) fn markup(&mut self, xml: &str) {
        if xml.is_empty() {
            return;
        }
        let top = self.top();
        match self.tree.parse(top, xml) {
            Ok(nodes) => {
                for node in nodes {
                    self.tree.attach(node, Place::End(top));
                }
            }
            Err(Malformed(message)) => {
                self.broken.get_or_insert(message);
            }
        }
    }

    /// The finished tree, or why some markup did not parse.
    pub(crate) fn finish(self) -> Result<Tree, String> {
        match self.broken {
            Some(message) => Err(message),
            None => Ok(self.tree),
        }
    }

    /// Hand over what was written so far and start over.
    pub(crate) fn take(&mut self) -> Result<Tree, String> {
        std::mem::replace(self, Self::new()).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::{Place, Tree};

    fn round_trip(xml: &str) -> String {
        let doc = roxmltree::Document::parse(xml).unwrap();
        String::from_utf8(Tree::read(&doc).serialize()).unwrap()
    }

    #[test]
    fn writes_names_declarations_and_text_as_read() {
        let out = round_trip(
            "<?xml version='1.0'?><!--c--><p:a xmlns:p='urn:x' xmlns='urn:d' b='1&#10;'>\
             <b>&lt;&amp;<![CDATA[>]]>&#13;</b><?pi data?><!--x--><c/></p:a>",
        );
        assert_eq!(
            out,
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<p:a xmlns:p=\"urn:x\" \
             xmlns=\"urn:d\" b=\"1&#10;\"><b>&lt;&amp;&gt;&#13;</b><?pi data?><c/></p:a>\n"
        );
    }

    #[test]
    fn keeps_an_undeclared_default_namespace() {
        let out = round_trip("<a xmlns='urn:d'><b xmlns=''/></a>");
        assert!(out.contains(r#"<b xmlns=""/>"#), "{out}");
    }

    #[test]
    fn moving_keeps_namespaces() {
        let doc = roxmltree::Document::parse("<r><a xmlns='urn:a'><x/></a><b xmlns='urn:b'/></r>")
            .unwrap();
        let mut tree = Tree::read(&doc);
        let x = doc.descendants().find(|n| n.tag_name().name() == "x");
        let b = doc.descendants().find(|n| n.tag_name().name() == "b");
        let (x, b) = (Tree::node(x.unwrap()), Tree::node(b.unwrap()));
        tree.relocate(x, Place::End(b));
        let out = String::from_utf8(tree.serialize()).unwrap();
        assert!(
            out.contains(r#"<b xmlns="urn:b"><x xmlns="urn:a"/></b>"#),
            "{out}"
        );
    }

    #[test]
    fn parses_fragments_in_scope() {
        let doc = roxmltree::Document::parse("<r xmlns='urn:d'><a/></r>").unwrap();
        let mut tree = Tree::read(&doc);
        let a = Tree::node(doc.root_element().first_child().unwrap());
        let nodes = tree.parse(a, "<b>t</b>").unwrap();
        for node in nodes {
            tree.attach(node, Place::End(a));
        }
        let out = String::from_utf8(tree.serialize()).unwrap();
        assert!(out.contains("<a><b>t</b></a>"), "{out}");
    }
}
