//! XML boundary for cost types, cost approaches and elemental costings in X50, X51, X52 and X80.
//! It also checks an X52 calculation against the bill it prices.

use super::{
    Source,
    boq::{self, Entry, position_number},
    invoice::family,
};
use crate::Phase;
use crate::{
    At, CostApproach, Decimal, Diagnostic, Document, Profile,
    generated::central::{self, Element},
    model::walk,
    rules::{
        costs::{Bill, Catalog, Definition, Line, Observation, PHASES},
        text::label,
    },
};
use std::{borrow::Cow, collections::HashMap};

// GAEB Lib tgCostType/@Key and tgCostApproach/@Key use xs:normalizedString.
pub(super) fn cost_key(key: Option<&str>) -> Option<Cow<'_, str>> {
    key.map(normalized_key)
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

fn blank(value: &str) -> bool {
    value.trim().is_empty()
}

// Whether formatted text holds any character other than whitespace.
fn has_text(text: &central::PMLText) -> bool {
    let mut found = false;
    walk("CostDescription", Element::PMLText(text), &mut |trail| {
        if let Some(&(_, element)) = trail.last() {
            element.values(&mut |_, value| found |= !blank(value));
        }
    });
    found
}

/// The bills of quantities of a document's family element.
pub(super) fn bills(root: &central::Root, profile: Profile) -> Vec<&central::BoQ> {
    match family(root, profile.family.as_str()) {
        Some(Element::Award(x)) => x.boq.as_deref().into_iter().collect(),
        Some(Element::Invoice(x)) => x.boq.as_deref().into_iter().collect(),
        Some(Element::QtyDetermination(x)) => x.boq.as_deref().into_iter().collect(),
        Some(Element::ElementalCosting(x)) => x.boq.iter().collect(),
        _ => Vec::new(),
    }
}

fn definitions(bill: &central::BoQ) -> &[central::CostType] {
    bill.boq_info.as_deref().map_or(&[], |info| &info.cost_type)
}

// The items of a bill, in document order.
fn items(bill: &central::BoQ) -> impl Iterator<Item = &central::Item> {
    boq::entries("BoQ", Element::BoQ(bill))
        .into_iter()
        .filter_map(|(_, entry)| entry.item())
}

pub(super) fn observe(root: &central::Root, profile: Profile) -> Vec<(At, Observation)> {
    let mut observations = Vec::new();
    if !PHASES.contains(&profile.phase) {
        return observations;
    }
    for bill in bills(root, profile) {
        let mut types = Catalog::default();
        for kind in definitions(bill) {
            let fields = Definition {
                description: kind.cost_description.as_deref().is_some_and(has_text),
                unit: kind.cost_type_unit.as_deref().is_some_and(|u| !blank(u)),
                markup: kind.markup.is_some(),
            };
            observations.push((
                At::of(kind.at),
                types.define(cost_key(kind.key.as_deref()), fields),
            ));
        }
        for item in items(bill) {
            for n in &item.cost_approach {
                observations.push((
                    At::of(n.at),
                    types.reference(cost_key(n.key.as_deref()).as_deref()),
                ));
            }
        }
    }
    observations
}

// GAEB 3.2–3.4 tgTextComplement: the bidder additions a position asks for, by label.
fn complements(entry: Entry<'_>) -> Vec<(At, (bool, &str))> {
    let (name, element) = match entry {
        Entry::Item(x) => ("Item", Element::Item(x)),
        Entry::Markup(x) => ("MarkupItem", Element::MarkupItem(x)),
    };
    let mut out = Vec::new();
    walk(name, element, &mut |trail| {
        if let Some(&(_, Element::TextComplement(gap))) = trail.last()
            && gap.kind.as_deref() == Some("Bidder")
            && let Some(mark) = &gap.mark_lbl
        {
            out.push((At::of(gap.at), label(mark.lexical())));
        }
    });
    out
}

