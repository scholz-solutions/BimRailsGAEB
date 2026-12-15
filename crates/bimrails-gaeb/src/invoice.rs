use crate::{PositionNumber, rules::invoice::Observation};
use std::collections::{HashMap, HashSet};

#[derive(Debug)]
pub(crate) struct Statement {
    pub offset: usize,
    pub bill: bool,
    pub lines: Vec<Line>,
}

#[derive(Debug)]
pub(crate) struct Line {
    pub offset: usize,
    pub number: PositionNumber,
    pub change: Option<u16>,
    pub approved: bool,
    pub cancelled: bool,
    pub markup: bool,
}

// GAEB tgCONo reserves 0 and 999 for the main and entire contract.
pub(crate) fn supplement(change: Option<u16>) -> Option<u16> {
    change.filter(|n| (1..999).contains(n))
}

impl Line {
    fn supplement(&self) -> Option<u16> {
        supplement(self.change)
    }
}

impl Statement {
    pub fn compare(&self, invoice: &Self) -> Vec<(usize, Observation)> {
        let mut findings = vec![(invoice.offset, Observation::Bill(self.bill, invoice.bill))];
        let mut index = HashMap::new();
        for line in &self.lines {
            index
                .entry(&line.number)
                .and_modify(|entry| *entry = None)
                .or_insert(Some(line));
        }
        let mut seen = HashSet::new();
        for line in &invoice.lines {
            let at = line.offset;
            let Some(Some(original)) = index.get(&line.number) else {
                findings.push((at, Observation::Unknown));
                continue;
            };
            if !seen.insert(&line.number) || line.markup != original.markup {
                findings.push((at, Observation::Unknown));
            }
            if original.cancelled {
                findings.push((at, Observation::Cancelled));
            }
            if original.supplement() != line.supplement()
                || original.supplement().is_some() && !original.approved
            {
                findings.push((at, Observation::Change));
            }
        }
        findings
    }
}
