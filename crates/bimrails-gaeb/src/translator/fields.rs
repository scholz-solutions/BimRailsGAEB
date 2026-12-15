use super::{Node, error, scalar};
use crate::{Diagnostic, PositionNumber};

pub(super) fn child<'a>(parent: Node<'a, 'a>, name: &str) -> Option<Node<'a, 'a>> {
    let ns = parent.tag_name().namespace()?;
    parent.children().find(|n| n.has_tag_name((ns, name)))
}

pub(super) fn text(parent: Node<'_, '_>, name: &str) -> Option<String> {
    child(parent, name).and_then(scalar)
}

pub(super) fn change_number(node: Node<'_, '_>) -> Option<u16> {
    text(node, "CONo")?.trim().parse().ok()
}

pub(super) fn supplement_number(node: Node<'_, '_>) -> Option<crate::bill::SupplementNumber> {
    change_number(node).and_then(crate::bill::SupplementNumber::new)
}

pub(super) fn required<'a>(parent: Node<'a, 'a>, name: &str) -> Result<Node<'a, 'a>, Diagnostic> {
    child(parent, name).ok_or_else(|| error(parent, "gaeb.missing", &format!("missing {name}")))
}

// tgRNoPart, tgRNoIndex and xs:ID derive from xs:token and exclude internal whitespace.
// XSD 1.0 Part 2 §§3.3.8, 4.3.6. The source stays untouched.
pub(super) fn token(s: &str) -> &str {
    s.trim_matches([' ', '\n', '\r', '\t'])
}

fn part(node: Node<'_, '_>) -> Result<String, Diagnostic> {
    node.attribute("RNoPart")
        .map(token)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| error(node, "gaeb.missing", "missing RNoPart"))
}

pub(super) fn categories(node: Node<'_, '_>, ns: &str) -> Result<Vec<String>, Diagnostic> {
    let mut parts = node
        .ancestors()
        .filter(|n| n.has_tag_name((ns, "BoQCtgy")))
        .map(part)
        .collect::<Result<Vec<_>, _>>()?;
    parts.reverse();
    Ok(parts)
}

pub(super) fn position_number(node: Node<'_, '_>, ns: &str) -> Result<PositionNumber, Diagnostic> {
    Ok(PositionNumber {
        categories: categories(node, ns)?,
        item: part(node)?,
        index: node.attribute("RNoIndex").map(token).map(str::to_owned),
    })
}
