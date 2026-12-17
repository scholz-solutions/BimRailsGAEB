//! Prepares and checks X85 alternative bids against the X83 invitation they modify.
//! Each position carries an `AlterBidStatus`. A difference bid in 3.1 and 3.2 transmits only the
//! changed items and names its base offer (GAEB 3.1 §2.8.2.12, 3.2 §4.6.14, 3.3/3.4 §4.6.15).
use super::{Award, Issue, Position, check_header, check_position, preparation::Plan};
use crate::{BidData, rules::RuleContext};
use std::collections::{BTreeMap, HashMap, HashSet};

const SOURCE: &str = "GAEB 3.1 §2.8.2.12, 3.2 §4.6.14, 3.3/3.4 §4.6.15 and tgAlterBidStatus";

/// An X85 based on an X83 containing the bidder's proposed edits.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct AlternativeData {
    /// Prices, quantities, text and contractor for the proposed bill.
    pub bid: BidData,
    /// Item IDs to `New`, `Modified`, `N/A` or `Identical` (default).
    pub statuses: BTreeMap<String, String>,
    /// Permission granted outside the X83.
    pub permitted: bool,
    /// Name of the base offer for a difference bid in 3.1/3.2. An empty
    /// string opens the reference for completion. None selects a full X85.
    /// Only items with explicit status or bidder input are transmitted.
    pub reference_name: Option<String>,
}

impl AlternativeData {
    // GAEB 3.1 §2.8.2.12 and 3.2 §4.6.14. Inherited items stay in
    // the surcharge basis as unknown amounts, never as zero-price lines.
    fn difference(&self, name: &str, award: &Award, plan: &mut Plan) {
        let ids: HashSet<_> = self
            .statuses
            .keys()
            .chain(self.bid.prices.keys())
            .chain(self.bid.markups.keys())
            .chain(self.bid.discounts.keys())
            .chain(self.bid.components.keys())
            .chain(self.bid.subitems.keys().map(|(id, _)| id))
            .chain(self.bid.sub_complements.keys().map(|(id, _, _)| id))
            .chain(self.bid.comments.keys())
            .chain(self.bid.quantities.keys())
            .chain(self.bid.complements.keys().map(|(id, _)| id))
            .collect();
        let mut selected = HashSet::new();
        for row in &award.positions {
            let descriptions = std::iter::once(&row.description)
                .chain(row.subitems.iter().map(|s| &s.description));
            if row.item.id.as_ref().is_some_and(|id| ids.contains(id))
                || descriptions
                    .clone()
                    .any(|d| d.id.as_ref().is_some_and(|id| ids.contains(id)))
            {
                selected.insert(row.item.offset);
                selected.extend(row.subitems.iter().map(|s| s.offset));
                selected.extend(descriptions.flat_map(|d| d.labels.iter().map(|(_, at)| *at)));
            }
        }
        plan.open.retain(|i| selected.contains(&i.offset.offset));
        plan.lines.retain(|at, _| selected.contains(at));
        plan.totals.clear();
        if name.trim().is_empty() {
            plan.open.push(Issue::new(
                award.offset,
                "phase.reference",
                "missing name of base offer",
                SOURCE,
            ));
        }
        if ids.is_empty() {
            plan.open.push(Issue::new(
                award.offset,
                "phase.selection",
                "no differences specified",
                SOURCE,
            ));
        }
    }

    pub(crate) fn status(&self, id: &str) -> &str {
        self.statuses.get(id).map_or("Identical", String::as_str)
    }

    pub(crate) fn prepare(
        &self,
        mut award: Award,
        profile: RuleContext,
        permission: bool,
    ) -> Result<Plan, Issue> {
        if self.reference_name.is_some() && (self.bid.vat.is_some() || self.bid.has_adjustments()) {
            return Err(Issue::new(
                award.offset,
                "phase.input",
                "a difference bid has no complete totals for VAT or discounts",
                SOURCE,
            ));
        }
        let mut ids = HashSet::new();
        for row in &award.positions {
            let at = row.item.offset;
            let id = row
                .item
                .id
                .as_ref()
                .filter(|id| ids.insert(*id))
                .ok_or_else(|| {
                    Issue::new(at, "phase.id", "missing or duplicate item ID", SOURCE)
                })?;
            match self.status(id) {
                "N/A" => {
                    award.omitted.insert(id.clone());
                }
                "New" | "Modified" | "Identical" => {}
                _ => {
                    return Err(Issue::new(
                        at,
                        "phase.status",
                        "invalid AlterBidStatus",
                        SOURCE,
                    ));
                }
            }
        }
        if self.statuses.keys().any(|key| !ids.contains(key)) {
            return Err(Issue::new(
                award.offset,
                "phase.id",
                "unknown item ID",
                SOURCE,
            ));
        }
        award.positions.retain(|p| {
            p.item
                .id
                .as_ref()
                .is_some_and(|id| !award.omitted.contains(id))
        });
        let mut plan = Plan::prepare(&award, &self.bid, profile)?;
        if let Some(name) = &self.reference_name {
            self.difference(name, &award, &mut plan);
        }
        if !permission && !self.permitted {
            plan.open.insert(
                0,
                Issue::new(
                    award.offset,
                    "phase.permission",
                    "confirm permission for the alternative bid",
                    SOURCE,
                ),
            );
        }
        Ok(plan)
    }
}

