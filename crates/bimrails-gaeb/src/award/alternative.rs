use super::{Award, Issue, Position, check_header, check_position, preparation::Plan};
use crate::{BidData, Profile};
use std::collections::{BTreeMap, HashMap, HashSet};

const SOURCE: &str = "GAEB 3.1 §2.8.2.12, 3.2 §4.6.14, 3.3/3.4 §4.6.15 and tgAlterBidStatus";

/// A complete X85 based on an X83 containing the bidder's proposed edits.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AlternativeData {
    /// Prices, quantities, text and contractor for the proposed bill.
    pub bid: BidData,
    /// Item IDs to `New`, `Modified`, `N/A` or `Identical` (default).
    pub statuses: BTreeMap<String, String>,
    /// Permission granted outside the X83.
    pub permitted: bool,
}

impl AlternativeData {
    pub(crate) fn status(&self, id: &str) -> &str {
        self.statuses.get(id).map_or("Identical", String::as_str)
    }

    pub(crate) fn prepare(
        &self,
        mut award: Award,
        profile: Profile,
        permission: bool,
    ) -> Result<Plan, Issue> {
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
    pub at: usize,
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
        ("New", None) | ("Modified", Some(_)) => {}
        ("New", Some(_)) => issues.push(issue("alternative.new", "new OZ already exists")),
        ("Identical" | "Modified" | "N/A", None) => {
            issues.push(issue("alternative.unexpected", "unknown OZ without New"));
        }
        ("N/A", Some(_)) => {
            if entry.priced || entry.description || reply.item.facts.quantity.is_some() {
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
            check_position(source, reply, issues);
        }
        _ => issues.push(Issue::new(
            entry.at,
            "alternative.status",
            "invalid AlterBidStatus",
            SOURCE,
        )),
    }
}

pub(crate) fn check(source: &Award, bid: &Award, entries: &[Entry]) -> Vec<Issue> {
    let mut issues = check_header(source, bid, true);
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
