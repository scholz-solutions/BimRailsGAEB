//! Working copy for bill edits whose element handles follow each committed change.

use super::{
    BillEdit, BillEntry, Diagnostic, Document, SchemaValidator, entry::written, token, unique,
};
use std::{
    collections::HashMap,
    sync::atomic::{AtomicU64, Ordering},
};

/// A working copy of a bill. Every edit takes `&mut self`; share it between
/// threads behind a lock of your own.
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
    validated: bool,
    doc: Document,
    links: HashMap<String, Link>,
    schema: V,
}

/// The key of one GAEB element in the working copy that issued it. It follows
/// the element through later edits and ends with the element's removal, even
/// if the ID is used again.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Element {
    id: String,
    issue: u64,
}

#[derive(Clone, Debug)]
struct Link {
    kind: String,
    issue: u64,
}

// Keys are numbered across all working copies, so one of another working
// copy never resolves.
static ISSUED: AtomicU64 = AtomicU64::new(0);

impl crate::Translated<'_, crate::central::Award> {
    /// Start an independent working copy with the official schema for this profile.
    /// After the first successful validation, changing existing OZ attributes
    /// uses the GAEB token restrictions without another XSD pass.
    #[must_use]
    pub fn editor<V: SchemaValidator>(&self, schema: V) -> Editor<V> {
        Editor {
            schema,
            validated: false,
            doc: self.source.clone(),
            links: HashMap::new(),
        }
    }
}

impl<V: SchemaValidator> Editor<V> {
    /// The document as of the last successful edit.
    #[must_use]
    pub fn document(&self) -> &Document {
        &self.doc
    }

    /// Track a GAEB element by ID, even in a read-only phase.
    ///
    /// # Errors
    /// The document must be identifiable and the ID must resolve uniquely.
    pub fn element(&mut self, id: &str) -> Result<Element, crate::Error> {
        let id = token(id);
        self.doc.identified()?;
        let xml = crate::translator::parse_written(&self.doc)?;
        let node = unique(xml.root_element(), id)?;
        let kind = node.tag_name().name().to_owned();
        let link = self.links.entry(id.into()).or_insert_with(|| Link {
            kind,
            issue: ISSUED.fetch_add(1, Ordering::Relaxed),
        });
        Ok(Element {
            id: id.into(),
            issue: link.issue,
        })
    }

    /// Delete the subtree and invalidate all its element handles.
    /// Costs a full document pass; batch changes with [`Self::apply_edits`].
    ///
    /// # Errors
    /// Invalid edits leave the working copy unchanged.
    pub fn remove(&mut self, id: &str) -> Result<(), crate::Error> {
        self.apply_edits(&[BillEdit::Remove(id.into())])
    }

    /// Insert a position or category before the given ID.
    /// Costs a full document pass; batch changes with [`Self::apply_edits`].
    ///
    /// # Errors
    /// Invalid edits leave the working copy unchanged.
    pub fn insert_before(&mut self, id: &str, entry: BillEntry) -> Result<(), crate::Error> {
        self.apply_edits(&[BillEdit::InsertBefore(id.into(), entry)])
    }

    /// Add a position or category to a bill or category.
    /// Costs a full document pass; batch changes with [`Self::apply_edits`].
    ///
    /// # Errors
    /// Invalid edits leave the working copy unchanged.
    pub fn append(&mut self, parent_id: &str, entry: BillEntry) -> Result<(), crate::Error> {
        self.apply_edits(&[BillEdit::Append(parent_id.into(), entry)])
    }

    /// Move a subtree to the end of the given bill or category.
    /// Costs a full document pass; batch changes with [`Self::apply_edits`].
    ///
    /// # Errors
    /// Invalid edits leave the working copy unchanged.
    pub fn move_to(&mut self, id: &str, parent_id: &str) -> Result<(), crate::Error> {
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
    pub fn replace(&mut self, id: &str, entry: BillEntry) -> Result<(), crate::Error> {
        self.apply_edits(&[BillEdit::Replace(id.into(), entry)])
    }

    /// Move a subtree before another ID, including across categories.
    /// Costs a full document pass; batch changes with [`Self::apply_edits`].
    ///
    /// # Errors
    /// Invalid edits leave the working copy unchanged.
    pub fn move_before(&mut self, id: &str, anchor_id: &str) -> Result<(), crate::Error> {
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
        &mut self,
        edits: impl IntoIterator<Item = &'e BillEdit>,
    ) -> Result<(), crate::Error> {
        let doc = self.doc.apply_edits(&self.schema, self.validated, edits)?;
        if !self.links.is_empty() {
            let xml = crate::translator::parse_written(&doc)?;
            let ns = doc.editable_namespace()?;
            // A removed element's key stays invalid even if its ID is used again.
            let mut live = HashMap::new();
            for node in xml
                .descendants()
                .filter(|n| n.tag_name().namespace() == Some(ns))
            {
                if let Some(id) = node.attribute("ID").map(token)
                    && let Some((key, link)) = self.links.remove_entry(id)
                    && link.kind == node.tag_name().name()
                {
                    live.insert(key, link);
                }
            }
            self.links = live;
        }
        self.doc = doc;
        self.validated = true;
        Ok(())
    }

    /// Set a local OZ part and optional final index, keeping its ID.
    /// Costs a full document pass; batch changes with [`Self::apply_edits`].
    ///
    /// # Errors
    /// Invalid edits leave the working copy unchanged.
    pub fn renumber(
        &mut self,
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

impl<V: SchemaValidator> Editor<V> {
    /// Copy the position or category with a new identity and local OZ.
    ///
    /// # Errors
    /// Requires a live, numbered position or category.
    pub fn entry(
        &self,
        element: &Element,
        id: &str,
        number: &str,
        index: Option<&str>,
    ) -> Result<BillEntry, crate::Error> {
        BillEntry::parse(&self.to_bytes(element)?, Some((id, number, index))).map_err(Into::into)
    }

    /// UTF-8 XML of the element's current subtree with the namespace
    /// declarations it inherits, suitable for editing.
    ///
    /// # Errors
    /// Removed elements report `edit.deleted`, including after reuse of their ID.
    pub fn to_bytes(&self, element: &Element) -> Result<Vec<u8>, crate::Error> {
        self.links
            .get(&element.id)
            .filter(|link| link.issue == element.issue)
            .ok_or_else(|| {
                Diagnostic::unlocated("edit.deleted", format!("deleted element {}", element.id))
            })?;
        let xml = crate::translator::parse_written(&self.doc)?;
        let node = unique(xml.root_element(), &element.id)?;
        Ok(written(node).into_bytes())
    }
}
