use super::{Diagnostic, Node, container, error, escape, renumber, token};
use std::sync::Arc;

/// A detached GAEB category or position. The target profile is checked on insertion.
#[derive(Clone, Debug)]
pub struct BillEntry {
    id: String,
    name: String,
    namespace: Option<String>,
    parent: &'static str,
    xml: Arc<str>,
}

impl BillEntry {
    /// Import one UTF-8 entry, including extension fields.
    ///
    /// # Errors
    /// Requires a single position or category with an ID.
    pub fn read(bytes: &[u8]) -> Result<Self, crate::Error> {
        Self::parse(bytes, None).map_err(Into::into)
    }

    pub(super) fn parse(
        bytes: &[u8],
        identity: Option<(&str, &str, Option<&str>)>,
    ) -> Result<Self, Diagnostic> {
        let xml = crate::translator::parse_bytes(bytes, None)?;
        let root = xml.root_element();
        let tag = root.tag_name();
        let src = xml.input_text();
        let parent = container(tag.name())
            .filter(|_| src.trim() == crate::translator::raw(root))
            .ok_or_else(|| {
                error(
                    root,
                    "edit.fragment",
                    "expected one GAEB position or category",
                )
            })?;
        let key = root
            .attribute_node("ID")
            .ok_or_else(|| error(root, "edit.id", "missing ID"))?;
        let mut text = src.to_owned();
        let mut id = token(key.value());
        if let Some((new, part, index)) = identity {
            let mut changes = Vec::new();
            renumber(root, part, index, &mut changes)?;
            id = token(new);
            if id != token(key.value()) {
                changes.push((key.range_value(), escape(id).into_owned()));
            }
            changes.sort_by_key(|(r, _)| std::cmp::Reverse(r.start));
            for (range, value) in changes {
                if text.get(range.clone()).is_none() {
                    return Err(error(root, "edit.fragment", "invalid attribute range"));
                }
                text.replace_range(range, &value);
            }
        }
        Ok(Self {
            id: id.into(),
            name: tag.name().into(),
            namespace: tag.namespace().map(str::to_owned),
            parent,
            xml: text.into(),
        })
    }

    pub(super) fn for_target(
        &self,
        ns: &str,
        node: Node<'_, '_>,
        replace: bool,
    ) -> Result<(&str, &'static str), Diagnostic> {
        if self.namespace.as_deref().is_some_and(|uri| uri != ns) {
            return Err(error(
                node,
                "edit.fragment",
                "entry belongs to a different namespace",
            ));
        }
        if replace
            && (node.attribute("ID").map(token) != Some(&self.id)
                || node.tag_name().name() != self.name)
        {
            return Err(error(
                node,
                "edit.kind",
                "replacement must keep the ID and element kind",
            ));
        }
        Ok((&self.xml, self.parent))
    }
}