fn calculation_bill<'a>(
    root: &'a central::Root,
    profile: Profile,
    src: Source<'_>,
) -> Result<Bill<'a>, Diagnostic> {
    let (_, top) = root.element();
    let group = family(root, profile.family.as_str()).ok_or_else(|| {
        src.error(
            At::of(top.at()),
            "gaeb.missing",
            &format!("missing {}", profile.family.as_str()),
        )
    })?;
    let currency =
        |info: Option<&'a String>, at| info.map(|cur| (At::child(at, "Cur"), cur.clone()));
    let (currency, bills, at) = match group {
        Element::Award(x) if profile.family == crate::Family::Award => (
            x.award_info
                .as_deref()
                .and_then(|i| currency(i.cur.as_ref(), i.at)),
            x.boq.as_deref().map_or(&[][..], std::slice::from_ref),
            x.at,
        ),
        Element::ElementalCosting(x) => (
            x.ec_info
                .as_deref()
                .and_then(|i| currency(i.cur.as_ref(), i.at)),
            x.boq.as_slice(),
            x.at,
        ),
        _ => {
            return Err(src.error(
                At::of(group.at()),
                "gaeb.phase",
                "expected a bill of quantities",
            ));
        }
    };
    let bill = match bills {
        [] => return Err(src.error(At::of(at), "gaeb.missing", "missing BoQ")),
        [bill] => bill,
        [_, extra, ..] => {
            return Err(src.error(At::of(extra.at), "bill.ambiguous", "expected one bill"));
        }
    };
    let mut lines = vec![];
    for (trail, entry) in boq::entries("BoQ", Element::BoQ(bill)) {
        lines.push(Line {
            number: position_number(&trail, entry, src)?,
            offset: At::of(entry.at()),
            surcharge: entry.is_markup(),
            approaches: entry.item().map_or_else(Vec::new, |item| {
                item.cost_approach.iter().map(|n| At::of(n.at)).collect()
            }),
            complements: complements(entry),
        });
    }
    Ok(Bill { currency, lines })
}

fn units(bill: &central::BoQ) -> HashMap<Cow<'_, str>, Option<String>> {
    let mut units = HashMap::new();
    for kind in definitions(bill) {
        if let Some(key) = cost_key(kind.key.as_deref()) {
            units
                .entry(key)
                .and_modify(|unit| *unit = None)
                .or_insert_with(|| kind.cost_type_unit.clone());
        }
    }
    units
}

fn approach(
    item: &central::Item,
    node: &central::CostApproach,
    catalog: &HashMap<Cow<'_, str>, Option<String>>,
    src: Source<'_>,
) -> Result<CostApproach, Diagnostic> {
    let id = item
        .id
        .as_deref()
        .ok_or_else(|| src.error(At::of(item.at), "gaeb.missing", "missing Item/@ID"))?;
    let normalized = cost_key(node.key.as_deref())
        .ok_or_else(|| src.error(At::of(node.at), "gaeb.missing", "missing CostApproach/@Key"))?;
    let key = normalized.as_ref();
    // GAEB 3.2 §10.2, 3.3/3.4 §10.3.2. Keys are local to the containing BoQ.
    // A blank unit is no unit transferred, so the cost type's unit applies.
    let unit = node
        .cost_approach_qu
        .clone()
        .filter(|s| !blank(s))
        .or_else(|| catalog.get(key)?.clone())
        .filter(|s| !blank(s))
        .ok_or_else(|| {
            src.error(
                At::of(node.at),
                "cost.unit",
                "missing or ambiguous unit (GAEB 3.2 §10.2, 3.3/3.4 §10.3.2)",
            )
        })?;
    let number = |value: Option<&Decimal>, name| match value {
        Some(v) if !v.fits(13, 3) => Err(src.error(
            At::child(node.at, name),
            "gaeb.number",
            "expected tgDecimal_13_3",
        )),
        _ => Ok(value.cloned()),
    };
    let quantity = number(node.cost_approach_qty.as_ref(), "CostApproachQty")?;
    let performance = number(node.performance.as_ref(), "Performance")?;
    let value = number(node.value_.as_ref(), "Value")?;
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

fn approaches(bill: &central::BoQ, src: Source<'_>) -> Vec<Result<CostApproach, Diagnostic>> {
    let catalog = units(bill);
    items(bill)
        .flat_map(|item| item.cost_approach.iter().map(move |node| (item, node)))
        .map(|(item, node)| approach(item, node, &catalog, src))
        .collect()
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
        if target.phase != Phase::X52 {
            return Err(Diagnostic::unlocated("gaeb.phase", "expected X52").into());
        }
        let missing = || Diagnostic::unlocated("gaeb.identity", "no central model");
        let left = self.source.central().ok_or_else(missing)?;
        let right = calculation.central().ok_or_else(missing)?;
        let findings = calculation_bill(left, source, self.source.source())?
            .compare(&calculation_bill(right, target, calculation.source())?);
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
        if !PHASES.contains(&profile.phase) {
            return Err(
                Diagnostic::unlocated("gaeb.phase", "expected X50, X51, X52 or X80").into(),
            );
        }
        let root = self
            .source
            .central()
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?;
        bills(root, profile)
            .into_iter()
            .flat_map(|bill| approaches(bill, self.source.source()))
            .map(|result| result.map_err(Into::into))
            .collect()
    }
}
