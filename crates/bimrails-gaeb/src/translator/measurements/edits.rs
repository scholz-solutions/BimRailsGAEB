//! Inserts REB takeoff rows into X31 items in address order.

use crate::{
    Diagnostic, Document, IssueData, SchemaValidator,
    measurement::address,
    translator::{
        Node, error,
        fields::child,
        issue::header,
        items, parse,
        tree::{Id, Place, Tree},
        written,
    },
};
use std::collections::{BTreeMap, HashSet};

// GAEB 3.4 §7.2.2 and REB-VB 23.003 (2009) §2.2.5 count characters, not UTF-8 bytes.
fn key(node: Node<'_, '_>, row: &str) -> Result<String, Diagnostic> {
    if row.chars().count() != 80
        || !row.starts_with("           ")
        || row.contains(['\n', '\r', '\t'])
    {
        return Err(error(
            node,
            "measurement.row",
            "expected 80 characters starting with eleven spaces",
        ));
    }
    address(&row.chars().skip(69).take(6).collect::<String>())
        .ok_or_else(|| error(node, "measurement.address", "invalid REB address"))
}

// A detached QDetermItem with one QTakeoff row, named for `scope`.
fn entry(tree: &mut Tree, scope: Id, ns: &str, row: &str) -> Id {
    let item = tree.new_in(scope, ns, "QDetermItem");
    let takeoff = tree.new_in(scope, ns, "QTakeoff");
    tree.set_attribute(takeoff, "Row", row);
    tree.attach(takeoff, Place::End(item));
    item
}

fn insert(tree: &mut Tree, item: Node<'_, '_>, additions: &[String]) -> Result<(), Diagnostic> {
    let qty = child(item, "QtyDeterm");
    let parent = qty.unwrap_or(item);
    let scope = Tree::node(parent);
    let mut pending = Vec::with_capacity(additions.len());
    for row in additions {
        pending.push((key(item, row)?, row));
    }
    pending.sort_by(|a, b| a.0.cmp(&b.0));
    let mut pending = pending.into_iter().peekable();
    let ns = item.tag_name().namespace().unwrap_or_default();
    let existing: Vec<_> = parent
        .children()
        .filter(|n| n.has_tag_name((ns, "QDetermItem")))
        .collect();
    let mut ordered = Vec::with_capacity(existing.len());
    for &node in &existing {
        let row = child(node, "QTakeoff")
            .and_then(|n| n.attribute("Row"))
            .ok_or_else(|| error(node, "measurement.row", "missing QTakeoff/@Row"))?;
        ordered.push((key(node, row)?, node));
    }
    // REB-VB 23.003 §2.2.5 permits additions out of order. Move whole entries,
    // including their catalogues, into address order.
    ordered.sort_by(|a, b| a.0.cmp(&b.0));
    let slots: HashSet<Id> = existing.iter().map(|&n| Tree::node(n)).collect();
    let mut ordered = ordered.into_iter();
    let children: Vec<Id> = tree.children(scope).collect();
    let mut sequence = Vec::with_capacity(children.len().saturating_add(additions.len()));
    let mut last = None;
    for child in children {
        if !slots.contains(&child) {
            // Without entries, new rows follow the quantity.
            if existing.is_empty() && tree.is(child, ns, "Qty") {
                last = Some(sequence.len());
            }
            sequence.push(child);
            continue;
        }
        let Some((next, node)) = ordered.next() else {
            break;
        };
        let indent = tree.indent(child);
        while let Some((_, row)) = pending.next_if(|(key, _)| key < &next) {
            sequence.push(entry(tree, scope, ns, row));
            if let Some(space) = &indent {
                sequence.push(tree.new_text(space));
            }
        }
        last = Some(sequence.len());
        sequence.push(Tree::node(node));
    }
    let rest: Vec<&String> = pending.map(|(_, row)| row).collect();
    if !rest.is_empty() {
        append(tree, item, qty.is_some(), &mut sequence, last, &rest);
    }
    let current: Vec<Id> = tree.children(scope).collect();
    for node in current {
        tree.detach(node);
    }
    for node in sequence {
        tree.attach(node, Place::End(scope));
    }
    Ok(())
}

