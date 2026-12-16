//! Finds the insertion point at the end of an element and wraps inserted markup.
//! An entry appended to a bill or category gets a `BoQBody` or `Itemlist` when the parent has none.

use super::{Diagnostic, Node, error, scoped};
use crate::translator::fields::child;
use std::ops::Range;

pub(super) fn destination<'a>(node: Node<'a, 'a>, ns: &str) -> Result<Node<'a, 'a>, Diagnostic> {
    if node.has_tag_name((ns, "BoQ")) || node.has_tag_name((ns, "BoQCtgy")) {
        Ok(node)
    } else {
        Err(error(node, "edit.kind", "expected a bill or category"))
    }
}

#[expect(
    clippy::arithmetic_side_effects,
    reason = "The closing delimiter is matched within this node before converting to document offsets"
)]
pub(in crate::translator) fn at_end(
    node: Node<'_, '_>,
    value: String,
) -> Result<(Range<usize>, String), Diagnostic> {
    let range = node.range();
    let raw = crate::translator::raw(node);
    if raw.ends_with("/>") {
        let name = raw
            .trim_start_matches('<')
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
pub(super) fn addition(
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
        let raw = crate::translator::raw(list);
        let mut reader = quick_xml::Reader::from_str(raw);
        reader
            .read_event()
            .map_err(|e| error(list, "edit.kind", &e.to_string()))?;
        let tail = std::str::from_utf8(reader.get_ref())
            .map_err(|e| error(list, "edit.kind", &e.to_string()))?;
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
