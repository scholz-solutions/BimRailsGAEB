//! XML boundary for cost types, cost approaches and elemental costings in X50, X51, X52 and X80.
//! It also checks an X52 calculation against the bill it prices.

use super::{
    Node, error,
    fields::{child, position_number, required, text},
    parse, positions, scalar,
    text::label,
};
use crate::{
    CostApproach, Decimal, Diagnostic, Document, Profile,
    cost::{BillId, ElementalCosting, EmbeddedBill},
    rules::costs::{Bill, Catalog, Definition, Line, Observation, PHASES},
};
use std::{borrow::Cow, collections::HashMap};

// GAEB Lib tgCostType/@Key and tgCostApproach/@Key use xs:normalizedString.
pub(super) fn cost_key<'a>(node: Node<'a, '_>) -> Option<Cow<'a, str>> {
    node.attribute("Key").map(normalized_key)
}

// XSD 1.0 §3.3.1 replaces whitespace left by character references without collapsing it.
pub(super) fn normalized_key(key: &str) -> Cow<'_, str> {
    let whitespace = ['\t', '\r', '\n'];
    if key.contains(whitespace) {
        Cow::Owned(key.replace(whitespace, " "))
    } else {
        Cow::Borrowed(key)
    }
}

fn has_text(node: Node<'_, '_>, name: &str, ns: &str) -> bool {
    node.children()
        .filter(|n| n.has_tag_name((ns, name)))
        .flat_map(|n| n.descendants())
        .any(|n| n.is_text() && n.text().is_some_and(|t| !t.trim().is_empty()))
}

fn bills<'a>(root: Node<'a, 'a>, profile: Profile) -> impl Iterator<Item = Node<'a, 'a>> {
    let ns = profile.namespace;
    root.children()
        .filter(move |n| n.has_tag_name((ns, profile.family.as_str())))
        .flat_map(|family| family.children())
        .filter(move |n| n.has_tag_name((ns, "BoQ")))
}

fn definitions<'a>(bill: Node<'a, 'a>, ns: &'static str) -> impl Iterator<Item = Node<'a, 'a>> {
    bill.children()
        .filter(move |n| n.has_tag_name((ns, "BoQInfo")))
        .flat_map(|info| info.children())
        .filter(move |n| n.has_tag_name((ns, "CostType")))
}

pub(super) fn observe(root: Node<'_, '_>, profile: Profile) -> Vec<(usize, Observation)> {
    let mut observations = Vec::new();
    if !PHASES.contains(&profile.phase.as_str()) {
        return observations;
    }
    let ns = profile.namespace;
    for bill in bills(root, profile) {
        let mut types = Catalog::default();
        for kind in definitions(bill, ns) {
            let fields = Definition {
                description: has_text(kind, "CostDescription", ns),
                unit: has_text(kind, "CostTypeUnit", ns),
                markup: kind.children().any(|n| n.has_tag_name((ns, "Markup"))),
            };
            observations.push((kind.range().start, types.define(cost_key(kind), fields)));
        }
        for item in super::items(bill, ns) {
            for n in item
                .children()
                .filter(|n| n.has_tag_name((ns, "CostApproach")))
            {
                observations.push((n.range().start, types.reference(cost_key(n).as_deref())));
            }
        }
    }
    observations
}

