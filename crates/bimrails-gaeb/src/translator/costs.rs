use super::{
    Node,
    award::{child, position_number, required, text},
    error, parse, positions, scalar,
    text::label,
};
use crate::{
    CostApproach, Decimal, Diagnostic, Document, Profile,
    rules::costs::{Bill, Catalog, Definition, Line, Observation, PHASES, RULES},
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
        .filter(move |n| n.has_tag_name((ns, profile.family)))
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
    if !PHASES.contains(&profile.phase) {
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

fn project<'a>(root: Node<'a, 'a>, profile: Profile) -> Result<Bill<'a>, Diagnostic> {
    let ns = profile.namespace;
    let family = required(root, profile.family)?;
    let info = match profile.family {
        "Award" => "AwardInfo",
        "ElementalCosting" => "ECInfo",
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

impl Document {
    /// Check X52 cost types, cost approaches and bidder additions against this bill.
    /// Diagnostics refer to the calculation.
    ///
    /// # Errors
    /// Requires a single identifiable bill on each side and an X52 as the second document.
    pub fn check_calculation(&self, calculation: &Self) -> Result<Vec<Diagnostic>, Diagnostic> {
        let source = self.identified()?;
        let target = calculation.identified()?;
        if target.phase != "52" {
            return Err(calculation.at(0, "gaeb.phase", "expected X52".into()));
        }
        let left = parse(self)?;
        let right = parse(calculation)?;
        let findings =
            project(left.root_element(), source)?.compare(&project(right.root_element(), target)?);
        let mut errors = vec![];
        crate::rules::check(
            target,
            RULES,
            super::located(&findings).chain(super::located(&calculation.content.costs)),
            |offset, code, message| errors.push(calculation.at(offset, code, message)),
        );
        Ok(errors)
    }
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
    let unit = text(node, "CostApproachQU")
        .or_else(|| catalog.get(key)?.clone())
        .filter(|s| !s.trim().is_empty())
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
        unit_cost: crate::cost::unit_cost(quantity.as_ref(), performance.as_ref(), value.as_ref()),
        quantity,
        performance,
        value,
    })
}

impl Document {
    /// Resolve cost entries in document order for X50, X51, X52 or X80.
    ///
    /// # Errors
    /// Returns a diagnostic for an incompatible phase, missing identifiers,
    /// unresolved units or malformed numeric operands.
    pub fn cost_approaches(&self) -> Result<Vec<CostApproach>, Diagnostic> {
        let profile = self.identified()?;
        if !PHASES.contains(&profile.phase) {
            return Err(self.at(0, "gaeb.phase", "expected X50, X51, X52 or X80".into()));
        }
        let doc = parse(self)?;
        let ns = profile.namespace;
        let mut result = Vec::new();
        for bill in bills(doc.root_element(), profile) {
            let catalog = units(bill, ns);
            for item in super::items(bill, ns) {
                for node in item
                    .children()
                    .filter(|n| n.has_tag_name((ns, "CostApproach")))
                {
                    result.push(approach(item, node, &catalog)?);
                }
            }
        }
        Ok(result)
    }
}
