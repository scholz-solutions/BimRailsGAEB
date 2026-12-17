//! Checks that an X87 order confirmation repeats the terms of the X86 award.
//! The contractor may change supplement positions (GAEB 3.2 §4.6.2, 3.3/3.4 §4.6.3).
use super::{Issue, PositionNumber, Terms};
use crate::rules::generated as r;
use std::collections::{HashMap, VecDeque};

pub(crate) struct Line {
    pub number: PositionNumber,
    pub offset: usize,
    pub supplement: bool,
    pub terms: Terms,
}

pub(crate) struct Contract {
    pub offset: usize,
    pub header: Terms,
    pub lines: Vec<Line>,
}

fn compare(request: &Terms, reply: &Terms, offset: usize, issues: &mut Vec<Issue>) {
    for (key, (_, value)) in request {
        match reply.get(key) {
            Some((_, v)) if value == v => {}
            Some((at, _)) => issues.push(Issue::found(
                *at,
                &r::CONFIRMATION_TERMS,
                &format!("changed {key}"),
            )),
            None => issues.push(Issue::found(
                offset,
                &r::CONFIRMATION_TERMS,
                &format!("missing {key}"),
            )),
        }
    }
    for (key, (at, _)) in reply {
        if !request.contains_key(key) {
            issues.push(Issue::found(
                *at,
                &r::CONFIRMATION_TERMS,
                &format!("unexpected {key}"),
            ));
        }
    }
}

pub(crate) fn check(request: &Contract, reply: &Contract) -> Vec<Issue> {
    let mut issues = vec![];
    compare(&request.header, &reply.header, reply.offset, &mut issues);
    let mut remaining: HashMap<_, VecDeque<_>> = HashMap::new();
    for line in &request.lines {
        remaining.entry(&line.number).or_default().push_back(line);
    }
    // GAEB 3.2 §4.6.2, 3.3/3.4 §4.6.3: the contractor can modify supplements.
    for line in &reply.lines {
        let original = remaining
            .get_mut(&line.number)
            .and_then(VecDeque::pop_front);
        match original {
            Some(old) if old.supplement && line.supplement => {}
            Some(old) => compare(&old.terms, &line.terms, line.offset, &mut issues),
            None if line.supplement => {}
            None => issues.push(Issue::found(
                line.offset,
                &r::CONFIRMATION_POSITION,
                "unknown OZ",
            )),
        }
    }
    for line in &request.lines {
        if !line.supplement
            && remaining
                .get(&line.number)
                .and_then(VecDeque::front)
                .is_some_and(|entry| entry.offset == line.offset)
        {
            issues.push(Issue::found(
                reply.offset,
                &r::CONFIRMATION_POSITION,
                &format!("missing OZ {:?}", line.number),
            ));
            remaining
                .get_mut(&line.number)
                .and_then(VecDeque::pop_front);
        }
    }
    issues
}