pub(crate) struct Entry {
    pub status: String,
    pub at: crate::At,
    pub description: bool,
    pub priced: bool,
}

fn check_entry(
    original: Option<&Position>,
    reply: &Position,
    entry: &Entry,
    issues: &mut Vec<Issue>,
) {
    let at = reply.item.offset;
    let issue = |code, detail| Issue::new(at, code, detail, SOURCE);
    match (entry.status.as_str(), original) {
        ("New", None) => {}
        ("Modified", Some(source)) => super::sustainability::check(source, reply, issues),
        ("New", Some(_)) => issues.push(issue("alternative.new", "new OZ already exists")),
        ("Identical" | "Modified" | "N/A", None) => {
            issues.push(issue("alternative.unexpected", "unknown OZ without New"));
        }
        ("N/A", Some(_)) => {
            if entry.priced
                || !reply.indicators.is_empty()
                || reply
                    .subitems
                    .iter()
                    .any(|s| !s.description.labels.is_empty())
                || entry.description
                || reply.item.facts.quantity.is_some()
            {
                issues.push(issue(
                    "alternative.content",
                    "omitted position carries bid values",
                ));
            }
        }
        ("Identical", Some(source)) => {
            if entry.description
                || (!source.item.facts.free_quantity && reply.item.facts.quantity.is_some())
            {
                issues.push(issue(
                    "alternative.content",
                    "identical position carries full item data",
                ));
            }
            check_position(source, reply, false, issues);
        }
        _ => issues.push(Issue::new(
            entry.at,
            "alternative.status",
            "invalid AlterBidStatus",
            SOURCE,
        )),
    }
}

pub(crate) struct Reference {
    pub allowed: bool,
    pub names: Vec<(crate::At, String)>,
}

impl Reference {
    fn check(&self, at: crate::At, expected: Option<&str>, issues: &mut Vec<Issue>) {
        let issue = |offset, detail| Issue::new(offset, "alternative.reference", detail, SOURCE);
        match self.names.as_slice() {
            [] => issues.push(issue(at, "missing name of base offer")),
            [(offset, _)] if !self.allowed => {
                issues.push(issue(*offset, "only complete X85 offers are permitted"));
            }
            [(offset, name)] if name.trim().is_empty() || expected.is_some_and(|v| v != name) => {
                issues.push(issue(*offset, "empty or different name of base offer"));
            }
            [_] => {}
            names => issues.extend(
                names
                    .iter()
                    .map(|(offset, _)| issue(*offset, "ambiguous base offer")),
            ),
        }
    }
}

pub(crate) fn check(
    source: &Award,
    bid: &Award,
    entries: &[Entry],
    reference: &Reference,
    expected: Option<&str>,
    unparsed_change: Option<bool>,
) -> Vec<Issue> {
    let mut issues = check_header(source, bid, true, unparsed_change);
    let mut pending: HashMap<_, _> = source.positions.iter().map(|p| (&p.number, p)).collect();
    let mut seen = HashSet::new();
    for (reply, entry) in bid.positions.iter().zip(entries) {
        if seen.insert(&reply.number) {
            check_entry(pending.remove(&reply.number), reply, entry, &mut issues);
        } else {
            issues.push(Issue::new(
                reply.item.offset,
                "alternative.duplicate",
                "duplicate OZ",
                SOURCE,
            ));
        }
    }
    if !reference.names.is_empty() || expected.is_some() {
        reference.check(crate::At::from(bid.offset), expected, &mut issues);
        if bid.positions.is_empty() {
            issues.push(Issue::new(
                bid.offset,
                "alternative.missing",
                "empty difference bid",
                SOURCE,
            ));
        }
        return issues;
    }
    for p in &source.positions {
        if pending.contains_key(&p.number) {
            issues.push(Issue::new(
                bid.offset,
                "alternative.missing",
                &format!("missing OZ {:?}", p.number),
                SOURCE,
            ));
        }
    }
    issues
}
