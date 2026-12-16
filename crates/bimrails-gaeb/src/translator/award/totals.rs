//! Reads totals, adjustments and VAT rates of bill sections for net and gross recalculation.
//! The arithmetic lives in `crate::award::totals` and `crate::pricing`.

use super::{Document, Node, categories, child, error, position, required, scalar, unselected};
use crate::{
    BillTotal, Decimal, Diagnostic, ItemAmount,
    award::totals::{Contract, Line, Section},
    bill::{MarkupReference, Portion},
    pricing::Adjustment,
    rules::structure::{Observation, TaxBasis},
};
use std::collections::{HashMap, HashSet};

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

fn discount(totals: Node<'_, '_>) -> Option<(usize, Observation)> {
    let change = adjustment(totals).ok()??;
    if matches!(change, Adjustment::Lump(_)) {
        return None;
    }
    let base = number(totals, "Total").ok()??;
    let net = number(totals, "TotAfterDisc").ok()?;
    let at = child(totals, "TotAfterDisc")
        .unwrap_or(totals)
        .range()
        .start;
    Some((at, Observation::discount(&base, &change, net.as_ref())))
}

pub(in crate::translator) fn observe(
    bill: Node<'_, '_>,
    ns: &str,
    observations: &mut Vec<(usize, Observation)>,
) {
    let lot = super::has_lots(bill);
    let mut pending = vec![(bill, false)];
    while let Some((section, ordinary)) = pending.pop() {
        let header = child(section, "BoQInfo").unwrap_or(section);
        for node in header.children().filter(|n| n.has_tag_name((ns, "Totals"))) {
            observations.extend(discount(node));
            if ordinary {
                for tax in node
                    .children()
                    .filter(|n| n.has_tag_name((ns, "VAT")) || n.has_tag_name((ns, "TotalGross")))
                {
                    observations.push((tax.range().start, Observation::CategoryTax));
                }
            }
        }
        if let Some(body) = child(section, "BoQBody") {
            pending.extend(
                body.children()
                    .rev()
                    .filter(|n| n.has_tag_name((ns, "BoQCtgy")))
                    .map(|category| (category, section != bill || !lot)),
            );
        }
    }
}

