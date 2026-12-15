use super::{
    Diagnostic, Document, Edit, Node, SchemaValidator, error, fragment, parse, scoped, target,
    unique,
};
use crate::translator::fields::child;
use std::ops::Range;

fn destination<'a>(root: Node<'a, 'a>, id: &str, ns: &str) -> Result<Node<'a, 'a>, Diagnostic> {
    let node = unique(root, id)?;
    if node.has_tag_name((ns, "BoQ")) || node.has_tag_name((ns, "BoQCtgy")) {
        Ok(node)
    } else {
        Err(error(node, "edit.kind", "expected a bill or category"))
    }
}

pub(in crate::translator) fn at_end(
    node: Node<'_, '_>,
    value: String,
) -> Result<(Range<usize>, String), Diagnostic> {
    let range = node.range();
    let raw = &node.document().input_text()[range.clone()];
    if raw.ends_with("/>") {
        let name = raw[1..]
            .split([' ', '\r', '\t', '\n', '/'])
            .next()
            .unwrap_or_default();
        return Ok((range.end - 2..range.end, format!(">{value}</{name}>")));
    }
    let end = range.start
        + raw
            .rfind("</")
            .ok_or_else(|| error(node, "edit.kind", "missing end tag"))?;
    Ok((end..end, value))
}

pub(in crate::translator) fn wrap(node: Node<'_, '_>, name: &str, content: &str) -> String {
    let ns = node.tag_name().namespace().unwrap_or_default();
    if node.default_namespace() == Some(ns) {
        format!("<{name}>{content}</{name}>")
    } else {
        format!(r#"<{name} xmlns="{ns}">{content}</{name}>"#)
    }
}

// tgBoQBody chooses between subcategories and one Itemlist, never both.
fn addition(
    parent: Node<'_, '_>,
    container: &str,
    value: &str,
    origin: Option<Node<'_, '_>>,
) -> Result<(Range<usize>, String), Diagnostic> {
    let category = container == "BoQBody";
    let body = child(parent, "BoQBody");
    let list = body.and_then(|b| child(b, "Itemlist"));
    let destination = if category { body } else { list };
    let scope = destination.or(body).unwrap_or(parent);
    let needs_container = destination.is_none() || container == "MastAgrItems";
    let content = scoped(value, scope, origin, needs_container);
    let wrapper;
    let value = if container == "MastAgrItems" {
        wrapper = wrap(scope, container, &content);
        wrapper.as_str()
    } else {
        content.as_ref()
    };
    if let Some(list) = list {
        if !category {
            return at_end(list, value.into());
        }
        if list.children().any(|n| n.is_element()) {
            return Err(error(
                list,
                "edit.kind",
                "category cannot coexist with an item list",
            ));
        }
        // Adjacent text and CDATA may share a node with only the first token's range.
        let raw = &list.document().input_text()[list.range()];
        let mut reader = quick_xml::Reader::from_str(raw);
        reader
            .read_event()
            .map_err(|e| error(list, "edit.kind", &e.to_string()))?;
        let tail = &raw[raw.len() - reader.get_ref().len()..];
        let inner = tail.rsplit_once("</").map_or("", |(content, _)| content);
        return Ok((list.range(), format!("{inner}{value}")));
    }
    let text = match (body, category) {
        (Some(body), true) => return at_end(body, value.into()),
        (Some(body), false) => return at_end(body, wrap(body, "Itemlist", value)),
        (None, true) => wrap(parent, "BoQBody", value),
        (None, false) => wrap(parent, "BoQBody", &format!("<Itemlist>{value}</Itemlist>")),
    };
    // tgBoQCtgy permits an absent body before totals and bid details.
    if let Some(after) = parent.children().find(|n| {
        matches!(
            n.tag_name().name(),
            "Totals" | "AlterBidStatus" | "BidUpDownReq" | "BidUpDownPct" | "LotGrp"
        )
    }) {
        let offset = after.range().start;
        Ok((offset..offset, text))
    } else {
        at_end(parent, text)
    }
}

impl Document {
    /// Append one XML position or category to the given bill or category.
    ///
    /// # Errors
    /// Rejects invalid destinations, fragments and resulting bills.
    pub fn append(
        &self,
        schema: &dyn SchemaValidator,
        parent_id: &str,
        fragment_bytes: &[u8],
    ) -> Result<Self, Diagnostic> {
        let ns = self.editable_namespace()?;
        let xml = parse(self)?;
        let parent = destination(xml.root_element(), parent_id, ns)?;
        let (text, container) = fragment(fragment_bytes, ns, None)?;
        let (range, value) = addition(parent, container, text, None)?;
        self.accept_edit(
            schema,
            vec![Edit {
                range,
                value: &value,
            }],
        )
    }

    /// Move a position or category to the end of a bill or category, retaining its OZ part.
    ///
    /// # Errors
    /// Rejects cyclic moves, invalid destinations and invalid resulting bills.
    pub fn move_to(
        &self,
        schema: &dyn SchemaValidator,
        id: &str,
        parent_id: &str,
    ) -> Result<Self, Diagnostic> {
        let ns = self.editable_namespace()?;
        let xml = parse(self)?;
        let root = xml.root_element();
        let node = target(root, id, ns)?;
        let parent = destination(root, parent_id, ns)?;
        if parent.ancestors().any(|n| n == node) {
            return Err(error(
                node,
                "edit.move",
                "destination lies inside the moved subtree",
            ));
        }
        let text = &xml.input_text()[node.range()];
        let container = node
            .parent_element()
            .ok_or_else(|| error(node, "edit.kind", "missing parent"))?;
        let (range, value) = addition(parent, container.tag_name().name(), text, Some(node))?;
        self.accept_edit(
            schema,
            vec![
                Edit {
                    range: node.range(),
                    value: "",
                },
                Edit {
                    range,
                    value: &value,
                },
            ],
        )
    }
}
