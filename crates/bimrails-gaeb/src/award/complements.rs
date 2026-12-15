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

fn matching<'a>(
    source: &'a [Passage],
    target: &'a [Passage],
) -> impl Iterator<Item = (&'a Passage, Option<&'a Passage>)> {
    let mut replies = HashMap::<_, (usize, VecDeque<_>)>::new();
    for part in source {
        replies.entry(&part.anchor).or_default().0 += 1;
    }
    for part in target {
        replies.entry(&part.anchor).or_default().1.push_back(part);
    }
    source.iter().map(move |part| {
        let reply = replies.get_mut(&part.anchor).and_then(|(needed, queue)| {
            // GAEB 2008-001, Remark DBDGGGLA: several remarks can precede
            // the same scope. X86 retains even those without a bidder field.
            while queue.len() > *needed && queue.front().is_some_and(|p| p.descriptions.is_empty())
            {
                queue.pop_front();
            }
            *needed -= 1;
            queue.pop_front()
        });
        (part, reply)
    })
}

pub(super) fn check(request: &Award, bid: &Award, issues: &mut Vec<Issue>) {
    let mut matched = HashSet::new();
    for (part, reply) in matching(&request.passages, &bid.passages) {
        if let Some(response) = reply {
            matched.insert(response.offset);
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
    for part in &bid.passages {
        if !matched.contains(&part.offset) {
            compare(&[], &part.descriptions, part.offset, issues);
        }
    }
}

pub(crate) struct Link {
    pub source: usize,
    pub target: Option<usize>,
    pub carrier: Option<usize>,
}

// GAEB 3.1 §4.3, 3.2–3.4 §3.3: X84 abbreviates each description to
// its requested additions. A repeated label in the next description is independent.
pub(crate) fn links(source: &[Passage], target: &[Passage]) -> Vec<Link> {
    let mut result = Vec::new();
    for (part, reply) in matching(source, target) {
        for (i, description) in part.descriptions.iter().enumerate() {
            let answers: HashMap<_, _> = reply
                .and_then(|r| r.descriptions.get(i))
                .into_iter()
                .flat_map(|d| &d.labels)
                .map(|(key, at)| (label(key), *at))
                .collect();
            for (key, at) in &description.labels {
                result.push(Link {
                    source: *at,
                    target: answers.get(&label(key)).copied(),
                    carrier: reply.map(|r| r.offset),
                });
            }
        }
    }
    result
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
