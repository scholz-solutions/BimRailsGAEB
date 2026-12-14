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
