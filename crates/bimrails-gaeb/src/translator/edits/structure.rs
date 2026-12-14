use super::super::{
    Document, Node,
    award::{child, text},
    error, parse,
};
use crate::{
    Diagnostic,
    structure::{self, Fault, Scope, Structure},
};
use std::collections::HashMap;

fn reference(node: Node<'_, '_>, ids: &HashMap<&str, Node<'_, '_>>) -> Result<(), Diagnostic> {
    let target = node
        .attribute("IDRef")
        .and_then(|id| ids.get(id.trim()))
        .copied()
        .ok_or_else(|| {
            error(
                node,
                "edit.reference",
                "missing target in this BoQ (GAEB Lib IDRef)",
            )
        })?;
    let before = target.range().start < node.range().start;
    let kind = target.tag_name().name();
    match node.tag_name().name() {
        "RefPerfNo" => structure::performance(kind == "PerfDescr", before),
        "RefRNo" => {
            let item = node
                .parent_element()
                .ok_or_else(|| error(node, "edit.reference", "missing Item"))?;
            structure::repetition(
                kind == "Item" && text(target, "RefDescr").as_deref() == Some("Ref"),
                before,
                text(item, "QU").as_deref(),
                text(target, "QU").as_deref(),
            )
        }
        "RefItem" if kind != "Item" => Err(Fault(
            "edit.reference",
            "GAEB Lib MarkupSubQty/RefItem must reference an Item",
        )),
        _ => Ok(()),
    }
    .map_err(|Fault(code, msg)| error(node, code, msg))
}

fn number<T: std::str::FromStr>(node: Node<'_, '_>, name: &str) -> Option<T> {
    text(node, name)?.trim().parse().ok()
}

fn check_bill(bill: Node<'_, '_>, ns: &str) -> Result<(), Diagnostic> {
    let levels = child(bill, "BoQInfo")
        .into_iter()
        .flat_map(|info| info.children())
        .filter(|n| {
            n.has_tag_name((ns, "BoQBkdn"))
                && matches!(text(*n, "Type").as_deref(), Some("Lot" | "BoQLevel"))
        })
        .count();
    let mut layout = Structure::default();
    let mut ids = HashMap::new();
    for node in bill
        .descendants()
        .filter(|n| n.tag_name().namespace() == Some(ns))
    {
        if let Some(id) = node.attribute("ID") {
            ids.insert(id.trim(), node);
        }
        let result = match node.tag_name().name() {
            "BoQCtgy" => {
                let depth = node
                    .ancestors()
                    .filter(|n| n.has_tag_name((ns, "BoQCtgy")))
                    .count();
                if depth > levels {
                    return Err(error(
                        node,
                        "oz.depth",
                        "exceeds BoQBkdn levels (GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1)",
                    ));
                }
                layout.alternative(
                    Scope::Category(depth),
                    number(node, "ALNBGroupNo"),
                    number(node, "ALNBSerNo"),
                )
            }
            "Item" | "MarkupItem" => {
                let parent = node
                    .parent_element()
                    .ok_or_else(|| error(node, "edit.kind", "missing Itemlist"))?;
                layout.alternative(
                    Scope::Position(parent.range().start),
                    number(node, "ALNGroupNo"),
                    number(node, "ALNSerNo"),
                )
            }
            "PerfDescr" => layout.description(number(node, "PerfNo").unwrap_or(u32::MAX)),
            _ => continue,
        };
        result.map_err(|Fault(code, msg)| error(node, code, msg))?;
    }
    layout
        .complete()
        .map_err(|Fault(code, msg)| error(bill, code, msg))?;
    for node in bill.descendants().filter(|n| {
        n.tag_name().namespace() == Some(ns)
            && matches!(n.tag_name().name(), "RefItem" | "RefRNo" | "RefPerfNo")
    }) {
        reference(node, &ids)?;
    }
    Ok(())
}

pub(super) fn check(doc: &Document) -> Result<(), Diagnostic> {
    let ns = doc.identified()?.namespace;
    let xml = parse(doc.as_bytes())?;
    for bill in xml
        .root_element()
        .children()
        .filter(|n| n.has_tag_name((ns, "Award")))
        .flat_map(|a| a.children().filter(|n| n.has_tag_name((ns, "BoQ"))))
    {
        check_bill(bill, ns)?;
    }
    Ok(())
}
