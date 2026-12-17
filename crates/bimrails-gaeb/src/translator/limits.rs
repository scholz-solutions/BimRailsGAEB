//! Resource limits for untrusted input that the XML parser does not enforce.
//!
//! roxmltree 0.21 builds its tree without recursion and has no nesting limit.
//! Projections that follow ancestor chains would then cost time and memory
//! quadratic in the depth. libxml2 rejects the same documents for validation.

use super::Node;
use crate::Diagnostic;

/// Deepest accepted element nesting, counting the root element as level 1.
///
/// libxml2 refuses deeper documents unless `XML_PARSE_HUGE` is set
/// (`xmlParserMaxDepth`), so every document read here can also be validated.
/// GAEB nests at most a few bill levels; the bound leaves ample room for
/// headers, descriptions and formatted text.
pub(super) const MAX_DEPTH: usize = 256;

/// Return the first element nested deeper than [`MAX_DEPTH`], without recursion.
/// Visits elements in document order and keeps only the end offsets of the
/// open ancestors, so time is linear and memory is bounded by the limit.
pub(super) fn too_deep<'a, 'input>(root: Node<'a, 'input>) -> Option<Node<'a, 'input>> {
    let mut open: Vec<usize> = Vec::with_capacity(MAX_DEPTH);
    for node in root.descendants().filter(Node::is_element) {
        let range = node.range();
        while open.last().is_some_and(|&end| end <= range.start) {
            open.pop();
        }
        if open.len() >= MAX_DEPTH {
            return Some(node);
        }
        open.push(range.end);
    }
    None
}

// Like malformed XML, this is not a GAEB problem, so it has a parser position.
pub(super) fn depth_error(node: Node<'_, '_>) -> Diagnostic {
    let pos = node.document().text_pos_at(node.range().start);
    Diagnostic::new(
        "xml.depth",
        format!("element nesting exceeds {MAX_DEPTH} levels"),
        pos.row,
        pos.col,
    )
}

#[cfg(test)]
mod tests {
    use super::MAX_DEPTH;
    use crate::Document;

    fn nested(depth: usize) -> Vec<u8> {
        format!("{}{}", "<a>".repeat(depth), "</a>".repeat(depth)).into_bytes()
    }

    #[test]
    fn nesting_is_limited_without_recursion() {
        assert!(
            Document::read(&nested(MAX_DEPTH))
                .diagnostics()
                .iter()
                .all(|d| d.code != "xml.depth")
        );
        let deep = Document::read(&nested(MAX_DEPTH + 1));
        let error = deep.diagnostics().first().unwrap();
        assert_eq!(error.code, "xml.depth");
        assert!(deep.validation_source().is_none());
        let hostile = Document::read(&nested(1_000_000));
        assert_eq!(hostile.diagnostics().first().unwrap().code, "xml.depth");
    }
}
