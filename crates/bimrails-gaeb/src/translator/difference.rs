use super::{Document, Node, parse};
use crate::{
    Diagnostic, Difference,
    difference::{self, Branch, Value},
};
use std::collections::HashMap;

#[derive(Clone, Copy)]
struct Element<'a> {
    node: Node<'a, 'a>,
    namespace: &'a str,
}

impl Element<'_> {
    fn qualified(self, ns: Option<&str>, name: &str) -> String {
        if ns == Some(self.namespace) {
            name.to_owned()
        } else {
            format!("{{{}}}{name}", ns.unwrap_or_default())
        }
    }
}

impl Branch for Element<'_> {
    fn identical(self, other: Self) -> bool {
        let a = self.node;
        let b = other.node;
        self.namespace == other.namespace
            && a.range().len() == b.range().len()
            && a.namespaces().eq(b.namespaces())
            && a.document().input_text()[a.range()] == b.document().input_text()[b.range()]
    }

    fn members(self) -> Vec<(String, Value<Self>)> {
        let mut entries = vec![];
        let mut counts = HashMap::new();
        let mut texts = 0;
        if self.node.parent_element().is_none() {
            entries.push(("namespace-uri()".into(), Value::Text(self.namespace.into())));
        }
        for attr in self.node.attributes() {
            let name = match attr.namespace() {
                Some(ns) => format!("@{{{ns}}}{}", attr.name()),
                None => format!("@{}", attr.name()),
            };
            entries.push((name, Value::Text(attr.value().into())));
        }
        for node in self.node.children() {
            if node.is_element() {
                let tag = node.tag_name();
                let key = self.qualified(tag.namespace(), tag.name());
                let index = counts.entry(key.clone()).or_insert(0usize);
                *index += 1;
                entries.push((
                    format!("{key}[{index}]"),
                    Value::Branch(Self { node, ..self }),
                ));
            } else if let Some(text) = node
                .text()
                .filter(|text| node.is_text() && !text.trim().is_empty())
            {
                texts += 1;
                entries.push((format!("text()[{texts}]"), Value::Text(text.into())));
            }
        }
        entries
    }
}

// At each depth only earlier siblings and the current element affect XPath indices.
fn text_path(names: &[&[u8]], levels: &[usize]) -> Option<String> {
    use std::fmt::Write;
    let mut path = String::new();
    let mut start = 0;
    for &end in levels {
        let siblings = names.get(start..end)?;
        let name = siblings.last()?;
        let index = siblings.iter().filter(|n| *n == name).count();
        write!(path, "/{}[{index}]", std::str::from_utf8(name).ok()?).ok()?;
        start = end;
    }
    path.push_str("/text()[1]");
    Some(path)
}

fn plain(bytes: &[u8]) -> Option<String> {
    let value = std::str::from_utf8(bytes).ok()?;
    (!value.trim().is_empty() && !value.contains(['<', '&', '\r'])).then(|| value.to_owned())
}

// Both documents are already well-formed. A shared opening tag, one plain text
// event and byte-identical closing tag through EOF prove there is no other edit.
fn text_change(source: &Document, right: &[u8]) -> Option<Difference> {
    use quick_xml::{Reader, events::Event};
    let left = source.as_bytes();
    let mismatch = left.iter().zip(right).position(|(a, b)| a != b)?;
    let mut reader = Reader::from_reader(left);
    let mut items = source.content.items().peekable();
    let mut names = Vec::new();
    let mut levels = Vec::new();
    let mut opened = false;
    loop {
        let start = left.len() - reader.get_ref().len();
        let event = reader.read_event().ok()?;
        let end = left.len() - reader.get_ref().len();
        if opened && end >= mismatch && matches!(event, Event::Text(_)) {
            let tail = &left[end..];
            let other_end = right.len().checked_sub(tail.len())?;
            if other_end < mismatch
                || right[other_end..] != *tail
                || !matches!(reader.read_event().ok()?, Event::End(_))
            {
                return None;
            }
            return Some(Difference {
                path: text_path(&names, &levels)?,
                before: Some(plain(&left[start..end])?),
                after: Some(plain(right.get(start..other_end)?)?),
            });
        }
        if end > mismatch {
            return None;
        }
        opened = matches!(event, Event::Start(_));
        match event {
            Event::Start(tag) | Event::Empty(tag) => {
                if tag.name().prefix().is_some()
                    || (!levels.is_empty() && tag.attributes_raw().contains("xmlns"))
                {
                    return None;
                }
                let name = tag.name().into_inner().as_bytes();
                names.push(&left[left.subslice_range(name)?]);
                let item = items.next_if(|item| item.offset == start && item.end <= mismatch);
                if opened {
                    levels.push(names.len());
                    // Both item boundaries came from the XML parser. Keep its closing
                    // tag so the reader still balances nesting and sibling indices.
                    if let Some(item) = item {
                        let close = left.get(..item.end)?.iter().rposition(|&b| b == b'<')?;
                        *reader.get_mut() = left.get(close..)?;
                    }
                }
            }
            Event::End(_) => names.truncate(levels.pop()?),
            Event::DocType(_) | Event::Eof => return None,
            _ => {}
        }
    }
}

impl Document {
    /// Compare attributes, nonblank text and empty elements by indexed path.
    /// Namespace prefixes, indentation, comments and processing instructions are ignored.
    ///
    /// # Errors
    /// Both documents must have an unambiguous GAEB identity.
    pub fn differences(&self, other: &Self) -> Result<Vec<Difference>, Diagnostic> {
        let a = self.identified()?;
        let b = other.identified()?;
        if self.as_bytes() == other.as_bytes() {
            return Ok(vec![]);
        }
        if a.namespace == b.namespace
            && let Some(change) = text_change(self, other.as_bytes())
        {
            return Ok(vec![change]);
        }
        let (left, right) = if self.as_bytes().len().min(other.as_bytes().len()) < 256 * 1024 {
            (parse(self.as_bytes())?, parse(other.as_bytes())?)
        } else {
            std::thread::scope(|scope| {
                let worker =
                    std::thread::Builder::new().spawn_scoped(scope, || parse(other.as_bytes()));
                let left = parse(self.as_bytes());
                let right = worker
                    .ok()
                    .and_then(|h| h.join().ok())
                    .unwrap_or_else(|| parse(other.as_bytes()));
                Ok::<_, Diagnostic>((left?, right?))
            })?
        };
        Ok(difference::compare(
            Element {
                node: left.root_element(),
                namespace: a.namespace,
            },
            Element {
                node: right.root_element(),
                namespace: b.namespace,
            },
        ))
    }
}
