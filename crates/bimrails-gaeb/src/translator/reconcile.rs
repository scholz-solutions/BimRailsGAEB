//! Reads priced bills and cost elements to match items across bills and cost documents.
//! Embedded X50 and X51 bills apply `AddItem` overrides from GAEB 3.3/3.4 Lib5x.

use super::{
    Node,
    costs::{Projection, normalized_key},
    error,
    fields::{child, position_number, required, text, token},
};
use crate::{
    Decimal, Diagnostic, Document, PositionNumber, Profile,
    cost::{self, Element, ElementalCosting, ProjectReference},
    reconcile::{Bill, CostElement, Project, accepts_total, full_number},
    rules::ItemFacts,
};
use std::collections::HashMap;

struct Attachments<'a> {
    ns: &'static str,
    family: Node<'a, 'a>,
}

impl<'a> Attachments<'a> {
    // GAEB 3.3/3.4 Lib5x tgBoQItemRef/AddItem: only the supplied elements
    // replace values on the referenced item. Multiple prices cannot share one OZ.
    fn overrides(&self) -> Result<HashMap<&'a str, Node<'a, 'a>>, Diagnostic> {
        let mut overrides = HashMap::new();
        let ns = self.ns;
        let Some(body) = child(self.family, "ECBody") else {
            return Ok(overrides);
        };
        for reference in body
            .descendants()
            .filter(|n| n.has_tag_name((ns, "BoQItemRef")))
        {
            let Some(extra) = child(reference, "AddItem") else {
                continue;
            };
            let id = reference.attribute("IDRef").map(token).ok_or_else(|| {
                error(
                    reference,
                    "bill.reference",
                    "missing item IDRef for AddItem",
                )
            })?;
            if overrides.insert(id, extra).is_some() {
                return Err(error(
                    extra,
                    "bill.ambiguous",
                    "multiple AddItem overrides for one position",
                ));
            }
        }
        Ok(overrides)
    }

    fn resolve(&self) -> Result<HashMap<usize, Node<'a, 'a>>, Diagnostic> {
        let mut overrides: HashMap<&str, Node<'_, '_>> = self.overrides()?;
        let mut resolved = HashMap::new();
        if overrides.is_empty() {
            return Ok(resolved);
        }
        let bills = self
            .family
            .children()
            .filter(|n| n.has_tag_name((self.ns, "BoQ")));
        for node in bills.flat_map(|bill| super::items(bill, self.ns)) {
            if let Some(extra) = node
                .attribute("ID")
                .and_then(|id| overrides.remove(token(id)))
            {
                resolved.insert(node.range().start, extra);
            }
        }
        if let Some(extra) = overrides.into_values().min_by_key(|n| n.range().start) {
            return Err(error(
                extra,
                "bill.reference",
                "AddItem does not reference an Item in this BoQ",
            ));
        }
        Ok(resolved)
    }
}

pub(super) fn additions<'a>(
    family: Node<'a, 'a>,
    ns: &'static str,
) -> Result<HashMap<usize, Node<'a, 'a>>, Diagnostic> {
    Attachments { ns, family }.resolve()
}

pub(super) fn priced<'a>(
    bill: Node<'a, 'a>,
    ns: &'static str,
    currency: Option<String>,
    additions: &HashMap<usize, Node<'a, 'a>>,
) -> Result<Bill, Diagnostic> {
    let name = child(bill, "BoQInfo").and_then(|info| key(info, "Name"));
    let mut items = Vec::new();
    for node in super::positions(bill, ns) {
        let number = position_number(node, ns)?;
        let extra = additions.get(&node.range().start).copied();
        let fields = node
            .children()
            .chain(extra.into_iter().flat_map(|n| n.children()));
        let facts = super::item_fields(fields, ns);
        // GAEB 3.2 §10.2, 3.3/3.4 §§4.5.4, 10.3.2. Lib5x tgMarkupItem
        // permits the discounted IT without the operands for recalculation.
        let total = if node.has_tag_name((ns, "MarkupItem")) && !facts.status.cancelled {
            super::award::confirmation::surcharge(node)
                .or_else(|| Decimal::parse(&text(node, "IT")?).map(|total| total.value().clone()))
        } else {
            crate::pricing::item_total(&facts).or_else(|| reported_total(node, extra, ns, &facts))
        };
        items.push((number, total, node.range().start));
    }
    Ok(Bill {
        name,
        currency,
        items,
    })
}

pub(super) fn elements(body: Node<'_, '_>, profile: Profile) -> Vec<Element> {
    let ns = profile.namespace;
    let mut items = vec![];
    for node in body
        .descendants()
        .filter(|n| n.has_tag_name((ns, "CostElement")))
    {
        if child(node, "CostElement").is_some()
            && ["Qty", "UP", "IT", "RefGroup"]
                .iter()
                .all(|field| child(node, field).is_none())
        {
            continue;
        }
        let decimal = |name| text(node, name).as_deref().and_then(Decimal::parse);
        let element = CostElement {
            quantity: decimal("Qty"),
            price: decimal("UP"),
            amount: decimal("IT"),
            markup: decimal("Markup"),
        };
        items.push(Element {
            offset: node.range().start,
            number: element_number(node, profile),
            references: references(node, ns),
            value: element,
        });
    }
    items
}