fn calculation_bill<'a>(root: Node<'a, 'a>, profile: Profile) -> Result<Bill<'a>, Diagnostic> {
    let ns = profile.namespace;
    let family = required(root, profile.family.as_str())?;
    let info = match profile.family {
        crate::Family::Award => "AwardInfo",
        crate::Family::ElementalCosting => "ECInfo",
        _ => return Err(error(family, "gaeb.phase", "expected a bill of quantities")),
    };
    let currency = child(family, info)
        .and_then(|n| child(n, "Cur"))
        .and_then(|n| Some((n.range().start, scalar(n)?)));
    let bill = required(family, "BoQ")?;
    if let Some(extra) = bill
        .next_siblings()
        .skip(1)
        .find(|n| n.has_tag_name((ns, "BoQ")))
    {
        return Err(error(extra, "bill.ambiguous", "expected one bill"));
    }
    let mut lines = vec![];
    for node in positions(bill, ns) {
        let approaches = node
            .children()
            .filter(|n| n.has_tag_name((ns, "CostApproach")))
            .map(|n| n.range().start)
            .collect();
        let complements = node
            .descendants()
            .filter(|n| {
                n.has_tag_name((ns, "TextComplement")) && n.attribute("Kind") == Some("Bidder")
            })
            .filter_map(|n| Some((n.range().start, label(n.attribute("MarkLbl")?))))
            .collect();
        lines.push(Line {
            number: position_number(node, ns)?,
            offset: node.range().start,
            surcharge: node.has_tag_name((ns, "MarkupItem")),
            approaches,
            complements,
        });
    }
    Ok(Bill { currency, lines })
}

fn units<'a>(bill: Node<'a, 'a>, ns: &'static str) -> HashMap<Cow<'a, str>, Option<String>> {
    let mut units = HashMap::new();
    for kind in definitions(bill, ns) {
        if let Some(key) = cost_key(kind) {
            units
                .entry(key)
                .and_modify(|unit| *unit = None)
                .or_insert_with(|| text(kind, "CostTypeUnit"));
        }
    }
    units
}

fn approach(
    item: Node<'_, '_>,
    node: Node<'_, '_>,
    catalog: &HashMap<Cow<'_, str>, Option<String>>,
) -> Result<CostApproach, Diagnostic> {
    let id = item
        .attribute("ID")
        .ok_or_else(|| error(item, "gaeb.missing", "missing Item/@ID"))?;
    let normalized =
        cost_key(node).ok_or_else(|| error(node, "gaeb.missing", "missing CostApproach/@Key"))?;
    let key = normalized.as_ref();
    // GAEB 3.2 §10.2, 3.3/3.4 §10.3.2. Keys are local to the containing BoQ.
    // A blank unit is no unit transferred, so the cost type's unit applies.
    let blank = |s: &String| !s.trim().is_empty();
    let unit = text(node, "CostApproachQU")
        .filter(blank)
        .or_else(|| catalog.get(key)?.clone())
        .filter(blank)
        .ok_or_else(|| {
            error(
                node,
                "cost.unit",
                "missing or ambiguous unit (GAEB 3.2 §10.2, 3.3/3.4 §10.3.2)",
            )
        })?;
    let number = |name| {
        let Some(field) = child(node, name) else {
            return Ok(None);
        };
        let value = scalar(field).unwrap_or_default();
        if value.trim().is_empty() {
            return Ok(None);
        }
        Decimal::parse(&value)
            .filter(|v| v.fits(13, 3))
            .map(Some)
            .ok_or_else(|| error(field, "gaeb.number", "expected tgDecimal_13_3"))
    };
    let quantity = number("CostApproachQty")?;
    let performance = number("Performance")?;
    let value = number("Value")?;
    Ok(CostApproach {
        item_id: id.to_owned(),
        key: normalized.into_owned(),
        unit,
        unit_cost: crate::cost::unit_cost(quantity.as_ref(), performance.as_ref(), value.as_ref())
            .map(crate::Number),
        quantity,
        performance,
        value,
    })
}

#[derive(Debug)]
pub(super) struct Projection {
    pub model: ElementalCosting,
    pub price_errors: Vec<Diagnostic>,
    approach_errors: Vec<Diagnostic>,
}

fn retain<T>(value: Result<T, Diagnostic>, errors: &mut Vec<Diagnostic>) -> Option<T> {
    match value {
        Ok(value) => Some(value),
        Err(issue) => {
            errors.push(issue);
            None
        }
    }
}

