use super::{
    Node,
    award::{child, position_number, required, text, token},
    costs::normalized_key,
    error,
};
use crate::{
    Decimal, Diagnostic, Document, PositionNumber, Profile,
    reconcile::{Bill, CostElement, Project, accepts_total, full_number},
    rules::ItemFacts,
};
use std::collections::HashMap;

struct Source<'a> {
    profile: Profile,
    family: Node<'a, 'a>,
    bill: Option<Node<'a, 'a>>,
    currency: Option<String>,
}

impl<'a> Source<'a> {
    fn read(root: Node<'a, 'a>, profile: Profile) -> Result<Self, Diagnostic> {
        let family = required(root, profile.family)?;
        let info = match profile.family {
            "Award" => "AwardInfo",
            "ElementalCosting" => "ECInfo",
            _ => {
                return Err(error(
                    family,
                    "bill.family",
                    "expected Award or ElementalCosting",
                ));
            }
        };
        // GAEB 3.2 §4.6.17, 3.3–3.4 §4.6.18. PrjInfo/Cur is only informational.
        let currency = child(family, info).and_then(|i| text(i, "Cur"));
        let mut bills = family
            .children()
            .filter(|n| n.has_tag_name((profile.namespace, "BoQ")));
        let bill = bills.next();
        if let Some(extra) = bills.next() {
            return Err(error(extra, "bill.ambiguous", "expected a single BoQ"));
        }
        if bill.is_none() && profile.family == "Award" {
            return Err(error(family, "bill.missing", "expected a BoQ"));
        }
        Ok(Self {
            profile,
            family,
            bill,
            currency,
        })
    }

    // GAEB 3.3/3.4 Lib5x tgBoQItemRef/AddItem: only the supplied elements
    // replace values on the referenced item. Multiple prices cannot share one OZ.
    fn overrides(&self) -> Result<HashMap<&'a str, Node<'a, 'a>>, Diagnostic> {
        let mut overrides = HashMap::new();
        let ns = self.profile.namespace;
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

    fn priced(self) -> Result<Bill, Diagnostic> {
        let bill = self
            .bill
            .ok_or_else(|| error(self.family, "bill.missing", "expected a BoQ"))?;
        let ns = self.profile.namespace;
        let name = child(bill, "BoQInfo").and_then(|info| key(info, "Name"));
        let mut items = vec![];
        let mut overrides = self.overrides()?;
        for node in super::positions(bill, ns) {
            let number = position_number(node, ns)?;
            let extra = node
                .attribute("ID")
                .filter(|_| node.has_tag_name((ns, "Item")))
                .and_then(|id| overrides.remove(token(id)));
            let fields = node
                .children()
                .chain(extra.into_iter().flat_map(|n| n.children()));
            let facts = super::item_fields(fields, ns);
            // GAEB 3.2 §10.2, 3.3/3.4 §§4.5.4, 10.3.2. Lib5x tgMarkupItem
            // permits the discounted IT without the operands for recalculation.
            let total = if node.has_tag_name((ns, "MarkupItem")) && !facts.status.cancelled {
                super::award::confirmation::surcharge(node).or_else(|| {
                    Decimal::parse(&text(node, "IT")?).map(|total| total.value().clone())
                })
            } else {
                crate::pricing::item_total(&facts)
                    .or_else(|| reported_total(node, extra, ns, &facts))
            };
            items.push((number, total, node.range().start));
        }
        if let Some(extra) = overrides.into_values().min_by_key(|n| n.range().start) {
            return Err(error(
                extra,
                "bill.reference",
                "AddItem does not reference an Item in this BoQ",
            ));
        }
        Ok(Bill {
            currency: self.currency,
            name,
            items,
        })
    }

