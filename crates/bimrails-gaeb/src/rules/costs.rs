//! Rules on cost types, cost approaches and X52 calculations compared with their bill.
//! GAEB 3.2 §10.2, 3.3/3.4 §10.3.2.
use super::{Findings, Rule, generated};
use crate::{
    At, Diagnostic, PositionNumber, Profile,
    bill::{
        entry::{self, Entry, position_number},
        section::bills,
    },
    cost::cost_key,
    generated::central::{self, Element},
    locations::Source,
    model::walk,
    rules::text::label,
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

impl<'a> Bill<'a> {
    /// The single bill of an award document or an elemental costing.
    pub(crate) fn read(
        root: &'a central::Root,
        profile: Profile,
        src: Source<'_>,
    ) -> Result<Self, Diagnostic> {
        let (_, top) = root.element();
        let group = root.family(profile.family).ok_or_else(|| {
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
        for (trail, entry) in entry::entries("BoQ", Element::BoQ(bill)) {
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
        Ok(Self { currency, lines })
    }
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