fn approaches<'a>(
    bill: Node<'a, 'a>,
    ns: &'static str,
) -> impl Iterator<Item = Result<CostApproach, Diagnostic>> {
    let catalog = units(bill, ns);
    super::items(bill, ns)
        .flat_map(move |item| {
            item.children()
                .filter(move |n| n.has_tag_name((ns, "CostApproach")))
                .map(move |node| (item, node))
        })
        .map(move |(item, node)| approach(item, node, &catalog))
}

pub(super) fn project(root: Node<'_, '_>, profile: Profile) -> Result<Projection, Diagnostic> {
    let family = required(root, "ElementalCosting")?;
    let ns = profile.namespace;
    let currency = child(family, "ECInfo").and_then(|i| text(i, "Cur"));
    let elements = child(family, "ECBody").map(|body| super::reconcile::elements(body, profile));
    let mut price_errors = Vec::new();
    let mut approach_errors = Vec::new();
    let additions = retain(super::reconcile::additions(family, ns), &mut price_errors);
    let mut embedded = std::collections::BTreeMap::new();
    for bill in bills(root, profile) {
        let identity = BillId {
            offset: bill.range().start,
            id: bill
                .attribute("ID")
                .map(super::fields::token)
                .map(str::to_owned),
        };
        let prices = additions.as_ref().and_then(|entries| {
            retain(
                super::reconcile::priced(bill, ns, currency.clone(), entries),
                &mut price_errors,
            )
        });
        embedded.insert(
            identity,
            EmbeddedBill {
                prices,
                approaches: approaches(bill, ns)
                    .filter_map(|entry| retain(entry, &mut approach_errors))
                    .collect(),
            },
        );
    }
    let model = ElementalCosting {
        offset: family.range().start,
        currency,
        elements,
        bills: embedded,
    };
    Ok(Projection {
        model,
        price_errors,
        approach_errors,
    })
}

impl<T: crate::CostSource> crate::Translated<'_, T> {
    /// Check X52 cost types, cost approaches and bidder additions against this bill.
    /// Diagnostics refer to the calculation.
    ///
    /// # Errors
    /// Requires a single identifiable bill on each side and an X52 as the second document.
    pub fn check_calculation(
        &self,
        calculation: &Document,
    ) -> Result<Vec<Diagnostic>, crate::Error> {
        let source = self.source.identified()?;
        let target = calculation.identified()?;
        if target.phase != "52" {
            return Err(Diagnostic::unlocated("gaeb.phase", "expected X52").into());
        }
        let left = parse(self.source)?;
        let right = parse(calculation)?;
        let findings = calculation_bill(left.root_element(), source)?
            .compare(&calculation_bill(right.root_element(), target)?);
        let issues = calculation
            .content
            .observations
            .check_costs(target.rules(), &findings);
        Ok(Document::with_header(
            calculation.report(issues),
            calculation,
            &[self.source],
        ))
    }

    /// Resolve cost entries in document order for X50, X51, X52 or X80.
    ///
    /// # Errors
    /// Returns a diagnostic for an incompatible phase, missing identifiers,
    /// unresolved units or malformed numeric operands.
    pub fn cost_approaches(&self) -> Result<Vec<CostApproach>, crate::Error> {
        let profile = self.source.identified()?;
        if !PHASES.contains(&profile.phase.as_str()) {
            return Err(
                Diagnostic::unlocated("gaeb.phase", "expected X50, X51, X52 or X80").into(),
            );
        }
        if profile.family == crate::Family::ElementalCosting {
            let projection = self.source.elemental_projection()?;
            if let Some(issue) = projection.approach_errors.first() {
                return Err(issue.clone().into());
            }
            return Ok(projection.model.approaches().cloned().collect());
        }
        let doc = parse(self.source)?;
        bills(doc.root_element(), profile)
            .flat_map(|bill| approaches(bill, profile.namespace))
            .map(|result| result.map_err(Into::into))
            .collect()
    }
}
