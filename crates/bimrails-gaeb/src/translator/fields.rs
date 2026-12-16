//! Element lookups and OZ readers shared by the translator modules.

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

// GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1: an OZ has at most five levels including
// the lot and at most 14 characters, so no numbered position lies below more
// than 13 categories. Every position copies its ancestors' parts, so deeper
// nesting would cost memory quadratic in the depth. The bound leaves room for
// the `oz.depth` rule to report moderately over-nested bills.
const MAX_CATEGORY_DEPTH: usize = 16;

pub(super) fn categories(node: Node<'_, '_>, ns: &str) -> Result<Vec<String>, Diagnostic> {
    let mut parts = node
        .ancestors()
        .filter(|n| n.has_tag_name((ns, "BoQCtgy")))
        .take(MAX_CATEGORY_DEPTH.saturating_add(1))
        .map(part)
        .collect::<Result<Vec<_>, _>>()?;
    if parts.len() > MAX_CATEGORY_DEPTH {
        return Err(error(
            node,
            "gaeb.depth",
            &format!("more than {MAX_CATEGORY_DEPTH} nested categories"),
        ));
    }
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
