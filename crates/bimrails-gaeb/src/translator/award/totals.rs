//! The totals `Translated<Award>` recalculates: the sections of a bid and
//! the bills of a contract, read with their adjustments and VAT rates. The
//! arithmetic is in `crate::award::totals` and `crate::pricing`.

use super::Document;
use crate::Phase;
use crate::bill::{
    entry,
    section::{self, category_parts},
};
use crate::{
    At, BillTotal, Diagnostic, ItemAmount,
    award::{
        read::position,
        totals::{Contract, Line, Section},
    },
    generated::central::{self, Element},
    locations::Source,
    model::walk,
    pricing::Adjustment,
};
use std::collections::HashSet;

fn identify<'a>(
    element: Element<'a>,
    ids: &mut HashSet<&'a str>,
    src: Source<'_>,
) -> Result<&'a str, Diagnostic> {
    let id = section::id(element)
        .ok_or_else(|| src.error(At::of(element.at()), "gaeb.missing", "missing ID"))?;
    if !ids.insert(id) {
        return Err(src.error(At::of(element.at()), "gaeb.duplicate", "duplicate ID"));
    }
    Ok(id)
}

fn one_adjustment(
    totals: Option<&central::Totals>,
    src: Source<'_>,
) -> Result<Option<Adjustment>, Diagnostic> {
    totals
        .map(|t| {
            section::adjustment(t).map_err(|()| {
                src.error(
                    At::of(t.at),
                    "gaeb.adjustment",
                    "tgTotals permits only one adjustment",
                )
            })
        })
        .transpose()
        .map(Option::flatten)
}

fn item_ids(category: &central::BoQCtgy) -> Vec<String> {
    let mut ids = Vec::new();
    walk("BoQCtgy", Element::BoQCtgy(category), &mut |trail| {
        if let Some((_, Element::Item(item))) = trail.last()
            && let Some(id) = &item.id
        {
            ids.push(id.clone());
        }
    });
    ids
}

fn contract<'a>(
    bill: &'a central::BoQ,
    ids: &mut HashSet<&'a str>,
    src: Source<'_>,
) -> Result<Contract<'a>, Diagnostic> {
    // The positions with their numbers, which depend on the categories above them.
    let mut positions = std::collections::HashMap::new();
    let mut failure = None;
    walk("BoQ", Element::BoQ(bill), &mut |trail| {
        if failure.is_none()
            && let Some(entry) = entry::Entry::of(trail)
        {
            match position(trail, entry, src) {
                Ok(p) => {
                    positions.insert(entry.at().start(), p);
                }
                Err(e) => failure = Some(e),
            }
        }
    });
    if let Some(e) = failure {
        return Err(e);
    }
    let id = identify(Element::BoQ(bill), ids, src)?;
    let mut pending = vec![(Element::BoQ(bill), id, None, None)];
    let mut sections = Vec::new();
    let mut omitted = HashSet::new();
    while let Some((node, section_id, parent, inherited)) = pending.pop() {
        let totals = section::totals(node);
        let vat = totals.and_then(|t| t.vat.clone()).or(inherited);
        let mut lines = vec![];
        let body = match node {
            Element::BoQ(b) => b.boq_body.as_deref(),
            Element::BoQCtgy(c) => c.boq_body.as_deref(),
            _ => None,
        };
        if let Some(body) = body {
            for group in section::categories(body) {
                if section::dropped(group) {
                    omitted.extend(item_ids(group));
                } else {
                    pending.push((
                        Element::BoQCtgy(group),
                        identify(Element::BoQCtgy(group), ids, src)?,
                        Some(sections.len()),
                        vat.clone(),
                    ));
                }
            }
            for member in body.itemlist.iter().flat_map(|l| &l.items) {
                let (element, entry_vat) = match member {
                    central::ItemlistMember::Item(x) => (Element::Item(x), x.vat.clone()),
                    central::ItemlistMember::MarkupItem(x) => (Element::MarkupItem(x), None),
                    _ => continue,
                };
                identify(element, ids, src)?;
                if let Some(position) = positions.remove(&element.at().start()) {
                    lines.push(Line {
                        position,
                        vat: entry_vat,
                    });
                }
            }
        }
        sections.push(Section {
            id: section_id.to_owned(),
            parent,
            vat,
            adjustment: one_adjustment(totals, src)?,
            lines,
        });
    }
    Ok(Contract {
        id: id.to_owned(),
        sections,
        omitted,
    })
}

// The categories of a bill from the last to the first, then the bill, each
// with its OZ parts and whether it is an unselected alternative.
fn sections<'a>(
    root: &'a central::GAEB,
    src: Source<'_>,
) -> Result<Vec<(Element<'a>, Vec<String>, bool)>, Diagnostic> {
    let bill = root
        .award
        .as_deref()
        .and_then(|a| a.boq.as_deref())
        .ok_or_else(|| src.error(At::of(root.at), "gaeb.missing", "missing Award/BoQ"))?;
    let mut out = Vec::new();
    let mut failure = None;
    walk("BoQ", Element::BoQ(bill), &mut |trail| {
        if let Some(&(_, element @ Element::BoQCtgy(_))) = trail.last() {
            match category_parts(trail, src) {
                Ok(parts) => out.push((element, parts, section::unselected(trail))),
                Err(e) => failure = failure.take().or(Some(e)),
            }
        }
    });
    if let Some(e) = failure {
        return Err(e);
    }
    out.reverse();
    out.push((Element::BoQ(bill), Vec::new(), false));
    Ok(out)
}

fn gaeb(doc: &Document) -> Result<&central::GAEB, Diagnostic> {
    doc.central()
        .and_then(central::Root::gaeb)
        .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))
}

impl crate::Translated<'_, crate::central::Award> {
    /// Recalculate an X84's net totals after discounts and lump sums.
    /// Returns the X83 bill ID first, then its active category IDs in document order.
    ///
    /// # Errors
    /// Requires a matching X83/X84 pair, unique IDs and unambiguous adjustments.
    pub fn bid_totals(&self, bid: &Document) -> Result<Vec<ItemAmount>, crate::Error> {
        let request = &self.source.bid_model(Phase::X83)?;
        let mut prices = crate::award::contract::price(request, &super::matching(request, bid)?);
        let (src, reply_src) = (self.source.source(), bid.source());
        let groups = sections(gaeb(self.source)?, src)?
            .into_iter()
            .zip(sections(gaeb(bid)?, reply_src)?);
        let mut ids = HashSet::new();
        let mut rows = vec![];
        // BVBS AVA 3.3 §§5.3–5.9. Only X84 adjustments enter the X83 hierarchy.
        for ((group, parts, dropped), (offer, _, _)) in groups {
            let id = identify(group, &mut ids, src)?;
            if dropped {
                continue;
            }
            let change = one_adjustment(section::totals(offer), reply_src)?;
            let net = prices
                .close(parts, true, change.as_ref())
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
    fn contracts<'a, T>(
        &'a self,
        evaluate: impl Fn(Contract<'a>) -> T,
    ) -> Result<Vec<T>, Diagnostic> {
        let profile = self.identified()?;
        if profile.phase != Phase::X86 {
            return Err(Diagnostic::unlocated(
                "gaeb.phase",
                "contract totals require X86",
            ));
        }
        let src = self.source();
        let mut ids = HashSet::new();
        gaeb(self)?
            .award
            .iter()
            .flat_map(|award| &award.boq)
            .map(|bill| contract(bill, &mut ids, src).map(&evaluate))
            .collect()
    }
}
