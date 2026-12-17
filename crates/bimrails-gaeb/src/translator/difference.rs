//! Compares two GAEB documents element by element along indexed paths.

use super::{Document, Node, parse_written};
use crate::{
    Difference,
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
            && super::raw(a) == super::raw(b)
    }

    fn members(self) -> Vec<(String, Value<Self>)> {
        let mut entries = vec![];
        let mut counts = HashMap::new();
        let mut texts = 0usize;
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
                *index = index.saturating_add(1);
                entries.push((
                    format!("{key}[{index}]"),
                    Value::Branch(Self { node, ..self }),
                ));
            } else if let Some(text) = node
                .text()
                // Blank as Canonical XML 2.0 trims it: XML whitespace only.
                .filter(|text| {
                    node.is_text() && !text.trim_matches([' ', '\t', '\r', '\n']).is_empty()
                })
            {
                texts = texts.saturating_add(1);
                entries.push((format!("text()[{texts}]"), Value::Text(text.into())));
            }
        }
        entries
    }
}

impl Document {
    /// Compare attributes, nonblank text and empty elements by indexed path.
    /// Namespace prefixes, indentation, comments and processing instructions are ignored.
    ///
    /// # Errors
    /// Both documents must have an unambiguous GAEB identity.
    pub fn differences(&self, other: &Self) -> Result<Vec<Difference>, crate::Error> {
        let a = self.identified()?;
        let b = other.identified()?;
        if self.xml_bytes() == other.xml_bytes() {
            return Ok(vec![]);
        }
        let (left, right) = if self.xml_bytes().len().min(other.xml_bytes().len()) < 256 * 1024 {
            (parse_written(self)?, parse_written(other)?)
        } else {
            let (left, right) =
                super::parallel::both(|| parse_written(self), || parse_written(other));
            (left?, right?)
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
