use super::{Rule, SINCE_32};
use std::collections::HashSet;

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
}

#[derive(Default)]
pub(crate) struct Catalog<'a>(HashSet<&'a str>);

impl<'a> Catalog<'a> {
    pub fn define(&mut self, key: Option<&'a str>, fields: Definition) -> Observation {
        Observation::Type {
            duplicate: key.is_some_and(|k| !self.0.insert(k)),
            fields,
        }
    }
    pub fn reference(&self, key: Option<&str>) -> Observation {
        Observation::Reference {
            known: key.is_some_and(|k| self.0.contains(k)),
        }
    }
}

pub(crate) static RULES: &[Rule<Observation>] = &[
    Rule {
        code: "cost.key-duplicate",
        source: SOURCE,
        message: "cost type keys must be unique within each bill",
        versions: SINCE_32,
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
        versions: SINCE_32,
        phases: PHASES,
        violated: |v| matches!(v,Observation::Type{fields,..} if !fields.description),
    },
    Rule {
        code: "cost.unit",
        source: SOURCE,
        message: "a cost type requires a unit",
        versions: SINCE_32,
        phases: PHASES,
        violated: |v| matches!(v,Observation::Type{fields,..} if !fields.unit),
    },
    Rule {
        code: "cost.markup",
        source: SOURCE,
        message: "a cost type requires a markup percentage",
        versions: SINCE_32,
        phases: PHASES,
        violated: |v| matches!(v,Observation::Type{fields,..} if !fields.markup),
    },
    Rule {
        code: "cost.key-missing",
        source: SOURCE,
        message: "cost approach must reference a cost type in the same bill",
        versions: SINCE_32,
        phases: PHASES,
        violated: |v| matches!(v, Observation::Reference { known: false }),
    },
];
