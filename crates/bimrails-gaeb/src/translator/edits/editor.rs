//! Working copy for bill edits whose element handles follow each committed change.

use super::{
    BillEdit, BillEntry, Diagnostic, Document, Node, SchemaValidator, namespace_insert, parse,
    token, unique,
};
use std::{
    collections::HashMap,
    ops::Range,
    sync::{Arc, Mutex, MutexGuard, Weak},
};

/// A working copy. Clones and element references share the same edits.
///
/// An edit fails on OZ, element reference and category tax findings only if
/// it introduces them. Findings the document already had, matched by rule and
/// element ID, do not block edits, so single edits can repair them one by one.
///
/// # Cost
///
/// Every operation is linear in the size of the whole document, however
/// small the change: it parses the current XML, writes a new buffer, reads
/// the result completely again, parses it once more for element references
/// and OZ rules, and runs the schema validator. The convenience methods
/// ([`Self::renumber`], [`Self::remove`], [`Self::insert_before`],
/// [`Self::append`], [`Self::move_to`], [`Self::move_before`],
/// [`Self::replace`]) each pay this once. For many changes, pass them to
/// [`Self::apply_edits`], which pays it once for the whole batch and also
/// accepts intermediate states that would be invalid on their own.
#[derive(Clone, Debug)]
pub struct Editor<V> {
    state: WorkingCopy,
    schema: V,
}

#[derive(Clone, Debug)]
struct WorkingCopy(Arc<Mutex<Current>>);

/// A live GAEB element in one working copy.
#[derive(Clone, Debug)]
pub struct Element {
    owner: WorkingCopy,
    id: String,
    token: Weak<()>,
}

#[derive(Debug)]
struct Current {
    validated: bool,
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
    namespace_insert(crate::translator::raw(node), xml.root(), Some(node), false)
}

impl crate::Translated<'_, crate::Award> {
    /// Start an independent working copy with the official schema for this profile.
    /// After the first successful validation, changing existing OZ attributes
    /// uses the GAEB token restrictions without another XSD pass.
    #[must_use]
    pub fn editor<V: SchemaValidator>(&self, schema: V) -> Editor<V> {
        Editor {
            schema,
            state: WorkingCopy(Arc::new(Mutex::new(Current {
                validated: false,
                doc: self.source.clone(),
                links: HashMap::new(),
            }))),
        }
    }
}

impl WorkingCopy {
    fn current(&self) -> Result<MutexGuard<'_, Current>, Diagnostic> {
        self.0
            .lock()
            .map_err(|_| Diagnostic::unlocated("edit.lock", "working copy unavailable"))
    }
}

impl<V: SchemaValidator> Editor<V> {
    /// Snapshot of the last successful edit.
    ///
    /// # Errors
    /// Fails if the working copy lock has been poisoned.
    pub fn document(&self) -> Result<Document, crate::Error> {
        Ok(self.state.current()?.doc.clone())
    }

