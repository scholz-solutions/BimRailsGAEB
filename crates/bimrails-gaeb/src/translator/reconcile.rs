//! Reads priced bills and cost elements to match items across bills and cost documents.
//! Embedded X50 and X51 bills apply `AddItem` overrides from GAEB 3.3/3.4 Lib5x.

use super::{Source, award::confirmation::surcharge, invoice::family};
use crate::Phase;
use crate::bill::entry::{self, Entry, position_number, token};
use crate::{
    At, Diagnostic, Document, PositionNumber, Profile,
    cost::normalized_key,
    generated::central::{self, Element as Node, RefGroupMember},
    model::{Trail, walk},
    pricing::PriceTerms,
    reconcile::{Bill, Project, accepts_total, amended, element_total, full_number},
};
use std::collections::HashMap;

// GAEB 3.3/3.4 Lib5x tgBoQItemRef/AddItem: only the supplied elements
// replace values on the referenced item. Multiple prices cannot share one OZ.
fn overrides<'a>(
    family: &'a central::ElementalCosting,
    src: Source<'_>,
) -> Result<HashMap<&'a str, &'a central::Item>, Diagnostic> {
    let mut references = Vec::new();
    if let Some(body) = family.ec_body.as_deref() {
        walk("ECBody", Node::ECBody(body), &mut |trail| {
            if let Some(&(_, Node::BoQItemRef(reference))) = trail.last()
                && let Some(extra) = reference.add_item.as_deref()
            {
                references.push((reference, extra));
            }
        });
    }
    let mut overrides = HashMap::new();
    for (reference, extra) in references {
        let id = reference.id_ref.as_deref().map(token).ok_or_else(|| {
            src.error(
                At::of(reference.at),
                "bill.reference",
                "missing item IDRef for AddItem",
            )
        })?;
        if overrides.insert(id, extra).is_some() {
            return Err(src.error(
                At::of(extra.at),
                "bill.ambiguous",
                "multiple AddItem overrides for one position",
            ));
        }
    }
    Ok(overrides)
}

/// The `AddItem` overrides of an elemental costing, by the start of the item they change.
pub(super) fn additions<'a>(
    family: &'a central::ElementalCosting,
    src: Source<'_>,
) -> Result<HashMap<usize, &'a central::Item>, Diagnostic> {
    let mut overrides = overrides(family, src)?;
    let mut resolved = HashMap::new();
    if overrides.is_empty() {
        return Ok(resolved);
    }
    for bill in &family.boq {
        for (_, entry) in entry::entries("BoQ", Node::BoQ(bill)) {
            if let Some(item) = entry.item()
                && let Some(extra) = item
                    .id
                    .as_deref()
                    .and_then(|id| overrides.remove(token(id)))
            {
                resolved.insert(item.at.start(), extra);
            }
        }
    }
    if let Some(extra) = overrides.into_values().min_by_key(|n| n.at.start()) {
        return Err(src.error(
            At::of(extra.at),
            "bill.reference",
            "AddItem does not reference an Item in this BoQ",
        ));
    }
    Ok(resolved)
}

pub(super) fn priced(
    bill: &central::BoQ,
    currency: Option<String>,
    additions: &HashMap<usize, &central::Item>,
    src: Source<'_>,
) -> Result<Bill, Diagnostic> {
    let name = bill
        .boq_info
        .as_deref()
        .and_then(|info| info.name.as_deref())
        .map(|s| normalized_key(s).into_owned());
    let mut items = Vec::new();
    for (trail, entry) in entry::entries("BoQ", Node::BoQ(bill)) {
        let number = position_number(&trail, entry, src)?;
        let extra = entry
            .item()
            .and_then(|item| additions.get(&item.at.start()).copied());
        let terms = match (entry, extra) {
            (Entry::Item(item), Some(extra)) => amended(item, extra),
            _ => entry.terms(),
        };
        // GAEB 3.2 §10.2, 3.3/3.4 §§4.5.4, 10.3.2. Lib5x tgMarkupItem
        // permits the discounted IT without the operands for recalculation.
        let total = match entry {
            Entry::Markup(item) if !terms.cancelled => {
                surcharge(item).or_else(|| item.it.as_ref().map(|total| total.value().clone()))
            }
            _ => terms
                .item_total()
                .or_else(|| reported_total(entry, extra, &terms)),
        };
        items.push((number, total, entry.at().start()));
    }
    Ok(Bill {
        name,
        currency,
        items,
    })
}

