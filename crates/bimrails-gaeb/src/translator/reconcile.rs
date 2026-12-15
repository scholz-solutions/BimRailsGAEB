use super::{
    Node,
    award::{child, position_number, required, text},
    error,
};
use crate::{
    Decimal, Diagnostic, Document, PositionNumber, Profile,
    reconcile::{Bill, CostElement, Project, full_number},
};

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

    fn priced(self) -> Result<Bill, Diagnostic> {
        let bill = self
            .bill
            .ok_or_else(|| error(self.family, "bill.missing", "expected a BoQ"))?;
        let ns = self.profile.namespace;
        let name = child(bill, "BoQInfo").and_then(|info| text(info, "Name"));
        let mut items = vec![];
        for node in super::positions(bill, ns) {
            let number = position_number(node, ns)?;
            let facts = super::item_facts(node, ns);
            // GAEB 3.2 §10.2, 3.3/3.4 §§4.5.4, 10.3.2. Lib5x tgMarkupItem
            // permits the discounted IT without the operands for recalculation.
            let total = if node.has_tag_name((ns, "MarkupItem")) && !facts.status.cancelled {
                super::award::confirmation::surcharge(node).or_else(|| {
                    Decimal::parse(&text(node, "IT")?).map(|total| total.value().clone())
                })
            } else {
                crate::pricing::item_total(&facts)
            };
            items.push((number, total, node.range().start));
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

fn element_number(node: Node<'_, '_>, profile: Profile) -> Result<PositionNumber, Diagnostic> {
    let missing = || error(node, "bill.number", "missing cost element identifier");
    if profile.phase.ends_with(".2") {
        return text(node, "EleNo")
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
        .filter_map(|n| n.attribute("ElePart").map(str::to_owned))
        .collect();
    categories.reverse();
    Ok(PositionNumber {
        categories,
        item: item.into(),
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
    let name = text(item, "BoQName").unwrap_or_default();
    let number = text(item, "BoQItemRNo").unwrap_or_default();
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
