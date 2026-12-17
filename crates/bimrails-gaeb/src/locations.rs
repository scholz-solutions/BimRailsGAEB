//! Where findings are: the path and OZ of the element at a source offset.
//!
//! The parse that reads a document indexes every element once, so locating
//! a finding costs a binary search, a path needs no count of siblings, and
//! neither needs the text of the document again.

use crate::Diagnostic;
use roxmltree::Document as Xml;
use std::collections::HashMap;

const NONE: u32 = u32::MAX;

#[derive(Debug, Default)]
pub(crate) struct Locations {
    // Per element in document order.
    start: Vec<usize>,
    end: Vec<usize>,
    parent: Vec<u32>,
    // The local name, as an index into `names`.
    name: Vec<u32>,
    // The position among equally named siblings, 0 if it is the only one.
    position: Vec<u32>,
    names: Vec<Box<str>>,
    // The OZ parts of items, markup items and categories.
    numbering: HashMap<u32, Numbering>,
    // The ID attributes, without surrounding white space.
    ids: HashMap<u32, Box<str>>,
}

#[derive(Debug)]
struct Numbering {
    position: bool,
    part: Option<Box<str>>,
    index: Option<Box<str>>,
}

fn index(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(NONE)
}

impl Locations {
    /// Index the elements of a text. An unreadable text has none.
    #[cfg(feature = "libxml")]
    pub(crate) fn new(bytes: &[u8]) -> Self {
        std::str::from_utf8(bytes)
            .ok()
            .and_then(|text| Xml::parse(text).ok())
            .map_or_else(Self::default, |xml| Self::of(&xml))
    }

    /// Index the elements of a parsed document.
    pub(crate) fn of(xml: &Xml<'_>) -> Self {
        let mut out = Self::default();
        let mut ids = HashMap::new();
        let mut interned: HashMap<&str, u32> = HashMap::new();
        // The elements of each parent with each name, in order.
        let mut named: HashMap<(u32, Option<&str>, &str), Vec<u32>> = HashMap::new();
        for node in xml.descendants().filter(roxmltree::Node::is_element) {
            let me = index(out.start.len());
            ids.insert(node.id(), me);
            let parent = node
                .parent_element()
                .and_then(|p| ids.get(&p.id()).copied())
                .unwrap_or(NONE);
            let local = node.tag_name().name();
            let range = node.range();
            let name = *interned.entry(local).or_insert_with(|| {
                out.names.push(local.into());
                index(out.names.len().saturating_sub(1))
            });
            out.start.push(range.start);
            out.end.push(range.end);
            out.parent.push(parent);
            out.name.push(name);
            out.position.push(0);
            named
                .entry((parent, node.tag_name().namespace(), local))
                .or_default()
                .push(me);
            let numbering = match local {
                "Item" | "MarkupItem" => Some(Numbering {
                    position: true,
                    part: node.attribute("RNoPart").map(Into::into),
                    index: node.attribute("RNoIndex").map(Into::into),
                }),
                "BoQCtgy" => Some(Numbering {
                    position: false,
                    part: node.attribute("RNoPart").map(Into::into),
                    index: None,
                }),
                _ => None,
            };
            if let Some(numbering) = numbering {
                out.numbering.insert(me, numbering);
            }
            if let Some(id) = node.attribute("ID") {
                out.ids.insert(me, id.trim().into());
            }
        }
        for siblings in named.into_values().filter(|s| s.len() > 1) {
            for (n, &me) in siblings.iter().enumerate() {
                if let Some(slot) = out.position.get_mut(me as usize) {
                    *slot = index(n.saturating_add(1));
                }
            }
        }
        out
    }

    fn name(&self, me: u32) -> &str {
        self.name
            .get(me as usize)
            .and_then(|&name| self.names.get(name as usize))
            .map_or("", |name| name)
    }

    /// The nearest element with an ID at or above an element, and the steps
    /// from it down to the element by name and position among equally named
    /// siblings, from 0. Insertions elsewhere leave both as they are.
    pub(crate) fn anchor(&self, me: u32) -> (Option<&str>, Vec<(&str, u32)>) {
        let mut steps = Vec::new();
        let mut node = me;
        loop {
            if let Some(id) = self.ids.get(&node) {
                return (Some(id), steps);
            }
            let Some(parent) = self.parent(node) else {
                return (None, steps);
            };
            let position = self.position.get(node as usize).copied().unwrap_or(0);
            steps.push((self.name(node), position.saturating_sub(1)));
            node = parent;
        }
    }

    fn parent(&self, me: u32) -> Option<u32> {
        self.parent.get(me as usize).copied().filter(|&p| p != NONE)
    }