// The cost elements that carry an amount or a reference, with their trails.
fn elements(body: &central::ECBody) -> Vec<(Vec<(&'static str, Node<'_>)>, &central::CostElement)> {
    let mut items = vec![];
    walk("ECBody", Node::ECBody(body), &mut |trail| {
        let Some(&(_, Node::CostElement(node))) = trail.last() else {
            return;
        };
        if !node.cost_element.is_empty()
            && node.qty.is_none()
            && node.up.is_none()
            && node.it.is_none()
            && node.ref_group.is_empty()
        {
            return;
        }
        items.push((trail.to_vec(), node));
    });
    items
}

// GAEB 3.3/3.4 §§10.1–2 and Lib5x tgProjectBoQItemRef.
fn referenced(
    node: &central::CostElement,
    project: &Project<'_>,
    src: Source<'_>,
) -> Result<PositionNumber, Diagnostic> {
    let references: Vec<_> = node
        .ref_group
        .iter()
        .flat_map(|group| &group.items)
        .filter_map(|member| match member {
            RefGroupMember::ProjectBoQItemRef(item) => Some(item),
            _ => None,
        })
        .collect();
    match references.as_slice() {
        [] => Err(src.error(
            At::of(node.at),
            "bill.reference",
            "missing project bill reference",
        )),
        [item] => {
            let bill = key(item.boq_name.as_ref()).unwrap_or_default();
            let number = key(item.boq_item_r_no.as_ref()).unwrap_or_default();
            project.resolve(&bill, &number).ok_or_else(|| {
                src.error(
                    At::of(item.at),
                    "bill.reference",
                    "invalid project bill reference",
                )
            })
        }
        [_, extra, ..] => Err(src.error(
            At::of(extra.at),
            "bill.ambiguous",
            "multiple project references for one amount",
        )),
    }
}

// GAEB 3.3/3.4 §§10.1–2. Native comparisons use element numbers independently
// of project references; only comparison with an external bill resolves them.
fn catalog(
    family: &central::ElementalCosting,
    profile: Profile,
    project: Option<&Project<'_>>,
    src: Source<'_>,
) -> Result<Bill, Diagnostic> {
    let body = family
        .ec_body
        .as_deref()
        .ok_or_else(|| src.error(At::of(family.at), "gaeb.missing", "missing ECBody"))?;
    let mut items = Vec::new();
    for (trail, node) in elements(body) {
        let number = match project {
            Some(bill) => referenced(node, bill, src)?,
            None => element_number(node, &trail, profile).ok_or_else(|| {
                src.error(
                    At::of(node.at),
                    "bill.number",
                    "missing cost element identifier",
                )
            })?,
        };
        items.push((number, element_total(node), node.at.start()));
    }
    Ok(Bill {
        currency: family.ec_info.as_ref().and_then(|i| i.cur.clone()),
        name: None,
        items,
    })
}

// X52 and Lib5x tgItem: UP is optional and IT already includes the discount.
fn reported_total(
    entry: Entry<'_>,
    extra: Option<&central::Item>,
    item: &PriceTerms<'_>,
) -> Option<bigdecimal::BigDecimal> {
    let stated = match entry {
        Entry::Item(x) => x.it.as_ref(),
        Entry::Markup(x) => x.it.as_ref(),
    };
    let updated = extra.and_then(|n| n.it.as_ref());
    let field = updated.or(stated)?;
    let base = (extra.is_some() && updated.is_none()).then(|| entry.terms());
    if !accepts_total(item, base.as_ref()) {
        return None;
    }
    Some(field.value().clone())
}

// Lib5x tgCostElement and tgProjectBoQItemRef use tgNormalizedString derivatives.
fn key(value: Option<&String>) -> Option<String> {
    value.map(|s| normalized_key(s).into_owned())
}

fn element_number(
    node: &central::CostElement,
    trail: &Trail<'_>,
    profile: Profile,
) -> Option<PositionNumber> {
    if matches!(profile.phase, Phase::X50_2 | Phase::X51_2) {
        return key(node.ele_no.as_ref()).as_deref().and_then(full_number);
    }
    let item = node.ele_part.as_deref().filter(|s| !s.trim().is_empty())?;
    let ancestors = trail.split_last().map_or(&[][..], |(_, rest)| rest);
    let categories = ancestors
        .iter()
        .filter_map(|(_, e)| match e {
            Node::ECCtgy(x) => x.ele_part.as_ref(),
            Node::CostElement(x) => x.ele_part.as_ref(),
            _ => None,
        })
        .map(|s| normalized_key(s).into_owned())
        .collect();
    Some(PositionNumber {
        categories,
        item: normalized_key(item).into_owned(),
        index: None,
    })
}

