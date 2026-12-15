use super::{Document, Node, alternative, child, error, position, scalar, text};
use crate::{
    BillTotal, Decimal, Diagnostic, ItemAmount,
    award::totals::{Adjustment, Contract, Line, Reference, Section},
};

pub(in crate::translator) fn number(
    parent: Node<'_, '_>,
    name: &str,
) -> Result<Option<Decimal>, Diagnostic> {
    child(parent, name)
        .map(|field| {
            scalar(field)
                .as_deref()
                .and_then(Decimal::parse)
                .ok_or_else(|| error(field, "gaeb.decimal", name))
        })
        .transpose()
}

pub(in crate::translator) fn adjustment(
    totals: Node<'_, '_>,
) -> Result<Option<Adjustment>, Diagnostic> {
    match (
        number(totals, "DiscountPcnt")?,
        number(totals, "DiscountAmt")?,
        number(totals, "TotalLSUM")?,
    ) {
        (None, None, None) => Ok(None),
        (Some(p), None, None) => Ok(Some(Adjustment::Percent(p))),
        (None, Some(a), None) => Ok(Some(Adjustment::Amount(a))),
        (None, None, Some(lump)) => Ok(Some(Adjustment::Lump(lump))),
        _ => Err(error(
            totals,
            "gaeb.adjustment",
            "tgTotals permits only one adjustment",
        )),
    }
}

pub(super) fn references(node: Node<'_, '_>, ns: &str) -> Result<Vec<Reference>, Diagnostic> {
    node.children()
        .filter(|n| n.has_tag_name((ns, "MarkupSubQty")))
        .map(|n| {
            let id = child(n, "RefItem")
                .and_then(|r| r.attribute("IDRef"))
                .ok_or_else(|| error(n, "gaeb.missing", "missing RefItem/@IDRef"))?;
            Ok(Reference {
                id: id.to_owned(),
                quantity: number(n, "SubQty")?,
            })
        })
        .collect()
}

fn line(node: Node<'_, '_>, ns: &str) -> Result<Line, Diagnostic> {
    Ok(Line {
        position: position(node, ns)?,
        vat: number(node, "VAT")?,
    })
}

fn contract<'a>(
    bill: Node<'a, '_>,
    ns: &str,
    ids: &mut std::collections::HashSet<&'a str>,
) -> Result<Contract, Diagnostic> {
    let mut identify = |node: Node<'a, '_>| {
        let id = node
            .attribute("ID")
            .ok_or_else(|| error(node, "gaeb.missing", "missing ID"))?;
        if !ids.insert(id) {
            return Err(error(node, "gaeb.duplicate", "duplicate ID"));
        }
        Ok(id)
    };
    let id = identify(bill)?;
    let mut pending = vec![(bill, id, None, None)];
    let mut sections = Vec::new();
    let mut omitted = std::collections::HashSet::new();
    while let Some((node, section_id, parent, inherited)) = pending.pop() {
        let totals = if parent.is_none() {
            child(node, "BoQInfo").and_then(|n| child(n, "Totals"))
        } else {
            child(node, "Totals")
        };
        let vat = totals
            .map(|t| number(t, "VAT"))
            .transpose()?
            .flatten()
            .or(inherited);
        let mut lines = vec![];
        if let Some(body) = child(node, "BoQBody") {
            for group in body.children().filter(|n| n.has_tag_name((ns, "BoQCtgy"))) {
                // GAEB 3.1 §2.7.5.3, 3.2–3.4 §4.5.3 and tgBoQCtgy/NotApplBoQ.
                if !alternative(group, "ALNBSerNo")
                    && text(group, "NotApplBoQ").as_deref() != Some("Yes")
                {
                    pending.push((group, identify(group)?, Some(sections.len()), vat.clone()));
                } else {
                    omitted.extend(super::omitted_item_ids(group));
                }
            }
            if let Some(list) = child(body, "Itemlist") {
                for n in list
                    .children()
                    .filter(|n| n.has_tag_name((ns, "Item")) || n.has_tag_name((ns, "MarkupItem")))
                {
                    identify(n)?;
                    lines.push(line(n, ns)?);
                }
            }
        }
        sections.push(Section {
            id: section_id.to_owned(),
            parent,
            vat,
            adjustment: totals.map(adjustment).transpose()?.flatten(),
            lines,
        });
    }
    Ok(Contract {
        id: id.to_owned(),
        sections,
        omitted,
    })
}

impl Document {
    /// Recalculate X86 net and gross values for each bill in document order.
    ///
    /// # Errors
    /// Requires an identifiable X86 with unambiguous amounts and identifiers.
    pub fn bill_totals(&self) -> Result<Vec<BillTotal>, Diagnostic> {
        self.contracts(Contract::total)
    }

    /// Recalculate X86 net amounts for selected items, surcharges and sections.
    /// Each section follows its contents and includes its own adjustments.
    /// Unselected alternatives and cancelled entries have no row.
    ///
    /// # Errors
    /// Requires an identifiable X86 with unambiguous amounts and identifiers.
    pub fn contract_amounts(&self) -> Result<Vec<ItemAmount>, Diagnostic> {
        Ok(self
            .contracts(Contract::amounts)?
            .into_iter()
            .flatten()
            .collect())
    }

    fn contracts<T>(&self, evaluate: impl Fn(Contract) -> T) -> Result<Vec<T>, Diagnostic> {
        let profile = self.identified()?;
        if profile.phase != "86" {
            return Err(self.at(0, "gaeb.phase", "contract totals require X86".into()));
        }
        let ns = profile.namespace;
        let xml = super::super::parse(self.as_bytes())?;
        let mut ids = std::collections::HashSet::new();
        xml.root_element()
            .children()
            .filter(|n| n.has_tag_name((ns, "Award")))
            .flat_map(|award| award.children().filter(|n| n.has_tag_name((ns, "BoQ"))))
            .map(|bill| contract(bill, ns, &mut ids).map(&evaluate))
            .collect()
    }
}
