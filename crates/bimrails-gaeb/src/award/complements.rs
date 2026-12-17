//! Matches bidder addition labels (`MarkLbl`) between the descriptions of an invitation and a bid.
//! It also resolves the complement keys of `BidData` to the label they answer.
use super::{Award, COMPLEMENTS, Issue, preparation::BidData};
use crate::rules::text::label;
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Clone, Debug, Default)]
pub(crate) struct Description {
    pub offset: usize,
    pub id: Option<String>,
    pub labels: Vec<(String, usize)>,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(crate) enum Anchor {
    Performance(u16),
    Remark {
        categories: Vec<String>,
        itemlist: bool,
        before: usize,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct Passage {
    pub anchor: Anchor,
    pub offset: usize,
    pub id: String,
    pub descriptions: Vec<Description>,
    pub optional: bool,
}

impl Description {
    pub(crate) fn check(&self, reply: &Self, at: usize, x84: bool, issues: &mut Vec<Issue>) {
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

#[expect(
    clippy::arithmetic_side_effects,
    reason = "Each source passage increments its anchor count once and consumes it once"
)]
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

// X84 tgSubDescr carries a Description of its own. Prefer a direct Item
// match for an unscoped label because 3.1 has no Description ID.
type Key<'a> = (&'a str, Option<u8>, (bool, &'a str));

fn register<'a>(
    keys: &mut HashMap<Key<'a>, Option<usize>>,
    owner: &'a str,
    part: Option<u8>,
    description: &'a Description,
    main: &HashSet<(bool, &str)>,
) {
    for (key, at) in &description.labels {
        let number = label(key);
        let mut add = |id: &'a str, sub| {
            keys.entry((id, sub, number))
                .and_modify(|previous| {
                    if *previous != Some(*at) {
                        *previous = None;
                    }
                })
                .or_insert(Some(*at));
        };
        add(owner, part);
        if part.is_some() && !main.contains(&number) {
            add(owner, None);
        }
        if let Some(id) = &description.id {
            add(id, None);
        }
    }
}

fn targets<'a>(award: &'a Award<'_>, x84: bool) -> HashMap<Key<'a>, Option<usize>> {
    let mut keys = HashMap::new();
    let empty = HashSet::new();
    for p in &award.positions {
        if let Some(id) = &p.item.id {
            register(&mut keys, id, None, &p.description, &empty);
            if !p.subitems.is_empty() {
                let main = p.description.labels.iter().map(|(k, _)| label(k)).collect();
                for part in &p.subitems {
                    register(&mut keys, id, Some(part.number), &part.description, &main);
                }
            }
        }
    }
    if x84 {
        for part in &award.passages {
            for description in &part.descriptions {
                register(&mut keys, &part.id, None, description, &empty);
            }
        }
    }
    keys
}

pub(super) fn answers<'a>(
    award: &Award,
    data: &'a BidData,
    x84: bool,
) -> Result<HashMap<usize, &'a str>, Issue> {
    if data.complements.is_empty() && data.sub_complements.is_empty() {
        return Ok(HashMap::new());
    }
    let keys = targets(award, x84);
    let inputs = data
        .complements
        .iter()
        .map(|((id, k), value)| ((id.as_str(), None, k.as_str()), value))
        .chain(
            data.sub_complements
                .iter()
                .map(|((id, n, k), value)| ((id.as_str(), Some(*n), k.as_str()), value)),
        );
    let mut answers = HashMap::new();
    for (key, text) in inputs {
        let issue = |reason| {
            Issue::new(
                award.offset,
                "phase.complement",
                &format!("{reason} bidder text {}/{}", key.0, key.2),
                COMPLEMENTS,
            )
        };
        if !key.2.trim().ends_with(|c: char| c.is_ascii_digit()) {
            return Err(issue("invalid"));
        }
        let at = keys
            .get(&(key.0, key.1, label(key.2)))
            .ok_or_else(|| issue("unexpected"))?
            .ok_or_else(|| issue("ambiguous"))?;
        if answers.insert(at, text.as_str()).is_some() {
            return Err(issue("duplicate"));
        }
    }
    Ok(answers)
}
