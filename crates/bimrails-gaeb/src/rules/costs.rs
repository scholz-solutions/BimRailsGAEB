//! Rules on cost types, cost approaches and X52 calculations compared with their bill.
//! GAEB 3.2 §10.2, 3.3/3.4 §10.3.2.
use super::{Rule, generated};
use crate::PositionNumber;
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
};

pub(crate) use super::generated::COST_PHASES as PHASES;

#[derive(Debug)]
pub(crate) struct Definition {
    pub description: bool,
    pub unit: bool,
    pub markup: bool,
}

#[derive(Debug)]
pub(crate) enum Observation {
    Type { duplicate: bool, fields: Definition },
    Reference { known: bool },
    Currency,
    Position,
    Surcharge,
    Complement,
}

#[derive(Default)]
pub(crate) struct Catalog<'a>(HashSet<Cow<'a, str>>);

impl<'a> Catalog<'a> {
    pub(crate) fn define(&mut self, key: Option<Cow<'a, str>>, fields: Definition) -> Observation {
        Observation::Type {
            duplicate: key.is_some_and(|k| !self.0.insert(k)),
            fields,
        }
    }
    pub(crate) fn reference(&self, key: Option<&str>) -> Observation {
        Observation::Reference {
            known: key.is_some_and(|k| self.0.contains(k)),
        }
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
    pub(crate) fn compare(&self, calculation: &Self) -> Vec<(crate::At, Observation)> {
        let mut findings = Vec::new();
        if let (Some((_, expected)), Some((at, actual))) = (&self.currency, &calculation.currency)
            && expected != actual
        {
            findings.push((*at, Observation::Currency));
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
                findings.push((line.offset, Observation::Position));
                continue;
            };
            if original.surcharge || line.surcharge {
                findings.extend(
                    line.approaches
                        .iter()
                        .map(|&at| (at, Observation::Surcharge)),
                );
            }
            let mut labels: HashSet<_> = original
                .complements
                .iter()
                .map(|&(_, label)| label)
                .collect();
            for &(at, label) in &line.complements {
                if !labels.remove(&label) {
                    findings.push((at, Observation::Complement));
                }
            }
        }
        findings
    }
}

pub(crate) static RULES: &[Rule<Observation>] = &[
    Rule {
        meta: &generated::COST_CURRENCY,
        violated: |v| matches!(v, Observation::Currency),
    },
    Rule {
        meta: &generated::COST_POSITION,
        violated: |v| matches!(v, Observation::Position),
    },
    Rule {
        meta: &generated::COST_SURCHARGE,
        violated: |v| matches!(v, Observation::Surcharge),
    },
    Rule {
        meta: &generated::COST_COMPLEMENT,
        violated: |v| matches!(v, Observation::Complement),
    },
    Rule {
        meta: &generated::COST_KEY_DUPLICATE,
        violated: |v| {
            matches!(
                v,
                Observation::Type {
                    duplicate: true,
                    ..
                }
            )
        },
    },
    Rule {
        meta: &generated::COST_DESCRIPTION,
        violated: |v| matches!(v,Observation::Type{fields,..} if !fields.description),
    },
    Rule {
        meta: &generated::COST_UNIT,
        violated: |v| matches!(v,Observation::Type{fields,..} if !fields.unit),
    },
    Rule {
        meta: &generated::COST_MARKUP,
        violated: |v| matches!(v,Observation::Type{fields,..} if !fields.markup),
    },
    Rule {
        meta: &generated::COST_KEY_MISSING,
        violated: |v| matches!(v, Observation::Reference { known: false }),
    },
];
