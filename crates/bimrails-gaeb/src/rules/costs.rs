//! Rules on cost types, cost approaches and X52 calculations compared with their bill.
//! GAEB 3.2 §10.2, 3.3/3.4 §10.3.2.
use super::{Findings, Rule, generated};
use crate::{
    At, PositionNumber, Profile,
    bill::{entry::Entry, section::bills},
    cost::cost_key,
    generated::central::{self, Element},
    model::walk,
};
use std::collections::{HashMap, HashSet};

pub(crate) use super::generated::COST_PHASES as PHASES;

// Whether formatted text holds any character other than whitespace.
fn has_text(text: &central::PMLText) -> bool {
    let mut found = false;
    walk("CostDescription", Element::PMLText(text), &mut |trail| {
        if let Some(&(_, element)) = trail.last() {
            element.values(&mut |_, value| found |= !value.trim().is_empty());
        }
    });
    found
}

static TYPE_RULES: &[Rule<central::CostType>] = &[
    Rule {
        meta: &generated::COST_DESCRIPTION,
        violated: |kind| !kind.cost_description.as_deref().is_some_and(has_text),
    },
    Rule {
        meta: &generated::COST_UNIT,
        violated: |kind| {
            kind.cost_type_unit
                .as_deref()
                .is_none_or(|u| u.trim().is_empty())
        },
    },
    Rule {
        meta: &generated::COST_MARKUP,
        violated: |kind| kind.markup.is_none(),
    },
];

/// The cost types a bill defines.
pub(crate) fn definitions(bill: &central::BoQ) -> &[central::CostType] {
    bill.boq_info.as_deref().map_or(&[], |info| &info.cost_type)
}

// Keys are local to the bill that defines them.
pub(crate) fn check(root: &central::Root, profile: Profile, out: &mut Findings) {
    if !PHASES.contains(&profile.phase) {
        return;
    }
    for bill in bills(root, profile.family) {
        let mut types = HashSet::new();
        for kind in definitions(bill) {
            let at = At::of(kind.at);
            if cost_key(kind.key.as_deref()).is_some_and(|key| !types.insert(key)) {
                out.report(at, &generated::COST_KEY_DUPLICATE);
            }
            out.check(TYPE_RULES, at, kind);
        }
        walk("BoQ", Element::BoQ(bill), &mut |trail| {
            let Some(Entry::Item(item)) = Entry::of(trail) else {
                return;
            };
            for approach in &item.cost_approach {
                if !cost_key(approach.key.as_deref()).is_some_and(|key| types.contains(&key)) {
                    out.report(At::of(approach.at), &generated::COST_KEY_MISSING);
                }
            }
        });
    }
}

type Label<'a> = (bool, &'a str);

pub(crate) struct Line<'a> {
    pub number: PositionNumber,
    pub offset: crate::At,
    pub surcharge: bool,
    pub approaches: Vec<crate::At>,
    pub complements: Vec<(crate::At, Label<'a>)>,
}

pub(crate) struct Bill<'a> {
    pub currency: Option<(crate::At, String)>,
    pub lines: Vec<Line<'a>>,
}

impl Bill<'_> {
    /// Report where a calculation departs from the bill it prices.
    pub(crate) fn compare(&self, calculation: &Self, out: &mut Findings) {
        if let (Some((_, expected)), Some((at, actual))) = (&self.currency, &calculation.currency)
            && expected != actual
        {
            out.report(*at, &generated::COST_CURRENCY);
        }
        let mut positions = HashMap::new();
        for line in &self.lines {
            positions
                .entry(&line.number)
                .and_modify(|p| *p = None)
                .or_insert(Some(line));
        }
        // GAEB 3.2 §10.2, 3.3/3.4 §10.3.2: approaches and bidder additions are optional.
        for line in &calculation.lines {
            if line.approaches.is_empty() && line.complements.is_empty() {
                continue;
            }
            let Some(Some(original)) = positions.remove(&line.number) else {
                out.report(line.offset, &generated::COST_POSITION);
                continue;
            };
            if original.surcharge || line.surcharge {
                for &at in &line.approaches {
                    out.report(at, &generated::COST_SURCHARGE);
                }
            }
            let mut labels: HashSet<_> = original
                .complements
                .iter()
                .map(|&(_, label)| label)
                .collect();
            for &(at, label) in &line.complements {
                if !labels.remove(&label) {
                    out.report(at, &generated::COST_COMPLEMENT);
                }
            }
        }
    }
}