    // The innermost element whose markup holds the offset.
    fn holding(&self, offset: usize) -> Option<u32> {
        let last = self
            .start
            .partition_point(|&s| s <= offset)
            .checked_sub(1)?;
        let mut me = Some(index(last));
        while let Some(n) = me {
            if self.end.get(n as usize).is_some_and(|&end| offset < end) {
                return Some(n);
            }
            me = self.parent(n);
        }
        None
    }

    // A child of simple content, by its local name.
    fn child(&self, parent: u32, name: &str) -> Option<u32> {
        let first = parent.checked_add(1)?;
        let end = *self.end.get(parent as usize)?;
        (first..index(self.start.len()))
            .take_while(|&n| self.start.get(n as usize).is_some_and(|&s| s < end))
            .find(|&n| self.parent(n) == Some(parent) && self.name(n) == name)
    }

    /// The deepest element on a path below another one, such as
    /// `/BoQBody/Itemlist/Item[2]`, and the rest of the path it does not
    /// reach. A step `Name[1]` also names an only child.
    pub(crate) fn descend<'p>(&self, me: u32, below: &'p str) -> (u32, &'p str) {
        let mut node = me;
        let mut rest = below;
        while let Some(after) = rest.strip_prefix('/') {
            let step = after.split('/').next().unwrap_or_default();
            if step.starts_with('@') {
                break;
            }
            let (name, position) = match step.split_once('[') {
                Some((name, index)) => (
                    name,
                    index.trim_end_matches(']').parse().unwrap_or(u32::MAX),
                ),
                None => (step, 0),
            };
            let Some(first) = node.checked_add(1) else {
                break;
            };
            let Some(&end) = self.end.get(node as usize) else {
                break;
            };
            let found = (first..index(self.start.len()))
                .take_while(|&n| self.start.get(n as usize).is_some_and(|&s| s < end))
                .find(|&n| {
                    self.parent(n) == Some(node)
                        && self.name(n) == name
                        && self
                            .position
                            .get(n as usize)
                            .is_some_and(|&p| p == position || (position == 1 && p == 0))
                });
            let Some(found) = found else { break };
            node = found;
            rest = after.get(step.len()..).unwrap_or_default();
        }
        (node, rest)
    }

    /// Where the deepest element on a path below another one starts.
    pub(crate) fn start_below(&self, me: u32, below: &str) -> Option<usize> {
        let (node, _) = self.descend(me, below);
        self.start.get(node as usize).copied()
    }

    /// The element of a finding: the element read at the offset, or its child.
    pub(crate) fn element(&self, at: crate::At) -> Option<u32> {
        let node = self.holding(at.offset)?;
        Some(
            at.child
                .and_then(|name| self.child(node, name))
                .unwrap_or(node),
        )
    }

    pub(crate) fn path(&self, me: u32) -> String {
        let mut steps = Vec::new();
        let mut node = Some(me);
        while let Some(n) = node {
            steps.push(n);
            node = self.parent(n);
        }
        let mut out = String::new();
        for &n in steps.iter().rev() {
            out.push('/');
            out.push_str(self.name(n));
            if let Some(&position) = self.position.get(n as usize).filter(|&&p| p != 0) {
                out.push('[');
                out.push_str(&position.to_string());
                out.push(']');
            }
        }
        out
    }

    // GAEB tgItem and tgBoQCtgy: the OZ joins the RNoPart of the categories and
    // the item, and the RNoIndex of the item.
    pub(crate) fn oz(&self, me: u32) -> Option<String> {
        let mut parts: Vec<&str> = Vec::new();
        let mut position = false;
        let mut node = Some(me);
        while let Some(n) = node {
            if let Some(numbering) = self.numbering.get(&n) {
                position |= numbering.position;
                parts.extend(numbering.index.as_deref());
                parts.extend(numbering.part.as_deref());
            }
            node = self.parent(n);
        }
        (position || !parts.is_empty()).then_some(())?;
        parts.reverse();
        Some(parts.join("."))
    }
}

/// Findings at offsets of an indexed text, with the path and OZ of their
/// elements.
pub(crate) fn place<A: Into<crate::At>>(
    index: &Locations,
    findings: impl Iterator<Item = (A, &'static str, String)>,
) -> Vec<Diagnostic> {
    findings
        .map(|(at, code, message)| match index.element(at.into()) {
            Some(node) => Diagnostic::at(code, message, index.path(node), index.oz(node)),
            None => Diagnostic::unlocated(code, message),
        })
        .collect()
}

/// Findings at byte offsets of an XML text, with one parse of the text.
#[cfg(feature = "libxml")]
pub(crate) fn located<A: Into<crate::At>>(
    bytes: &[u8],
    findings: impl Iterator<Item = (A, &'static str, String)>,
) -> Vec<Diagnostic> {
    place(&Locations::new(bytes), findings)
}
