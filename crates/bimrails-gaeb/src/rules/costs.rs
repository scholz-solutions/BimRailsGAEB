use super::{Rule, V32, V33, V34};
use crate::PositionNumber;
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
};

pub(crate) const PHASES: &[&str] = &["50.1", "50.2", "51.1", "51.2", "52", "80"];
const SOURCE: &str = "GAEB 3.2 §10.2, 3.3/3.4 §10.3.2, Lib5x tgBoQInfo/tgItem";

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
    pub offset: usize,
    pub surcharge: bool,
    pub approaches: Vec<usize>,
    pub complements: Vec<(usize, Label<'a>)>,
}

pub(crate) struct Bill<'a> {
    pub currency: Option<(usize, String)>,
    pub lines: Vec<Line<'a>>,
}

impl Bill<'_> {
    pub(crate) fn compare(&self, calculation: &Self) -> Vec<(usize, Observation)> {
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
        code: "cost.currency",
        source: "GAEB 3.2 §§4.6.17, 10.2, 3.3/3.4 §§4.6.18, 10.3.2",
        message: "cost values must use the bill currency",
        versions: &[V32, V33, V34],
        phases: &["52"],
        violated: |v| matches!(v, Observation::Currency),
    },
    Rule {
        code: "cost.position",
        source: "GAEB 3.2 §§4.2.1, 10.2, 3.3/3.4 §§4.2.1, 10.3.2",
        message: "calculation requires a unique existing bill position",
        versions: &[V32, V33, V34],
        phases: &["52"],
        violated: |v| matches!(v, Observation::Position),
    },
    Rule {
        code: "cost.surcharge",
        source: SOURCE,
        message: "a surcharge position cannot receive cost approaches",
        versions: &[V32, V33, V34],
        phases: &["52"],
        violated: |v| matches!(v, Observation::Surcharge),
    },
    Rule {
        code: "cost.complement",
        source: "GAEB 3.2 §§4.6.15, 10.2, 3.3/3.4 §§4.6.16, 10.3.2",
        message: "unexpected or repeated bidder addition",
        versions: &[V32, V33, V34],
        phases: &["52"],
        violated: |v| matches!(v, Observation::Complement),
    },
    Rule {
        code: "cost.key-duplicate",
        source: SOURCE,
        message: "cost type keys must be unique within each bill",
        versions: &[V32, V33, V34],
        phases: PHASES,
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
        code: "cost.description",
        source: SOURCE,
        message: "a cost type requires a description",
        versions: &[V32, V33, V34],
        phases: PHASES,
        violated: |v| matches!(v,Observation::Type{fields,..} if !fields.description),
    },
    Rule {
        code: "cost.unit",
        source: SOURCE,
        message: "a cost type requires a unit",
        versions: &[V32, V33, V34],
        phases: PHASES,
        violated: |v| matches!(v,Observation::Type{fields,..} if !fields.unit),
    },
    Rule {
        code: "cost.markup",
        source: SOURCE,
        message: "a cost type requires a markup percentage",
        versions: &[V32, V33, V34],
        phases: PHASES,
        violated: |v| matches!(v,Observation::Type{fields,..} if !fields.markup),
    },
    Rule {
        code: "cost.key-missing",
        source: SOURCE,
        message: "cost approach must reference a cost type in the same bill",
        versions: &[V32, V33, V34],
        phases: PHASES,
        violated: |v| matches!(v, Observation::Reference { known: false }),
    },
];
