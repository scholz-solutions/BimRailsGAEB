//! Quantity determination documents and the evaluation of their REB rows into position quantities.
//! Follows REB-VB 23.003 in the 1979 and 2009 editions and rounds to three places only for output.

mod expression;
mod formula;
pub(crate) mod pair;
mod record;
use crate::{Decimal, PositionNumber};
use bigdecimal::{BigDecimal, RoundingMode};
use record::{Block, Line};
pub(crate) use record::{FieldIssue, field_issues};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

/// Quantity determination for a single bill position.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Measurement {
    /// Original item ID.
    pub id: String,
    /// Full position number.
    pub number: PositionNumber,
    /// Takeoff rows in REB address order.
    pub rows: Vec<Takeoff>,
    /// Quantity calculated from the rows, or the declared quantity if there are no rows.
    pub total: Option<crate::Number>,
    /// Quantity supplied by the issuer.
    pub stated: Option<Decimal>,
    /// Whether the result includes an estimate.
    pub estimated: bool,
}

/// One physical row. Multi-row computations return a value only on the final row.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Takeoff {
    /// All 80 characters, including reserved fields.
    pub row: String,
    /// Normalized sheet, line and index.
    pub address: String,
    /// Explanation or comment text.
    pub explanation: String,
    /// Unresolved image reference from a comment.
    pub image: Option<String>,
    /// Result before subtotaling, displayed to three places.
    pub value: Option<crate::Number>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Edition {
    Reb1979,
    Reb2009,
}

pub(crate) type Fields = BTreeMap<&'static str, (usize, String)>;

#[derive(Debug)]
/// Quantities recorded against bill positions.
pub struct QtyDeterm {
    pub(crate) at: usize,
    pub(crate) references: Fields,
    pub(crate) info_at: usize,
    pub(crate) method_at: Option<usize>,
    pub(crate) edition: Option<Edition>,
    pub(crate) levels: Option<Vec<crate::bill::Level>>,
    pub(crate) level_offsets: Vec<[usize; 4]>,
    pub(crate) entries: Vec<Entry>,
}

impl QtyDeterm {
    /// Declared quantities before evaluation of the takeoff records.
    pub fn lines(&self) -> impl ExactSizeIterator<Item = crate::Line<'_>> {
        self.entries.iter().map(|entry| crate::Line {
            id: Some(entry.id.as_str()),
            number: Some(&entry.number),
            quantity: entry.stated.as_ref(),
            unit_price: None,
            total: None,
            source: crate::Span(entry.at),
        })
    }

    /// Position numbers and declared quantities, before evaluating the takeoffs.
    pub fn quantities(&self) -> impl ExactSizeIterator<Item = (&PositionNumber, Option<&Decimal>)> {
        self.entries.iter().map(|e| (&e.number, e.stated.as_ref()))
    }
}

#[derive(Debug)]
pub(crate) struct Entry {
    pub at: usize,
    pub detail: Option<usize>,
    pub quantity: Option<usize>,
    pub assignments: Vec<(usize, String)>,
    pub key: Option<[u8; 14]>,
    pub id: String,
    pub number: PositionNumber,
    pub stated: Option<Decimal>,
    pub rows: Vec<(usize, String)>,
}

