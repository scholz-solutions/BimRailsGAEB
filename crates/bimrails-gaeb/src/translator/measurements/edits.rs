//! Inserts REB takeoff rows into X31 items in address order without reserializing existing rows.

use crate::{
    Diagnostic, Document, IssueData, SchemaValidator,
    measurement::address,
    translator::{
        Node,
        edits::append::{at_end, wrap},
        error,
        fields::child,
        issue::header,
        items, parse,
        rewrite::{Changes, apply, replace, whitespace},
    },
};
use quick_xml::escape::escape;
use std::collections::BTreeMap;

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

fn entry(parent: Node<'_, '_>, row: &str) -> String {
    wrap(
        parent,
        "QDetermItem",
        &format!(r#"<QTakeoff Row="{}"/>"#, escape(row)),
    )
}

fn insert(
    item: Node<'_, '_>,
    additions: &[String],
    changes: &mut Changes,
) -> Result<(), Diagnostic> {
    let qty = child(item, "QtyDeterm");
    let parent = qty.unwrap_or(item);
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
    // including their catalogues, without reserializing any original row.
    ordered.sort_by(|a, b| a.0.cmp(&b.0));
    for (&slot, (next, node)) in existing.iter().zip(ordered) {
        let mut before = String::new();
        while let Some((_, row)) = pending.next_if(|(key, _)| key < &next) {
            before.push_str(&entry(parent, row));
            before.push_str(whitespace(slot));
        }
        if !before.is_empty() {
            let at = slot.range().start;
            changes.push((at..at, before));
        }
        if slot != node {
            changes.push((slot.range(), crate::translator::raw(node).into()));
        }
    }
    if pending.peek().is_none() {
        return Ok(());
    }
    let last = existing.last().copied().or_else(|| child(parent, "Qty"));
    let mut tail = String::new();
    for (_, row) in pending {
        if let Some(anchor) = last {
            tail.push_str(whitespace(anchor));
        }
        tail.push_str(&entry(parent, row));
    }
    if let Some(anchor) = last {
        let at = anchor.range().end;
        changes.push((at..at, tail));
    } else if qty.is_some() {
        changes.push(at_end(parent, tail)?);
    } else {
        let block = wrap(item, "QtyDeterm", &tail);
        if let Some(catalogue) = child(item, "CtlgAssign") {
            let at = catalogue.range().start;
            changes.push((at..at, format!("{block}{}", whitespace(catalogue))));
        } else {
            changes.push(at_end(item, block)?);
        }
    }
    Ok(())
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
        let mut changes = Vec::new();
        header(self.source, root, data, &mut changes)?;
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
                insert(*item, additions, &mut changes)?;
            }
        }
        let mut result = apply(self.source, &changes)?;
        let totals = changed_totals(self.source, &result, rows)?;
        if !totals.is_empty() {
            for (id, total) in totals {
                if let Some(&item) = targets.get(id.as_str())
                    && let Some(qty) = child(item, "QtyDeterm").and_then(|node| child(node, "Qty"))
                {
                    replace(self.source, qty, &total.to_plain_string(), &mut changes)?;
                }
            }
            result = apply(self.source, &changes)?;
        }
        if let Some(error) = schema.validate(&result).into_iter().next() {
            return Err(error.into());
        }
        Ok(result)
    }
}
