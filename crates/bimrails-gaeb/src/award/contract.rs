//! Collects the authority's X86 award decisions and prices the bill they select.
//! `Choices` tracks decisions on alternative groups, provisional items and supplements, and `price`
//! recomputes line amounts and group totals for the selected executions.
use super::{Award, Issue, price_bid};
use crate::{
    Bidder,
    pricing::{Adjustment, add},
    rules::contents::{CHANGE, award_status},
};
use bigdecimal::BigDecimal;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Contracting authority's decisions for the selected X84 or complete X85.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct AwardData {
    /// Contract number assigned by the authority.
    pub contract_number: Option<String>,
    /// Contract date, YYYY-MM-DD.
    pub contract_date: Option<String>,
    /// Execution serial per alternative group. Zero selects the base.
    pub alternatives: BTreeMap<String, String>,
    /// Acceptance per provisional X83 item ID.
    pub provisional: BTreeMap<String, bool>,
    /// X86 decisions by bill, category or position ID (GAEB tgCOStatus).
    /// The offer retains its prices. Only approved supplements are billable.
    pub supplements: BTreeMap<String, String>,
    /// Authority's address when missing in the invitation.
    pub owner: Option<Bidder>,
}

#[derive(Default)]
pub(crate) struct Choices {
    groups: BTreeMap<String, BTreeSet<u16>>,
    provisional: BTreeSet<String>,
    supplements: BTreeSet<String>,
    pub open: Vec<Issue>,
}

const SOURCE: &str = "GAEB 3.1 §2.7.5.2–3, 3.2–3.4 §4.5.2–3 and tgAccepted";

impl Choices {
    pub(crate) fn alternative(
        &mut self,
        data: &AwardData,
        group: &str,
        serial: u16,
        at: usize,
    ) -> Option<bool> {
        let serials = self.groups.entry(group.to_owned()).or_default();
        if serials.is_empty() && !data.alternatives.contains_key(group) {
            self.open.push(Issue::new(
                at,
                "phase.alternative",
                &format!("missing execution choice for group {group}"),
                SOURCE,
            ));
        }
        serials.insert(serial);
        data.alternatives
            .get(group)?
            .parse::<u16>()
            .ok()
            .map(|choice| choice == serial)
    }

    pub(crate) fn provisional(&mut self, data: &AwardData, id: &str, at: usize) -> Option<bool> {
        self.provisional.insert(id.to_owned());
        let decision = data.provisional.get(id).copied();
        if decision.is_none() {
            self.open.push(Issue::new(
                at,
                "phase.provisional",
                "missing provisional item decision",
                SOURCE,
            ));
        }
        decision
    }

    pub(crate) fn supplement<'a>(
        &mut self,
        data: &'a AwardData,
        id: &str,
        at: usize,
    ) -> Result<Option<&'a str>, Issue> {
        self.supplements.insert(id.to_owned());
        let Some(status) = data.supplements.get(id) else {
            self.open.push(Issue::new(
                at,
                "phase.supplement",
                "missing supplement decision",
                CHANGE,
            ));
            return Ok(None);
        };
        if !award_status(status) {
            return Err(Issue::new(
                at,
                "phase.supplement",
                "invalid X86 supplement status",
                CHANGE,
            ));
        }
        Ok(Some(status))
    }

    // GAEB 3.3/3.4 §§4.6.3, 8.1.3.8, 8.2.2.8 distinguish the
    // supplement decision from the quoted value and eligibility for billing.
    pub(crate) fn prices_known(&self) -> bool {
        self.open
            .iter()
            .all(|issue| issue.code == "phase.supplement")
    }

    pub(crate) fn check(&self, data: &AwardData, at: usize) -> Result<(), Issue> {
        if data
            .supplements
            .keys()
            .any(|id| !self.supplements.contains(id))
        {
            return Err(Issue::new(
                at,
                "phase.supplement",
                "unknown supplement decision",
                CHANGE,
            ));
        }
        for (group, selected) in &data.alternatives {
            if !selected.parse::<u16>().is_ok_and(|serial| {
                self.groups
                    .get(group)
                    .is_some_and(|set| set.contains(&serial))
            }) {
                return Err(Issue::new(
                    at,
                    "phase.alternative",
                    "unknown execution choice",
                    SOURCE,
                ));
            }
        }
        if data
            .provisional
            .keys()
            .any(|id| !self.provisional.contains(id))
        {
            return Err(Issue::new(
                at,
                "phase.provisional",
                "unknown provisional item",
                SOURCE,
            ));
        }
        Ok(())
    }
}

pub(crate) struct Amount {
    pub total: Option<BigDecimal>,
    pub basis: Option<BigDecimal>,
}

#[derive(Default)]
pub(crate) struct Prices {
    pub lines: Vec<Amount>,
    groups: HashMap<Vec<String>, Option<BigDecimal>>,
}

fn zero() -> BigDecimal {
    BigDecimal::from(0).with_scale(2)
}

impl Prices {
    pub(super) fn add_line(&mut self, path: &[String], value: Option<&BigDecimal>) {
        add(
            self.groups
                .entry(path.to_vec())
                .or_insert_with(|| Some(zero())),
            value,
        );
    }

    // GAEB 3.2 §4.6.16, 3.3–3.4 §4.6.17 points 3–7. Retain the total
    // of an unselected group, but carry only selected net totals upward.
    pub(crate) fn close(
        &mut self,
        mut path: Vec<String>,
        include: bool,
        adjustment: Option<&Adjustment>,
    ) -> Option<(BigDecimal, BigDecimal)> {
        let total = self.groups.remove(&path).unwrap_or_else(|| Some(zero()));
        let net = total
            .as_ref()
            .map(|value| adjustment.map_or_else(|| value.clone(), |change| change.apply(value)));
        if path.pop().is_some() && include {
            add(
                self.groups.entry(path).or_insert_with(|| Some(zero())),
                net.as_ref(),
            );
        }
        total.zip(net)
    }
}

// GAEB 3.1 §5.4, 3.2 §4.6.16, 3.3–3.4 §4.6.17. Execution decisions
// can change subsequent markup bases and all enclosing subtotals.
#[expect(
    clippy::indexing_slicing,
    reason = "price_bid supplies the index by enumerating the request"
)]
pub(crate) fn price(request: &Award, bid: &Award) -> Prices {
    let mut prices = Prices::default();
    price_bid(request, bid, |index, offer, base| {
        let line = &request.positions[index];
        prices.add_line(&line.number.categories, offer.summand());
        prices.lines.push(Amount {
            total: offer.contribution.filter(|_| !line.unit_only).map(|n| n.0),
            basis: base.cloned(),
        });
    });
    prices
}