pub(in crate::translator) fn references(
    node: Node<'_, '_>,
    ns: &str,
) -> Result<Vec<MarkupReference>, Diagnostic> {
    node.children()
        .filter(|n| n.has_tag_name((ns, "MarkupSubQty")))
        .map(|n| {
            let id = child(n, "RefItem")
                .and_then(|r| r.attribute("IDRef"))
                .ok_or_else(|| error(n, "gaeb.missing", "missing RefItem/@IDRef"))?;
            Ok(MarkupReference {
                id: id.to_owned(),
                portion: number(n, "SubQty")?.map(Portion::Quantity),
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

fn identify<'a>(node: Node<'a, '_>, ids: &mut HashSet<&'a str>) -> Result<&'a str, Diagnostic> {
    let id = node
        .attribute("ID")
        .ok_or_else(|| error(node, "gaeb.missing", "missing ID"))?;
    if !ids.insert(id) {
        return Err(error(node, "gaeb.duplicate", "duplicate ID"));
    }
    Ok(id)
}

fn totals<'a>(node: Node<'a, 'a>) -> Option<Node<'a, 'a>> {
    child(child(node, "BoQInfo").unwrap_or(node), "Totals")
}

fn vat_part(node: Node<'_, '_>) -> Option<crate::award::bid_amounts::Part> {
    Some(crate::award::bid_amounts::Part {
        rate: Decimal::parse(node.attribute("VATPcnt")?)?,
        net: number(node, "TotalNetPart").ok()??,
        net_at: child(node, "TotalNetPart")?.range().start,
        amount: number(node, "VATAmount").ok()??,
        at: child(node, "VATAmount")?.range().start,
    })
}

pub(super) fn bid_section(
    node: Node<'_, '_>,
    first: usize,
    parent: Option<usize>,
    inherited: Option<&Decimal>,
) -> crate::award::bid_amounts::Section {
    let header = totals(node);
    let ns = node.tag_name().namespace().unwrap_or_default();
    let value = |tag| {
        let field = child(header?, tag)?;
        Some((field.range().start, Decimal::parse(&scalar(field)?)?))
    };
    crate::award::bid_amounts::Section {
        id: node.attribute("ID").map(str::to_owned),
        offset: node.range().start,
        first,
        parent,
        active: !unselected(node),
        total: value("Total"),
        after: value("TotAfterDisc"),
        net: value("TotalNet"),
        vat: header
            .and_then(|t| number(t, "VAT").ok().flatten())
            .or_else(|| inherited.cloned()),
        tax: value("VATAmount"),
        gross: value("TotalGross"),
        parts: header
            .into_iter()
            .flat_map(|t| t.children())
            .filter(|n| n.has_tag_name((ns, "VATPart")))
            .map(vat_part)
            .collect(),
        adjustment: header.and_then(|t| adjustment(t).ok().flatten()),
    }
}

fn contract<'a>(
    bill: Node<'a, '_>,
    ns: &str,
    ids: &mut HashSet<&'a str>,
) -> Result<Contract, Diagnostic> {
    let id = identify(bill, ids)?;
    let mut pending = vec![(bill, id, None, None)];
    let mut sections = Vec::new();
    let mut omitted = HashSet::new();
    while let Some((node, section_id, parent, inherited)) = pending.pop() {
        let totals = totals(node);
        let vat = totals
            .map(|t| number(t, "VAT"))
            .transpose()?
            .flatten()
            .or(inherited);
        let mut lines = vec![];
        if let Some(body) = child(node, "BoQBody") {
            for group in body.children().filter(|n| n.has_tag_name((ns, "BoQCtgy"))) {
                if unselected(group) {
                    omitted.extend(super::omitted_item_ids(group));
                } else {
                    pending.push((
                        group,
                        identify(group, ids)?,
                        Some(sections.len()),
                        vat.clone(),
                    ));
                }
            }
            if let Some(list) = child(body, "Itemlist") {
                for n in list
                    .children()
                    .filter(|n| n.has_tag_name((ns, "Item")) || n.has_tag_name((ns, "MarkupItem")))
                {
                    identify(n, ids)?;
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

fn sections<'a>(root: Node<'a, 'a>) -> Result<impl Iterator<Item = Node<'a, 'a>>, Diagnostic> {
    let bill = required(required(root, "Award")?, "BoQ")?;
    let ns = bill.tag_name().namespace().unwrap_or_default();
    Ok(bill
        .descendants()
        .rev()
        .filter(move |n| n.has_tag_name((ns, "BoQCtgy")))
        .chain([bill]))
}

impl crate::Translated<'_, crate::Award> {
    /// Recalculate an X84's net totals after discounts and lump sums.
    /// Returns the X83 bill ID first, then its active category IDs in document order.
    ///
    /// # Errors
    /// Requires a matching X83/X84 pair, unique IDs and unambiguous adjustments.
    pub fn bid_totals(&self, bid: &Document) -> Result<Vec<ItemAmount>, crate::Error> {
        let request = self.source.bid_model("83")?;
        let mut prices =
            crate::award::contract::price(request, super::matching(self.source, request, bid)?);
        let source = super::super::parse(self.source)?;
        let reply = super::super::parse(bid)?;
        let groups = sections(source.root_element())?.zip(sections(reply.root_element())?);
        let ns = self.source.identified()?.namespace;
        let mut ids = HashSet::new();
        let mut rows = vec![];
        // BVBS AVA 3.3 §§5.3–5.9. Only X84 adjustments enter the X83 hierarchy.
        for (group, offer) in groups {
            let id = identify(group, &mut ids)?;
            if unselected(group) {
                continue;
            }
            let change = totals(offer).map(adjustment).transpose()?.flatten();
            let net = prices
                .close(categories(group, ns)?, true, change.as_ref())
                .map(|(_, net)| net);
            rows.push(ItemAmount {
                id: id.into(),
                total: net.map(crate::Number),
            });
        }
        rows.reverse();
        Ok(rows)
    }

    /// Recalculate X86 net and gross values for each bill in document order.
    ///
    /// # Errors
    /// Requires an identifiable X86 with unambiguous amounts and identifiers.
    pub fn bill_totals(&self) -> Result<Vec<BillTotal>, crate::Error> {
        self.source.contracts(Contract::total).map_err(Into::into)
    }

    /// Recalculate X86 net amounts for selected items, surcharges and sections.
    /// Each section follows its contents and includes its own adjustments.
    /// Unselected alternatives and cancelled entries have no row.
    ///
    /// # Errors
    /// Requires an identifiable X86 with unambiguous amounts and identifiers.
    pub fn contract_amounts(&self) -> Result<Vec<ItemAmount>, crate::Error> {
        Ok(self
            .source
            .contracts(Contract::amounts)?
            .into_iter()
            .flatten()
            .collect())
    }
}

impl Document {
    fn contracts<T>(&self, evaluate: impl Fn(Contract) -> T) -> Result<Vec<T>, Diagnostic> {
        let profile = self.identified()?;
        if profile.phase != "86" {
            return Err(Diagnostic::unlocated(
                "gaeb.phase",
                "contract totals require X86",
            ));
        }
        let ns = profile.namespace;
        let xml = super::super::parse(self)?;
        let mut ids = HashSet::new();
        xml.root_element()
            .children()
            .filter(|n| n.has_tag_name((ns, "Award")))
            .flat_map(|award| award.children().filter(|n| n.has_tag_name((ns, "BoQ"))))
            .map(|bill| contract(bill, ns, &mut ids).map(&evaluate))
            .collect()
    }
}

fn rate(item: Node<'_, '_>, ns: &str) -> Option<Decimal> {
    if let Some(rate) = number(item, "VAT").ok()? {
        return Some(rate);
    }
    item.ancestors()
        .filter(|n| n.has_tag_name((ns, "BoQCtgy")) || n.has_tag_name((ns, "BoQ")))
        .filter_map(totals)
        .find_map(|t| number(t, "VAT").ok().flatten())
}

pub(in crate::translator) fn surcharge_rates(
    bill: Node<'_, '_>,
    ns: &'static str,
    out: &mut Vec<(usize, Observation)>,
) {
    // ListInSubQty references may cross category boundaries.
    let rates: HashMap<_, _> = crate::translator::items(bill, ns)
        .filter_map(|item| Some((super::token(item.attribute("ID")?), rate(item, ns)?)))
        .collect();
    if rates.len() < 2 {
        return;
    }
    for list in bill
        .descendants()
        .filter(|n| n.has_tag_name((ns, "Itemlist")))
    {
        let mut basis = TaxBasis::default();
        for node in list.children() {
            if node.has_tag_name((ns, "Item")) {
                let vat = node
                    .attribute("ID")
                    .and_then(|id| rates.get(super::token(id)));
                basis.item(vat, super::text(node, "MarkupIt").as_deref() == Some("Yes"));
            } else if node.has_tag_name((ns, "MarkupItem")) {
                let listed = node
                    .children()
                    .filter(|n| n.has_tag_name((ns, "MarkupSubQty")))
                    .filter_map(|n| child(n, "RefItem")?.attribute("IDRef"))
                    .filter_map(|id| rates.get(super::token(id)));
                if basis.mixed(&super::markup(node), listed) {
                    out.push((node.range().start, Observation::MixedVat));
                }
            }
        }
    }
}