pub(crate) struct Fault(pub usize, pub &'static str);
type Result<T> = std::result::Result<T, Fault>;

// REB-VB 23.003 (2009) §2.2.5, REB-Allgemein §3.
pub(crate) fn address(text: &str) -> Option<String> {
    let s = text.trim_start();
    let [sheet @ .., letter, index] = s.as_bytes() else {
        return None;
    };
    if !(1..=4).contains(&sheet.len())
        || !sheet.iter().all(u8::is_ascii_digit)
        || !letter.is_ascii_alphabetic()
        || !index.is_ascii_digit()
    {
        return None;
    }
    Some(format!("{:0>6}", s.to_ascii_uppercase()))
}

struct Graph {
    edition: Edition,
    nodes: Vec<Node>,
    addresses: HashMap<String, usize>,
}

enum Task {
    Compute(Block, bool),
    Add(usize, usize),
}

struct Node {
    offset: usize,
    task: Task,
}

struct Value {
    amount: BigDecimal,
    estimate: bool,
}

#[derive(Default)]
struct Sums {
    subtotal: Option<usize>,
    position: Option<usize>,
    total: Option<usize>,
    index: Option<char>,
}

impl Graph {
    fn push(&mut self, task: Task, offset: usize) -> usize {
        let id = self.nodes.len();
        self.nodes.push(Node { offset, task });
        id
    }

    fn add(&mut self, sum: Option<usize>, term: usize, offset: usize) -> usize {
        sum.map_or(term, |a| self.push(Task::Add(a, term), offset))
    }

    // REB-VB 23.003 (2009) §§2.2.3–6. References to Z/P resolve to
    // the accumulated sum. The printed result still belongs to the row.
    fn append(&mut self, sums: &mut Sums, last: &Line, block: Block) -> usize {
        let at = last.offset;
        let id = self.push(Task::Compute(block, last.marker == 'S'), at);
        let mut target = id;
        if sums.index != Some(last.index) {
            sums.index = Some(last.index);
            sums.subtotal = None;
        }
        if last.marker != 'H' {
            let sub = self.add(sums.subtotal, id, at);
            let position = self.add(sums.position, id, at);
            sums.total = Some(self.add(sums.total, id, at));
            sums.subtotal = (!matches!(last.marker, 'P' | 'Z')).then_some(sub);
            sums.position = (last.marker != 'P').then_some(position);
            target = match last.marker {
                'Z' => sub,
                'P' => position,
                _ => id,
            };
        }
        // REB-VB 23.003 (2009) §4.1 p. 29. E stores an ordinary result in 1979.
        if self.edition == Edition::Reb2009 || matches!(last.marker, 'H' | 'E' | 'Z' | 'P') {
            self.addresses.insert(last.takeoff.address.clone(), target);
        }
        id
    }

    fn dependencies(&self, node: &Node) -> Result<Vec<usize>> {
        match &node.task {
            Task::Add(a, b) => Ok(vec![*a, *b]),
            Task::Compute(block, _) => block
                .targets()
                .into_iter()
                .map(|name| {
                    self.addresses
                        .get(name)
                        .copied()
                        .ok_or(Fault(node.offset, "unresolved REB address"))
                })
                .collect(),
        }
    }

    #[expect(
        clippy::arithmetic_side_effects,
        reason = "Adding two arbitrary precision quantities preserves the larger scale"
    )]
    fn value(&self, node: &Node, values: &[Option<Value>]) -> Option<Value> {
        let get = |key: usize| values.get(key)?.as_ref();
        match &node.task {
            Task::Add(a, b) => {
                let (a, b) = (get(*a)?, get(*b)?);
                Some(Value {
                    amount: &a.amount + &b.amount,
                    estimate: a.estimate || b.estimate,
                })
            }
            Task::Compute(block, estimated) => {
                let find = |key: &str| get(*self.addresses.get(key)?);
                let estimate = *estimated
                    || block
                        .targets()
                        .iter()
                        .any(|key| find(key).is_some_and(|v| v.estimate));
                let amount = block.result(|key| Some(find(key)?.amount.clone()))?;
                if amount.digits() > 4096 || amount.fractional_digit_count().unsigned_abs() > 4096 {
                    return None;
                }
                // REB-VB 23.003 (2009) §§2.4, 4.1 pp. 29–30 leaves precision of
                // stored 1979 results open. Follow MWM, Das Freie REB Buch (2019) §2.7.
                let amount = match self.edition {
                    Edition::Reb1979 => amount.with_scale_round(3, RoundingMode::HalfUp),
                    Edition::Reb2009 => amount,
                };
                Some(Value { amount, estimate })
            }
        }
    }

    // Forward references can cross positions. Topological evaluation avoids
    // recursion on arbitrarily long chains and rejects circular dependencies.
    #[expect(
        clippy::arithmetic_side_effects,
        clippy::indexing_slicing,
        reason = "Edges reference existing nodes, each edge increments one pending count and releases it once"
    )]
    fn evaluate(&self) -> Result<Vec<Value>> {
        let mut users = vec![Vec::new(); self.nodes.len()];
        let mut pending = vec![];
        let mut ready = VecDeque::new();
        for (i, node) in self.nodes.iter().enumerate() {
            let deps = self.dependencies(node)?;
            if deps.is_empty() {
                ready.push_back(i);
            }
            pending.push(deps.len());
            for d in deps {
                users[d].push(i);
            }
        }
        let mut results: Vec<_> = self.nodes.iter().map(|_| None).collect();
        while let Some(i) = ready.pop_front() {
            let node = &self.nodes[i];
            results[i] = Some(
                self.value(node, &results)
                    .ok_or(Fault(node.offset, "invalid REB calculation"))?,
            );
            for &user in &users[i] {
                pending[user] -= 1;
                if pending[user] == 0 {
                    ready.push_back(user);
                }
            }
        }
        results
            .into_iter()
            .zip(&self.nodes)
            .map(|(value, node)| value.ok_or(Fault(node.offset, "circular REB reference")))
            .collect()
    }
}