    fn catalog(self, project: Option<&Project<'_>>) -> Result<Bill, Diagnostic> {
        let body = required(self.family, "ECBody")?;
        let ns = self.profile.namespace;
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
            let key = match project {
                Some(bill) => referenced(node, ns, bill)?,
                None => element_number(node, self.profile)?,
            };
            let decimal = |name| text(node, name).as_deref().and_then(Decimal::parse);
            let element = CostElement {
                quantity: decimal("Qty"),
                price: decimal("UP"),
                amount: decimal("IT"),
                markup: decimal("Markup"),
            };
            items.push((key, element.total(), node.range().start));
        }
        Ok(Bill {
            currency: self.currency,
            name: None,
            items,
        })
    }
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

fn element_number(node: Node<'_, '_>, profile: Profile) -> Result<PositionNumber, Diagnostic> {
    let missing = || error(node, "bill.number", "missing cost element identifier");
    if profile.phase.ends_with(".2") {
        return key(node, "EleNo")
            .as_deref()
            .and_then(full_number)
            .ok_or_else(missing);
    }
    let item = node
        .attribute("ElePart")
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(missing)?;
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
    Ok(PositionNumber {
        categories,
        item: normalized_key(item).into_owned(),
        index: None,
    })
}

fn referenced(
    node: Node<'_, '_>,
    ns: &str,
    bill: &Project<'_>,
) -> Result<PositionNumber, Diagnostic> {
    let mut refs = node
        .children()
        .filter(|n| n.has_tag_name((ns, "RefGroup")))
        .flat_map(|group| group.children())
        .filter(|n| n.has_tag_name((ns, "ProjectBoQItemRef")));
    let item = refs
        .next()
        .ok_or_else(|| error(node, "bill.reference", "missing project bill reference"))?;
    if let Some(extra) = refs.next() {
        return Err(error(
            extra,
            "bill.ambiguous",
            "multiple project references for one amount",
        ));
    }
    let name = key(item, "BoQName").unwrap_or_default();
    let number = key(item, "BoQItemRNo").unwrap_or_default();
    bill.resolve(&name, &number)
        .ok_or_else(|| error(item, "bill.reference", "invalid project bill reference"))
}

fn pair(left: Source<'_>, right: Source<'_>) -> Result<(Bill, Bill), Diagnostic> {
    if left.bill.is_some() && right.bill.is_some() {
        return Ok((left.priced()?, right.priced()?));
    }
    if left.profile.family == "Award" {
        let bill = left.priced()?;
        let costs = right.catalog(Some(&Project::new(&bill)))?;
        return Ok((bill, costs));
    }
    if right.profile.family == "Award" {
        let bill = right.priced()?;
        let costs = left.catalog(Some(&Project::new(&bill)))?;
        return Ok((costs, bill));
    }
    Ok((left.catalog(None)?, right.catalog(None)?))
}

impl Document {
    /// Match two bills by OZ or two native cost documents by full element identifier.
    /// Embedded X50/X51 bills apply at most one `AddItem` override per position.
    /// To compare native X51 elements with a bill, each needs one project reference.
    /// Unmatched right-hand rows follow the left document.
    ///
    /// # Errors
    /// Requires unique keys, unambiguous references and no conflicting currencies.
    pub fn reconcile_items(&self, other: &Self) -> Result<Vec<crate::Reconciliation>, Diagnostic> {
        use crate::reconcile::Fault;
        let a = self.identified()?;
        let b = other.identified()?;
        let first = super::parse(self)?;
        let second = super::parse(other)?;
        let (left, right) = pair(
            Source::read(first.root_element(), a)?,
            Source::read(second.root_element(), b)?,
        )?;
        left.reconcile(right).map_err(|issue| match issue {
            Fault::DuplicateLeft(at) => self.at(
                at,
                "bill.duplicate",
                "duplicate key in first document".into(),
            ),
            Fault::DuplicateRight(at) => other.at(
                at,
                "bill.duplicate",
                "duplicate key in second document".into(),
            ),
            Fault::Currency => other.at(0, "bill.currency", "different currencies".into()),
        })
    }
}