// X52 and Lib5x tgItem: UP is optional and IT already includes the discount.
fn reported_total(
    node: Node<'_, '_>,
    extra: Option<Node<'_, '_>>,
    ns: &str,
    item: &ItemFacts,
) -> Option<bigdecimal::BigDecimal> {
    if item.unit_price.is_none()
        && (child(node, "UP").is_some() || extra.and_then(|n| child(n, "UP")).is_some())
    {
        return None;
    }
    let updated = extra.and_then(|n| child(n, "IT"));
    let field = updated.or_else(|| child(node, "IT"))?;
    let base =
        (extra.is_some() && updated.is_none()).then(|| super::item_fields(node.children(), ns));
    if !accepts_total(item, base.as_ref()) {
        return None;
    }
    Some(Decimal::parse(&super::scalar(field)?)?.value().clone())
}

// Lib5x tgCostElement and tgProjectBoQItemRef use tgNormalizedString derivatives.
fn key(node: Node<'_, '_>, field: &str) -> Option<String> {
    text(node, field).map(|s| normalized_key(&s).into_owned())
}

fn element_number(node: Node<'_, '_>, profile: Profile) -> Option<PositionNumber> {
    if profile.phase.as_str().ends_with(".2") {
        return key(node, "EleNo").as_deref().and_then(full_number);
    }
    let item = node.attribute("ElePart").filter(|s| !s.trim().is_empty())?;
    let ns = profile.namespace;
    let mut categories: Vec<_> = node
        .ancestors()
        .skip(1)
        .filter(|n| n.has_tag_name((ns, "ECCtgy")) || n.has_tag_name((ns, "CostElement")))
        .filter_map(|n| {
            n.attribute("ElePart")
                .map(|s| normalized_key(s).into_owned())
        })
        .collect();
    categories.reverse();
    Some(PositionNumber {
        categories,
        item: normalized_key(item).into_owned(),
        index: None,
    })
}

fn references(node: Node<'_, '_>, ns: &str) -> Vec<ProjectReference> {
    node.children()
        .filter(|n| n.has_tag_name((ns, "RefGroup")))
        .flat_map(|group| group.children())
        .filter(|n| n.has_tag_name((ns, "ProjectBoQItemRef")))
        .map(|item| ProjectReference {
            offset: item.range().start,
            bill: key(item, "BoQName").unwrap_or_default(),
            number: key(item, "BoQItemRNo").unwrap_or_default(),
        })
        .collect()
}

enum Input<'a> {
    Bill(Bill),
    Catalog(&'a ElementalCosting),
}

fn locate(doc: &Document, cost::Fault(offset, code, message): cost::Fault) -> Diagnostic {
    doc.at(offset, code, message.into())
}

fn input<'a>(
    doc: &'a Document,
    profile: Profile,
    costs: Option<&'a Projection>,
    other: Option<&Projection>,
) -> Result<Input<'a>, Diagnostic> {
    if let Some(source) = costs {
        let model = &source.model;
        let attached = model
            .for_comparison(other.map(|other| &other.model))
            .map_err(|e| locate(doc, e))?;
        let Some(bill) = attached else {
            return Ok(Input::Catalog(model));
        };
        if let Some(issue) = source.price_errors.first() {
            return Err(issue.clone());
        }
        return bill
            .prices
            .clone()
            .map(Input::Bill)
            .ok_or_else(|| doc.at(model.offset, "bill.missing", "expected a BoQ".into()));
    }
    let xml = super::parse(doc)?;
    let family = required(xml.root_element(), profile.family.as_str())?;
    if profile.family != crate::Family::Award {
        return Err(error(
            family,
            "bill.family",
            "expected Award or ElementalCosting",
        ));
    }
    let ns = profile.namespace;
    let mut bills = family.children().filter(|n| n.has_tag_name((ns, "BoQ")));
    let bill = bills
        .next()
        .ok_or_else(|| error(family, "bill.missing", "expected a BoQ"))?;
    if let Some(extra) = bills.next() {
        return Err(error(extra, "bill.ambiguous", "expected a single BoQ"));
    }
    // GAEB 3.2 §4.6.17, 3.3–3.4 §4.6.18. PrjInfo/Cur is only informational.
    let currency = child(family, "AwardInfo").and_then(|i| text(i, "Cur"));
    priced(bill, ns, currency, &HashMap::new()).map(Input::Bill)
}

fn pair(first: &Document, second: &Document) -> Result<(Bill, Bill), Diagnostic> {
    let a = first.identified()?;
    let b = second.identified()?;
    let left = (a.family == crate::Family::ElementalCosting)
        .then(|| first.elemental_projection())
        .transpose()?;
    let right = (b.family == crate::Family::ElementalCosting)
        .then(|| second.elemental_projection())
        .transpose()?;
    let one = input(first, a, left, right)?;
    let two = input(second, b, right, left)?;
    match (one, two) {
        (Input::Bill(l), Input::Bill(r)) => Ok((l, r)),
        (Input::Catalog(model), Input::Bill(bill)) => {
            let costs = model
                .catalog(Some(&Project::new(&bill)))
                .map_err(|e| locate(first, e))?;
            Ok((costs, bill))
        }
        (Input::Bill(bill), Input::Catalog(model)) => {
            let costs = model
                .catalog(Some(&Project::new(&bill)))
                .map_err(|e| locate(second, e))?;
            Ok((bill, costs))
        }
        (Input::Catalog(l), Input::Catalog(r)) => Ok((
            l.catalog(None).map_err(|e| locate(first, e))?,
            r.catalog(None).map_err(|e| locate(second, e))?,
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
