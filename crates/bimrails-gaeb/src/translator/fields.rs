//! Element lookups and OZ readers shared by the translator modules.

use super::{Node, scalar};

pub(super) fn child<'a>(parent: Node<'a, 'a>, name: &str) -> Option<Node<'a, 'a>> {
    let ns = parent.tag_name().namespace()?;
    parent.children().find(|n| n.has_tag_name((ns, name)))
}

pub(super) fn text(parent: Node<'_, '_>, name: &str) -> Option<String> {
    child(parent, name).and_then(scalar)
}

// tgRNoPart, tgRNoIndex and xs:ID derive from xs:token and exclude internal whitespace.
// XSD 1.0 Part 2 §§3.3.8, 4.3.6. The source stays untouched.
pub(super) fn token(s: &str) -> &str {
    s.trim_matches([' ', '\n', '\r', '\t'])
}
