//! Path-by-path comparison of the character data in two GAEB element trees.
//! The translator supplies both trees through `Branch`; this module does not parse XML.

use std::collections::HashMap;

/// One changed value. The two sides retain their spelling, including decimal scale.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Difference {
    /// Path with one-based indices for siblings of the same name.
    pub path: String,
    /// Original character data. Absent for additions.
    pub before: Option<String>,
    /// New character data. Absent for removals.
    pub after: Option<String>,
}

pub(crate) enum Value<N> {
    Branch(N),
    Text(String),
}

/// Return unique path segments relative to this element, in document order.
/// An empty sequence represents an empty element.
pub(crate) trait Branch: Copy {
    /// True only if the entire subtree has identical content and namespace bindings.
    fn identical(self, other: Self) -> bool;

    fn members(self) -> Vec<(String, Value<Self>)>;
}

type Side<N> = Option<Value<N>>;

fn children<N: Branch>(node: Option<&Value<N>>) -> Vec<(String, Value<N>)> {
    match node {
        Some(Value::Branch(n)) => n.members(),
        _ => vec![],
    }
}

fn leaf<N>(side: Side<N>) -> Option<String> {
    match side {
        Some(Value::Text(t)) => Some(t),
        Some(Value::Branch(_)) => Some(String::new()),
        None => None,
    }
}

pub(crate) fn compare<N: Branch>(left: N, right: N) -> Vec<Difference> {
    let mut path = String::new();
    let mut stack = vec![(
        0,
        "GAEB[1]".to_owned(),
        Some(Value::Branch(left)),
        Some(Value::Branch(right)),
    )];
    let mut output = vec![];
    while let Some((base, segment, before, after)) = stack.pop() {
        path.truncate(base);
        path.push('/');
        path.push_str(&segment);
        if let (Some(Value::Branch(a)), Some(Value::Branch(b))) = (&before, &after)
            && a.identical(*b)
        {
            continue;
        }
        let old = children(before.as_ref());
        let new = children(after.as_ref());
        if old.is_empty() && new.is_empty() {
            let (before, after) = (leaf(before), leaf(after));
            if before != after {
                output.push(Difference {
                    path: path.clone(),
                    before,
                    after,
                });
            }
            continue;
        }
        if before.is_some() && old.is_empty() {
            output.push(Difference {
                path: path.clone(),
                before: leaf(before),
                after: None,
            });
        }
        if after.is_some() && new.is_empty() {
            output.push(Difference {
                path: path.clone(),
                before: None,
                after: leaf(after),
            });
        }
        if old.len() == new.len() && old.iter().zip(&new).all(|(a, b)| a.0 == b.0) {
            stack.extend(
                old.into_iter()
                    .zip(new)
                    .map(|((k, a), (_, b))| (path.len(), k, Some(a), Some(b))),
            );
            continue;
        }
        let mut next: HashMap<_, _> = new.into_iter().collect();
        for (key, value) in old {
            let other = next.remove(&key);
            stack.push((path.len(), key, Some(value), other));
        }
        for (key, value) in next {
            stack.push((path.len(), key, None, Some(value)));
        }
    }
    output.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    output
}
