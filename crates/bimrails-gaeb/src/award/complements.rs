use super::{Award, COMPLEMENTS, Issue, preparation::BidData};
use crate::rules::text::label;
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Debug, Default)]
pub(crate) struct Description {
    pub offset: usize,
    pub id: Option<String>,
    pub labels: Vec<(String, usize)>,
}

#[derive(Debug, Eq, Hash, PartialEq)]
pub(crate) enum Anchor {
    Performance(u16),
    Remark {
        categories: Vec<String>,
        itemlist: bool,
        before: usize,
    },
}

#[derive(Debug)]
pub(crate) struct Passage {
    pub anchor: Anchor,
    pub offset: usize,
    pub id: String,
    pub descriptions: Vec<Description>,
    pub optional: bool,
}

impl Description {
    pub fn check(&self, reply: &Self, at: usize, x84: bool, issues: &mut Vec<Issue>) {
        if x84 && self.id.is_some() && self.id != reply.id {
            issues.push(Issue::new(
                if reply.offset == 0 { at } else { reply.offset },
                "bid.description-id",
                "description ID missing or changed",
                "GAEB 3.2–3.4 §3.3, X84 tgDescription and tgPerfDescription/@ID",
            ));
        }
        let mut expected: HashSet<_> = self.labels.iter().map(|(key, _)| label(key)).collect();
        for (key, offset) in &reply.labels {
            if !expected.remove(&label(key)) {
                issues.push(Issue::new(
                    *offset,
                    "bid.complement",
                    &format!("unexpected bidder label {key}"),
                    COMPLEMENTS,
                ));
            }
        }
        for (key, _) in &self.labels {
            if expected.contains(&label(key)) {
                issues.push(Issue::new(
                    at,
                    "bid.complement-missing",
                    &format!("missing bidder label {key}"),
                    COMPLEMENTS,
                ));
            }
        }
    }
}

fn compare(required: &[Description], offered: &[Description], at: usize, issues: &mut Vec<Issue>) {
    let empty = Description::default();
    for i in 0..required.len().max(offered.len()) {
        required
            .get(i)
            .unwrap_or(&empty)
            .check(offered.get(i).unwrap_or(&empty), at, true, issues);
    }
}

pub(super) fn check(request: &Award, bid: &Award, issues: &mut Vec<Issue>) {
    let mut replies = HashMap::<_, VecDeque<_>>::new();
    for (i, part) in bid.passages.iter().enumerate() {
        replies.entry(&part.anchor).or_default().push_back(i);
    }
    let mut matched = vec![false; bid.passages.len()];
    for part in &request.passages {
        if let Some(i) = replies.get_mut(&part.anchor).and_then(VecDeque::pop_front) {
            matched[i] = true;
            let response = &bid.passages[i];
            compare(
                &part.descriptions,
                &response.descriptions,
                response.offset,
                issues,
            );
        } else if !part.optional {
            compare(&part.descriptions, &[], bid.offset, issues);
        }
    }
    for (part, found) in bid.passages.iter().zip(matched) {
        if !found {
            compare(&[], &part.descriptions, part.offset, issues);
        }
    }
}

// MarkLbl is local to one Description. PerfDescr can have several (X83 tgPerfDescr).
pub(super) fn answers<'a>(
    award: &Award,
    data: &'a BidData,
    x84: bool,
) -> Result<HashMap<usize, &'a str>, Issue> {
    if data.complements.is_empty() {
        return Ok(HashMap::new());
    }
    let mut keys = HashMap::new();
    let mut register = |owner: &str, description: &Description| {
        for (key, offset) in &description.labels {
            for id in std::iter::once(owner)
                .chain(description.id.as_deref().filter(|id| x84 && *id != owner))
            {
                keys.entry((id.to_owned(), key.clone()))
                    .and_modify(|at| *at = None)
                    .or_insert(Some(*offset));
            }
        }
    };
    for p in &award.positions {
        if let Some(id) = &p.item.id {
            register(id, &p.description);
        }
    }
    if x84 {
        for part in &award.passages {
            for description in &part.descriptions {
                register(&part.id, description);
            }
        }
    }
    let mut answers = HashMap::new();
    for (key, text) in &data.complements {
        let issue = |reason| {
            Issue::new(
                award.offset,
                "phase.complement",
                &format!("{reason} bidder text {}/{}", key.0, key.1),
                COMPLEMENTS,
            )
        };
        let at = keys
            .get(key)
            .ok_or_else(|| issue("unexpected"))?
            .ok_or_else(|| issue("ambiguous"))?;
        if answers.insert(at, text.as_str()).is_some() {
            return Err(issue("duplicate"));
        }
    }
    Ok(answers)
}