// Rows after every existing entry: after the last one or the quantity, or in
// a new QtyDeterm before any catalogue assignment.
fn append(
    tree: &mut Tree,
    item: Node<'_, '_>,
    determined: bool,
    sequence: &mut Vec<Id>,
    last: Option<usize>,
    rows: &[&String],
) {
    let ns = item.tag_name().namespace().unwrap_or_default();
    let scope = Tree::node(child(item, "QtyDeterm").unwrap_or(item));
    if let Some(at) = last {
        let indent = sequence.get(at).and_then(|&n| tree.indent(n));
        let mut tail = Vec::new();
        for row in rows {
            if let Some(space) = &indent {
                tail.push(tree.new_text(space));
            }
            tail.push(entry(tree, scope, ns, row));
        }
        let at = at.saturating_add(1).min(sequence.len());
        sequence.splice(at..at, tail);
    } else if determined {
        for row in rows {
            let node = entry(tree, scope, ns, row);
            sequence.push(node);
        }
    } else {
        let owner = Tree::node(item);
        let place =
            child(item, "CtlgAssign").map_or(Place::End(owner), |c| Place::Before(Tree::node(c)));
        let block = tree.new_in(owner, ns, "QtyDeterm");
        tree.insert_indented(block, place);
        for row in rows {
            let node = entry(tree, block, ns, row);
            tree.attach(node, Place::End(block));
        }
    }
}

// GAEB 3.2–3.4 §7.3, REB-VB 23.003 §§2.2.6, 2.4. A reference to a
// subtotal can change other positions. Preserve unrelated pre-existing discrepancies.
fn changed_totals(
    source: &Document,
    result: &Document,
    rows: &BTreeMap<String, Vec<String>>,
) -> Result<BTreeMap<String, bigdecimal::BigDecimal>, Diagnostic> {
    let mut updates = BTreeMap::new();
    for item in crate::Translated::<crate::QtyDeterm>::try_from(result)?.measurements()? {
        if let (Some(total), Some(stated)) = (item.total, item.stated)
            && stated.number() != &total
        {
            updates.insert(item.id, total.0);
        }
    }
    let edited = |id: &String| rows.get(id).is_some_and(|v| !v.is_empty());
    if updates.keys().any(|id| !edited(id)) {
        for item in crate::Translated::<crate::QtyDeterm>::try_from(source)?.measurements()? {
            if !edited(&item.id) && updates.get(&item.id) == item.total.as_ref().map(|n| &n.0) {
                updates.remove(&item.id);
            }
        }
    }
    Ok(updates)
}

impl crate::Translated<'_, crate::QtyDeterm> {
    /// Insert 80-character REB rows by X31 item ID in address order.
    ///
    /// # Errors
    /// Rejects unknown IDs, invalid issuer data, REB errors and invalid X31 output.
    pub fn add_takeoffs(
        &self,
        schema: &dyn SchemaValidator,
        data: &IssueData<'_>,
        rows: &BTreeMap<String, Vec<String>>,
    ) -> Result<Document, crate::Error> {
        let profile = self.source.identified()?;
        if profile.phase != "31" {
            return Err(Diagnostic::unlocated("measurement.phase", "requires X31").into());
        }
        let xml = parse(self.source)?;
        let root = xml.root_element();
        let mut tree = Tree::read(&xml);
        header(&mut tree, root, data)?;
        let mut targets = BTreeMap::new();
        for item in items(root, profile.namespace) {
            let Some(id) = item.attribute("ID") else {
                continue;
            };
            if targets.insert(id, item).is_some() {
                return Err(error(item, "edit.id", "ambiguous X31 item ID").into());
            }
        }
        for (id, additions) in rows {
            let item = targets
                .get(id.as_str())
                .ok_or_else(|| error(root, "edit.id", "unknown X31 item ID"))?;
            if !additions.is_empty() {
                insert(&mut tree, *item, additions)?;
            }
        }
        let mut result = written(&tree)?;
        let totals = changed_totals(self.source, &result, rows)?;
        if !totals.is_empty() {
            for (id, total) in totals {
                if let Some(&item) = targets.get(id.as_str())
                    && let Some(qty) = child(item, "QtyDeterm").and_then(|node| child(node, "Qty"))
                {
                    tree.set_text(Tree::node(qty), &total.to_plain_string());
                }
            }
            result = written(&tree)?;
        }
        if let Some(error) = schema.validate(&result).into_iter().next() {
            return Err(error.into());
        }
        Ok(result)
    }
}
