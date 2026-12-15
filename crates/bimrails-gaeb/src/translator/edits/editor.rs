use super::{Diagnostic, Document, Node, Schema, namespace_insert, parse, target, token};
use std::{
    collections::HashMap,
    ops::Range,
    sync::{Arc, Mutex, MutexGuard, Weak},
};

/// A working copy. Clones and element references share the same edits.
#[derive(Clone, Debug)]
pub struct Editor(Arc<Mutex<Current>>);

/// A live position or category in one working copy.
#[derive(Clone, Debug)]
pub struct Element {
    owner: Editor,
    id: String,
    token: Weak<()>,
}

#[derive(Debug)]
struct Current {
    doc: Document,
    links: HashMap<String, Link>,
}

#[derive(Debug)]
struct Link {
    kind: String,
    range: Range<usize>,
    inherited: (usize, String),
    token: Arc<()>,
}

fn inherited(node: Node<'_, '_>) -> (usize, String) {
    // Unprefixed GAEB fragments inherit the destination's namespace on insertion.
    if node.namespaces().all(|ns| ns.name().is_none()) {
        return (0, String::new());
    }
    let xml = node.document();
    namespace_insert(
        &xml.input_text()[node.range()],
        xml.root(),
        Some(node),
        false,
    )
}

impl Document {
    /// Start an independent working copy without modifying this document.
    #[must_use]
    pub fn editor(&self) -> Editor {
        Editor(Arc::new(Mutex::new(Current {
            doc: self.clone(),
            links: HashMap::new(),
        })))
    }
}

impl Editor {
    fn current(&self) -> Result<MutexGuard<'_, Current>, Diagnostic> {
        self.0.lock().map_err(|_| Diagnostic {
            code: "edit.lock",
            message: "working copy unavailable".into(),
            line: 1,
            column: 1,
        })
    }

    /// Snapshot of the last successful edit.
    ///
    /// # Errors
    /// Fails if the working copy lock has been poisoned.
    pub fn document(&self) -> Result<Document, Diagnostic> {
        Ok(self.current()?.doc.clone())
    }

    /// Track a position or category across successful edits.
    ///
    /// # Errors
    /// The ID must identify a unique editable element.
    pub fn element(&self, id: &str) -> Result<Element, Diagnostic> {
        let id = token(id);
        let mut current = self.current()?;
        let ns = current.doc.editable_namespace()?;
        let xml = parse(&current.doc)?;
        let node = target(xml.root_element(), id, ns)?;
        let kind = node.tag_name().name().to_owned();
        let range = node.range();
        let inherited = inherited(node);
        let link = current.links.entry(id.into()).or_insert_with(|| Link {
            kind,
            range,
            inherited,
            token: Arc::new(()),
        });
        Ok(Element {
            owner: self.clone(),
            id: id.into(),
            token: Arc::downgrade(&link.token),
        })
    }

    fn update(
        &self,
        edit: impl FnOnce(&Document) -> Result<Document, Diagnostic>,
    ) -> Result<(), Diagnostic> {
        let mut current = self.current()?;
        let doc = edit(&current.doc)?;
        if !current.links.is_empty() {
            let xml = parse(&doc)?;
            let ns = doc.editable_namespace()?;
            // Removing a token permanently invalidates old handles even if an ID is reused.
            let mut live = HashMap::new();
            for node in xml
                .descendants()
                .filter(|n| n.tag_name().namespace() == Some(ns))
            {
                if let Some(id) = node.attribute("ID").map(token)
                    && let Some((key, mut link)) = current.links.remove_entry(id)
                    && Arc::weak_count(&link.token) > 0
                    && link.kind == node.tag_name().name()
                {
                    link.range = node.range();
                    link.inherited = inherited(node);
                    live.insert(key, link);
                }
            }
            current.links = live;
        }
        current.doc = doc;
        Ok(())
    }

    /// Apply [`Document::remove`] and invalidate references to the entire subtree.
    ///
    /// # Errors
    /// Invalid edits leave the working copy unchanged.
    pub fn remove(&self, schema: &Schema, id: &str) -> Result<(), Diagnostic> {
        self.update(|doc| doc.remove(schema, id))
    }

    /// Apply [`Document::insert_before`].
    ///
    /// # Errors
    /// Invalid edits leave the working copy unchanged.
    pub fn insert_before(
        &self,
        schema: &Schema,
        id: &str,
        fragment: &[u8],
    ) -> Result<(), Diagnostic> {
        self.update(|doc| doc.insert_before(schema, id, fragment))
    }

    /// Apply [`Document::append`].
    ///
    /// # Errors
    /// Invalid edits leave the working copy unchanged.
    pub fn append(
        &self,
        schema: &Schema,
        parent_id: &str,
        fragment: &[u8],
    ) -> Result<(), Diagnostic> {
        self.update(|doc| doc.append(schema, parent_id, fragment))
    }

    /// Apply [`Document::move_to`].
    ///
    /// # Errors
    /// Invalid edits leave the working copy unchanged.
    pub fn move_to(&self, schema: &Schema, id: &str, parent_id: &str) -> Result<(), Diagnostic> {
        self.update(|doc| doc.move_to(schema, id, parent_id))
    }

    /// Apply [`Document::replace`].
    ///
    /// # Errors
    /// Invalid edits leave the working copy unchanged.
    pub fn replace(&self, schema: &Schema, id: &str, fragment: &[u8]) -> Result<(), Diagnostic> {
        self.update(|doc| doc.replace(schema, id, fragment))
    }

    /// Apply [`Document::move_before`].
    ///
    /// # Errors
    /// Invalid edits leave the working copy unchanged.
    pub fn move_before(
        &self,
        schema: &Schema,
        id: &str,
        anchor_id: &str,
    ) -> Result<(), Diagnostic> {
        self.update(|doc| doc.move_before(schema, id, anchor_id))
    }

    /// Apply [`Document::renumber`].
    ///
    /// # Errors
    /// Invalid edits leave the working copy unchanged.
    pub fn renumber(
        &self,
        schema: &Schema,
        id: &str,
        number: &str,
        index: Option<&str>,
    ) -> Result<(), Diagnostic> {
        self.update(|doc| doc.renumber(schema, id, number, index))
    }
}

impl Element {
    /// UTF-8 XML fragment of the current subtree, suitable for editing.
    ///
    /// # Errors
    /// Deleted elements report `edit.deleted`, including after reuse of their ID.
    pub fn to_bytes(&self) -> Result<Vec<u8>, Diagnostic> {
        let current = self.owner.current()?;
        let link = current
            .links
            .get(&self.id)
            .filter(|link| self.token.ptr_eq(&Arc::downgrade(&link.token)))
            .ok_or_else(|| {
                current
                    .doc
                    .at(0, "edit.deleted", format!("deleted element {}", self.id))
            })?;
        let (at, bindings) = &link.inherited;
        let (head, rest) = current.doc.xml_bytes()[link.range.clone()].split_at(*at);
        Ok([head, bindings.as_bytes(), rest].concat())
    }
}