struct Prepared {
    item: Measurement,
    outputs: Vec<(usize, usize)>,
    total: Option<usize>,
}

fn prepare(source: &Entry, graph: &mut Graph, seen: &mut HashSet<String>) -> Result<Prepared> {
    let mut lines = vec![];
    for (at, raw) in &source.rows {
        let at = *at;
        let line =
            Line::read(at, raw.clone(), graph.edition).ok_or(Fault(at, "invalid REB row"))?;
        if !seen.insert(line.takeoff.address.clone()) {
            return Err(Fault(at, "duplicate REB address"));
        }
        lines.push(line);
    }
    lines.sort_by(|a, b| a.takeoff.address.cmp(&b.takeoff.address));
    let mut sums = Sums::default();
    let mut outputs = vec![];
    let mut start = 0;
    for (i, line) in lines.iter().enumerate() {
        if !line.last() {
            continue;
        }
        if line.marker == '*' && start == i {
            start = i.saturating_add(1);
            continue;
        }
        let block = lines
            .get(start..=i)
            .and_then(|block| Block::read(block, graph.edition))
            .ok_or(Fault(line.offset, "invalid REB formula or continuation"))?;
        // REB-VB 23.003 (2009) §4.1 p. 29: only lower OZ or earlier address.
        if graph.edition == Edition::Reb1979
            && block
                .targets()
                .iter()
                .any(|key| !graph.addresses.contains_key(*key))
        {
            return Err(Fault(line.offset, "expected previously stored REB result"));
        }
        let output = graph.append(&mut sums, line, block);
        outputs.push((i, output));
        start = i.saturating_add(1);
    }
    if let Some(line) = lines.get(start) {
        return Err(Fault(line.offset, "unfinished REB formula"));
    }
    let item = Measurement {
        id: source.id.clone(),
        number: source.number.clone(),
        rows: lines.into_iter().map(|l| l.takeoff).collect(),
        total: None,
        stated: source.stated.clone(),
        estimated: false,
    };
    Ok(Prepared {
        item,
        outputs,
        total: sums.total,
    })
}

impl Prepared {
    #[expect(
        clippy::indexing_slicing,
        reason = "Row indices come from the same takeoff and evaluation returns one value per node"
    )]
    fn finish(mut self, values: &[Value]) -> Measurement {
        // REB-VB 23.003 (2009) §2.4 and GAEB §7.3. Only round for output.
        let display =
            |i: usize| crate::Number(values[i].amount.with_scale_round(3, RoundingMode::HalfUp));
        for (row, index) in self.outputs {
            self.item.rows[row].value = Some(display(index));
        }
        if let Some(index) = self.total {
            self.item.total = Some(display(index));
            self.item.estimated = values[index].estimate;
        } else if self.item.rows.is_empty() {
            self.item.total = self.item.stated.as_ref().map(|d| d.number().clone());
        }
        self.item
    }
}

pub(crate) fn calculate(sources: &[Entry], edition: Edition) -> Result<Vec<Measurement>> {
    let mut graph = Graph {
        edition,
        nodes: vec![],
        addresses: HashMap::new(),
    };
    let mut seen = HashSet::new();
    let mut ordered: Vec<_> = sources.iter().enumerate().collect();
    if edition == Edition::Reb1979 {
        ordered.sort_by_key(|(_, source)| source.key);
    }
    let mut items = ordered
        .into_iter()
        .map(|(i, s)| Ok((i, prepare(s, &mut graph, &mut seen)?)))
        .collect::<Result<Vec<_>>>()?;
    if edition == Edition::Reb1979 {
        items.sort_by_key(|(i, _)| *i);
    }
    let values = graph.evaluate()?;
    Ok(items.into_iter().map(|(_, p)| p.finish(&values)).collect())
}