    /// Track a GAEB element by ID, even in a read-only phase.
    ///
    /// # Errors
    /// The document must be identifiable and the ID must resolve uniquely.
    pub fn element(&self, id: &str) -> Result<Element, crate::Error> {
        let id = token(id);
        let mut current = self.state.current()?;
        current.doc.identified()?;
        let xml = parse(&current.doc)?;
        let node = unique(xml.root_element(), id)?;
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
            owner: self.state.clone(),
            id: id.into(),
            token: Arc::downgrade(&link.token),
        })
    }

    /// Delete the subtree and invalidate all its element handles.
    /// Costs a full document pass; batch changes with [`Self::apply_edits`].
    ///
    /// # Errors
    /// Invalid edits leave the working copy unchanged.
    pub fn remove(&self, id: &str) -> Result<(), crate::Error> {
        self.apply_edits(&[BillEdit::Remove(id.into())])
    }

    /// Insert a position or category before the given ID.
    /// Costs a full document pass; batch changes with [`Self::apply_edits`].
    ///
    /// # Errors
    /// Invalid edits leave the working copy unchanged.
    pub fn insert_before(&self, id: &str, entry: BillEntry) -> Result<(), crate::Error> {
        self.apply_edits(&[BillEdit::InsertBefore(id.into(), entry)])
    }

    /// Add a position or category to a bill or category.
    /// Costs a full document pass; batch changes with [`Self::apply_edits`].
    ///
    /// # Errors
    /// Invalid edits leave the working copy unchanged.
    pub fn append(&self, parent_id: &str, entry: BillEntry) -> Result<(), crate::Error> {
        self.apply_edits(&[BillEdit::Append(parent_id.into(), entry)])
    }

    /// Move a subtree to the end of the given bill or category.
    /// Costs a full document pass; batch changes with [`Self::apply_edits`].
    ///
    /// # Errors
    /// Invalid edits leave the working copy unchanged.
    pub fn move_to(&self, id: &str, parent_id: &str) -> Result<(), crate::Error> {
        self.apply_edits(&[BillEdit::MoveTo {
            id: id.into(),
            parent_id: parent_id.into(),
        }])
    }

    /// Replace a subtree while retaining its ID and kind.
    /// Costs a full document pass; batch changes with [`Self::apply_edits`].
    ///
    /// # Errors
    /// Invalid edits leave the working copy unchanged.
    pub fn replace(&self, id: &str, entry: BillEntry) -> Result<(), crate::Error> {
        self.apply_edits(&[BillEdit::Replace(id.into(), entry)])
    }

    /// Move a subtree before another ID, including across categories.
    /// Costs a full document pass; batch changes with [`Self::apply_edits`].
    ///
    /// # Errors
    /// Invalid edits leave the working copy unchanged.
    pub fn move_before(&self, id: &str, anchor_id: &str) -> Result<(), crate::Error> {
        self.apply_edits(&[BillEdit::MoveBefore {
            id: id.into(),
            anchor_id: anchor_id.into(),
        }])
    }

    /// Commit one batch and refresh live elements only on success.
    /// The whole batch costs one document pass and one schema validation.
    ///
    /// # Errors
    /// Rejected batches leave the document and all handles untouched.
    pub fn apply_edits<'e>(
        &self,
        edits: impl IntoIterator<Item = &'e BillEdit>,
    ) -> Result<(), crate::Error> {
        let mut current = self.state.current()?;
        let doc = current
            .doc
            .apply_edits(&self.schema, current.validated, edits)?;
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
        current.validated = true;
        Ok(())
    }

    /// Set a local OZ part and optional final index, keeping its ID.
    /// Costs a full document pass; batch changes with [`Self::apply_edits`].
    ///
    /// # Errors
    /// Invalid edits leave the working copy unchanged.
    pub fn renumber(
        &self,
        id: &str,
        number: &str,
        index: Option<&str>,
    ) -> Result<(), crate::Error> {
        self.apply_edits(&[BillEdit::Renumber {
            id: id.into(),
            number: number.into(),
            index: index.map(str::to_owned),
        }])
    }
}

impl Element {
    /// Copy the position or category with a new identity and local OZ.
    ///
    /// # Errors
    /// Requires a live, numbered position or category.
    pub fn entry(
        &self,
        id: &str,
        number: &str,
        index: Option<&str>,
    ) -> Result<BillEntry, crate::Error> {
        BillEntry::parse(&self.to_bytes()?, Some((id, number, index))).map_err(Into::into)
    }

    /// UTF-8 XML fragment of the current subtree, suitable for editing.
    ///
    /// # Errors
    /// Deleted elements report `edit.deleted`, including after reuse of their ID.
    pub fn to_bytes(&self) -> Result<Vec<u8>, crate::Error> {
        let current = self.owner.current()?;
        let link = current
            .links
            .get(&self.id)
            .filter(|link| self.token.ptr_eq(&Arc::downgrade(&link.token)))
            .ok_or_else(|| {
                Diagnostic::unlocated("edit.deleted", format!("deleted element {}", self.id))
            })?;
        let (at, bindings) = &link.inherited;
        let (head, rest) = current
            .doc
            .xml_bytes()
            .get(link.range.clone())
            .and_then(|raw| raw.split_at_checked(*at))
            .ok_or_else(|| Diagnostic::unlocated("edit.kind", "invalid element span"))?;
        Ok([head, bindings.as_bytes(), rest].concat())
    }
}