enum Input<'a> {
    Bill(Bill),
    Catalog(&'a central::ElementalCosting),
}

fn costing(doc: &Document, profile: Profile) -> Option<&central::ElementalCosting> {
    if profile.family != crate::Family::ElementalCosting {
        return None;
    }
    match family(doc.central()?, "ElementalCosting")? {
        Node::ElementalCosting(x) => Some(x),
        _ => None,
    }
}

fn input<'a>(
    doc: &'a Document,
    profile: Profile,
    other: Option<&central::ElementalCosting>,
) -> Result<Input<'a>, Diagnostic> {
    let src = doc.source();
    if let Some(costs) = costing(doc, profile) {
        // Lib5x tgElementalCosting/BoQ: a comparison takes a single bill.
        if let Some(extra) = costs.boq.get(1) {
            return Err(src.error(At::of(extra.at), "bill.ambiguous", "expected a single BoQ"));
        }
        let bill = costs
            .boq
            .first()
            .filter(|_| other.is_none_or(|o| !o.boq.is_empty()));
        let Some(bill) = bill else {
            return Ok(Input::Catalog(costs));
        };
        let currency = costs.ec_info.as_ref().and_then(|i| i.cur.clone());
        return priced(bill, currency, &additions(costs, src)?, src).map(Input::Bill);
    }
    let root = doc
        .central()
        .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?;
    let missing = || {
        let (_, top) = root.element();
        src.error(
            At::of(top.at()),
            "gaeb.missing",
            &format!("missing {}", profile.family.as_str()),
        )
    };
    let group = family(root, profile.family.as_str()).ok_or_else(missing)?;
    let Node::Award(award) = group else {
        return Err(src.error(
            At::of(group.at()),
            "bill.family",
            "expected Award or ElementalCosting",
        ));
    };
    let bill = award
        .boq
        .as_deref()
        .ok_or_else(|| src.error(At::of(award.at), "bill.missing", "expected a BoQ"))?;
    // GAEB 3.2 §4.6.17, 3.3–3.4 §4.6.18. PrjInfo/Cur is only informational.
    let currency = award.award_info.as_ref().and_then(|i| i.cur.clone());
    priced(bill, currency, &HashMap::new(), src).map(Input::Bill)
}

fn pair(first: &Document, second: &Document) -> Result<(Bill, Bill), Diagnostic> {
    let a = first.identified()?;
    let b = second.identified()?;
    let one = input(first, a, costing(second, b))?;
    let two = input(second, b, costing(first, a))?;
    match (one, two) {
        (Input::Bill(l), Input::Bill(r)) => Ok((l, r)),
        (Input::Catalog(model), Input::Bill(bill)) => {
            let costs = catalog(model, a, Some(&Project::new(&bill)), first.source())?;
            Ok((costs, bill))
        }
        (Input::Bill(bill), Input::Catalog(model)) => {
            let costs = catalog(model, b, Some(&Project::new(&bill)), second.source())?;
            Ok((bill, costs))
        }
        (Input::Catalog(l), Input::Catalog(r)) => Ok((
            catalog(l, a, None, first.source())?,
            catalog(r, b, None, second.source())?,
        )),
    }
}

impl<T: crate::CostSource> crate::Translated<'_, T> {
    /// Match two bills by OZ or two native cost documents by full element identifier.
    /// Embedded X50/X51 bills apply at most one `AddItem` override per position.
    /// To compare native X51 elements with a bill, each needs one project reference.
    /// Unmatched right-hand rows follow the left document.
    ///
    /// # Errors
    /// Requires unique keys, unambiguous references and no conflicting currencies.
    pub fn reconcile_items(
        &self,
        other: &Document,
    ) -> Result<Vec<crate::Reconciliation>, crate::Error> {
        use crate::reconcile::Fault;
        let (left, right) = pair(self.source, other)?;
        left.reconcile(right)
            .map_err(|issue| match issue {
                Fault::DuplicateLeft(at) => self.source.at(
                    at,
                    "bill.duplicate",
                    "duplicate key in first document".into(),
                ),
                Fault::DuplicateRight(at) => other.at(
                    at,
                    "bill.duplicate",
                    "duplicate key in second document".into(),
                ),
                Fault::Currency => Diagnostic::unlocated("bill.currency", "different currencies"),
            })
            .map_err(Into::into)
    }
}
