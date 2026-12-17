//! Resource limits for untrusted input that the XML parser does not enforce.
//!
//! roxmltree 0.21 builds its tree without recursion and has no nesting limit.
//! Projections that follow ancestor chains would then cost time and memory
//! quadratic in the depth. libxml2 rejects the same documents for validation.
//! The limit is checked on the text, before the parser allocates a tree.

use crate::Diagnostic;

/// Deepest accepted element nesting, counting the root element as level 1.
///
/// libxml2 refuses deeper documents unless `XML_PARSE_HUGE` is set
/// (`xmlParserMaxDepth`), so every document read here can also be validated.
/// GAEB nests at most a few bill levels; the bound leaves ample room for
/// headers, descriptions and formatted text.
pub(super) const MAX_DEPTH: usize = 256;

/// The byte offset of the first start tag nested deeper than [`MAX_DEPTH`].
///
/// This runs on the text before the parser builds anything, so a hostile
/// file costs one pass and no memory. It only tells tags from comments,
/// CDATA sections, processing instructions and declarations; whether the
/// text is well-formed is the parser's business.
pub(super) fn too_deep(text: &str) -> Option<usize> {
    let mut depth = 0_usize;
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        let tag = rest.get(start..)?;
        let at = text.len().saturating_sub(tag.len());
        let skip = |end: &str| tag.find(end).map(|i| i.saturating_add(end.len()));
        let len = if tag.starts_with("<!--") {
            skip("-->")
        } else if tag.starts_with("<![CDATA[") {
            skip("]]>")
        } else if tag.starts_with("<?") {
            skip("?>")
        } else if tag.starts_with("<!") {
            skip(">")
        } else if tag.starts_with("</") {
            depth = depth.saturating_sub(1);
            skip(">")
        } else {
            let (len, empty) = start_tag(tag)?;
            if depth >= MAX_DEPTH {
                return Some(at);
            }
            if !empty {
                depth = depth.saturating_add(1);
            }
            Some(len)
        };
        rest = tag.get(len?..)?;
    }
    None
}

// The length of a start tag and whether it is an empty-element tag. A `>`
// inside a quoted attribute value does not end the tag.
fn start_tag(tag: &str) -> Option<(usize, bool)> {
    let mut quote = None;
    let mut previous = b'<';
    for (i, &byte) in tag.as_bytes().iter().enumerate() {
        if let Some(q) = quote {
            if byte == q {
                quote = None;
            }
        } else if byte == b'"' || byte == b'\'' {
            quote = Some(byte);
        } else if byte == b'>' {
            return Some((i.saturating_add(1), previous == b'/'));
        }
        previous = byte;
    }
    None
}

// Like malformed XML, this is not a GAEB problem, so it has a parser position.
pub(super) fn depth_error(text: &str, offset: usize) -> Diagnostic {
    let before = text.get(..offset).unwrap_or_default();
    let line = before.matches('\n').count().saturating_add(1);
    let column = before
        .rsplit('\n')
        .next()
        .unwrap_or_default()
        .chars()
        .count()
        .saturating_add(1);
    Diagnostic::new(
        "xml.depth",
        format!("element nesting exceeds {MAX_DEPTH} levels"),
        u32::try_from(line).unwrap_or(u32::MAX),
        u32::try_from(column).unwrap_or(u32::MAX),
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
        // Tags in comments, CDATA and attribute values do not nest.
        let flat = format!(
            "<a x=\"{0}\"><!--{0}--><![CDATA[{0}]]>{1}</a>",
            "<b>".repeat(MAX_DEPTH),
            "<c/>".repeat(MAX_DEPTH)
        );
        assert_eq!(super::too_deep(&flat.replace("x=\"<", "x=\"&lt;")), None);
        assert_eq!(super::too_deep(&flat), None);
        let empty = format!(
            "{}<b/>{}",
            "<a>".repeat(MAX_DEPTH),
            "</a>".repeat(MAX_DEPTH)
        );
        assert_eq!(super::too_deep(&empty), Some(MAX_DEPTH * 3));
    }
}
