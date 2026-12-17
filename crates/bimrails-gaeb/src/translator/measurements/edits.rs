//! Inserts REB takeoff rows into X31 items in address order.

use crate::Phase;
use crate::{
    Diagnostic, Document, IssueData, SchemaValidator, generated::central as c,
    measurement::address, model::Origin, translator::issue::header,
};
use std::collections::BTreeMap;

// GAEB 3.4 §7.2.2 and REB-VB 23.003 (2009) §2.2.5 count characters, not UTF-8 bytes.
fn key(row: &str) -> Result<String, (&'static str, &'static str)> {
    if row.chars().count() != 80
        || !row.starts_with("           ")
        || row.contains(['\n', '\r', '\t'])
    {
        return Err((
            "measurement.row",
            "expected 80 characters starting with eleven spaces",
        ));
    }
    address(&row.chars().skip(69).take(6).collect::<String>())
        .ok_or(("measurement.address", "invalid REB address"))
}

// REB-VB 23.003 §2.2.5 permits additions out of order. Whole entries,
// including their catalogues, move into address order; a new row follows
// the entries with the same address.
fn insert(doc: &Document, item: &mut c::Item, additions: &[String]) -> Result<(), Diagnostic> {
    let fail = |at: Origin, (code, message): (&'static str, &'static str)| {
        doc.at(crate::At::of(at), code, message.into())
    };
    let mut pending = Vec::with_capacity(additions.len());
    for row in additions {
        let entry = c::QDetermItem {
            q_takeoff: Some(Box::new(c::QDetermItemQTakeoff {
                row: Some(row.clone()),
                ..c::QDetermItemQTakeoff::default()
            })),
            ..c::QDetermItem::default()
        };
        pending.push((key(row).map_err(|e| fail(item.at, e))?, entry));
    }
    let block = item.qty_determ.get_or_insert_default();
    let mut entries = Vec::with_capacity(block.q_determ_item.len().saturating_add(pending.len()));
    for entry in std::mem::take(&mut block.q_determ_item) {
        let row = entry
            .q_takeoff
            .as_ref()
            .and_then(|t| t.row.as_deref())
            .ok_or(("measurement.row", "missing QTakeoff/@Row"))
            .map_err(|e| fail(entry.at, e))?;
        entries.push((key(row).map_err(|e| fail(entry.at, e))?, entry));
    }
    entries.extend(pending);
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    block.q_determ_item = entries.into_iter().map(|(_, entry)| entry).collect();
    Ok(())
}

// Each position of the bill, in document order.
fn items(body: &mut c::BoQBody, f: &mut dyn FnMut(&mut c::Item)) {
    for member in &mut body.items {
        if let c::BoQBodyMember::BoQCtgy(group) = member
            && let Some(inner) = group.boq_body.as_deref_mut()
        {
            items(inner, f);
        }
    }
    for row in body.itemlist.iter_mut().flat_map(|l| &mut l.items) {
        if let c::ItemlistMember::Item(item) = row {
            f(item);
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
    for item in
        crate::Translated::<crate::central::QtyDetermination>::try_from(result)?.measurements()?
    {
        if let (Some(total), Some(stated)) = (item.total, item.stated)
            && stated.number() != &total
        {
            updates.insert(item.id, total.0);
        }
    }
    let edited = |id: &String| rows.get(id).is_some_and(|v| !v.is_empty());
    if updates.keys().any(|id| !edited(id)) {
        for item in crate::Translated::<crate::central::QtyDetermination>::try_from(source)?
            .measurements()?
        {
            if !edited(&item.id) && updates.get(&item.id) == item.total.as_ref().map(|n| &n.0) {
                updates.remove(&item.id);
            }
        }
    }
    Ok(updates)
}

fn for_items(model: &mut c::Root, f: &mut dyn FnMut(&mut c::Item)) {
    if let c::Root::GAEB(g) = model
        && let Some(body) = g
            .qty_determ
            .as_deref_mut()
            .and_then(|q| q.boq.as_deref_mut())
            .and_then(|b| b.boq_body.as_deref_mut())
    {
        items(body, f);
    }
}

impl crate::Translated<'_, crate::central::QtyDetermination> {
    fn rows(
        source: &Document,
        mut model: c::Root,
        rows: &BTreeMap<String, Vec<String>>,
    ) -> Result<c::Root, Diagnostic> {
        let root = crate::At::of(model.element().1.at());
        // The origin of each item ID, and of the second item with an ID in use.
        let mut targets: BTreeMap<String, Origin> = BTreeMap::new();
        let mut ambiguous = None;
        for_items(&mut model, &mut |item| {
            if let Some(id) = item.id.clone()
                && targets.insert(id, item.at).is_some()
            {
                ambiguous.get_or_insert(item.at);
            }
        });
        if let Some(at) = ambiguous {
            return Err(source.at(crate::At::of(at), "edit.id", "ambiguous X31 item ID".into()));
        }
        for id in rows.keys() {
            if !targets.contains_key(id) {
                return Err(source.at(root, "edit.id", "unknown X31 item ID".into()));
            }
        }
        let mut failure = None;
        for_items(&mut model, &mut |item| {
            if failure.is_some() {
                return;
            }
            if let Some(additions) = item.id.as_deref().and_then(|id| rows.get(id))
                && !additions.is_empty()
                && let Err(e) = insert(source, item, additions)
            {
                failure = Some(e);
            }
        });
        failure.map_or(Ok(model), Err)
    }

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
        if profile.phase != Phase::X31 {
            return Err(Diagnostic::unlocated("measurement.phase", "requires X31").into());
        }
        let mut model = self
            .source
            .central()
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?
            .clone();
        header(self.source, &mut model, data)?;
        let edited = Self::rows(self.source, model.clone(), rows)?;
        let mut result = self.source.rewrite(edited.clone())?;
        let totals = changed_totals(self.source, &result, rows)?;
        if !totals.is_empty() {
            let mut model = edited;
            for_items(&mut model, &mut |item| {
                if let Some(total) = item.id.as_deref().and_then(|id| totals.get(id))
                    && let Some(block) = item.qty_determ.as_deref_mut()
                    && block.qty.is_some()
                {
                    block.qty = crate::Decimal::parse(&total.to_plain_string());
                }
            });
            result = self.source.rewrite(model)?;
        }
        if let Some(error) = schema.validate(&result).into_iter().next() {
            return Err(error.into());
        }
        Ok(result)
    }
}
