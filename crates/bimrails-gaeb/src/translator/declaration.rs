//! Checks the version, encoding and standalone values of the XML declaration.
//! XML 1.0 §§2.8–2.9, 4.3.3. It also hides a valid declaration from roxmltree
//! without shifting byte offsets or line endings.

use super::utf16::Order;
use crate::Diagnostic;
use std::sync::Arc;

// The UTF-8 reader can also decode the ASCII subset of these encodings.
fn compatible(name: &str, body: &str) -> bool {
    name.eq_ignore_ascii_case("UTF-8")
        || (["US-ASCII", "ASCII", "ISO-8859-1", "Latin1"]
            .iter()
            .any(|enc| name.eq_ignore_ascii_case(enc))
            && body.is_ascii())
}

// XML 1.0 [24]–[25], [80], [32]: `name S? = S? quoted value`, separated by
// whitespace. Stops at the first malformed pair; roxmltree reports the syntax.
fn pseudo_attributes(mut rest: &str) -> impl Iterator<Item = (&str, &str)> {
    std::iter::from_fn(move || {
        let text = rest.trim_start_matches([' ', '\t', '\n', '\r']);
        let (name, tail) = text.split_once('=')?;
        let name = name.trim_end_matches([' ', '\t', '\n', '\r']);
        let tail = tail.trim_start_matches([' ', '\t', '\n', '\r']);
        let quote = tail.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let (value, after) = tail.get(1..)?.split_once(quote)?;
        rest = after;
        (!name.is_empty()).then_some((name, value))
    })
}

// XML 1.0 §§2.8–2.9, 4.3.3. roxmltree checks declaration order but
// discards the pseudo-attribute values.
pub(super) fn check(source: &str, order: Option<Order>) -> Result<(), Diagnostic> {
    let xml = source.strip_prefix('\u{feff}').unwrap_or(source);
    if !matches!(
        xml.as_bytes().strip_prefix(b"<?xml"),
        Some([b' ' | b'\t' | b'\n' | b'\r', ..])
    ) {
        return Ok(());
    }
    let Some((decl, body)) = xml.strip_prefix("<?").and_then(|s| s.split_once("?>")) else {
        return Ok(());
    };
    for (key, value) in pseudo_attributes(decl.get(3..).unwrap_or_default()) {
        let (code, message) = match (key, value) {
            ("version", "1.0") | ("standalone", "yes" | "no") => continue,
            ("encoding", name)
                if order.map_or_else(|| compatible(name, body), |o| o.matches(name)) =>
            {
                continue;
            }
            ("encoding", _) => (
                "xml.encoding",
                "declaration does not match the input encoding",
            ),
            ("version", _) => ("xml.version", "expected XML 1.0"),
            ("standalone", _) => ("xml.standalone", "expected yes or no"),
            _ => ("xml.syntax", "unexpected XML declaration attribute"),
        };
        let offset = source.find(key).unwrap_or_default();
        let (line, column) = crate::location::prefix_at(source.as_bytes(), offset);
        return Err(Diagnostic::new(code, message, line, column));
    }
    Ok(())
}

// XML 1.0 [3], [23]–[24] allow any S after "<?xml". roxmltree 0.21.3
// expects a space. Verify the declaration separately, then hide it from
// that parser without shifting the BOM, byte offsets or line endings.
pub(super) fn view(bytes: &[u8], order: Option<Order>) -> Option<Arc<[u8]>> {
    let xml = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let [b'\t' | b'\n' | b'\r', ..] = xml.strip_prefix(b"<?xml")? else {
        return None;
    };
    let source = super::source(bytes, order).ok()?;
    let end = source.find("?>")?.checked_add(2)?;
    let start = bytes.len().checked_sub(xml.len())?;
    let mut header = bytes.get(start..end)?.to_vec();
    *header.get_mut(5)? = b' ';
    header.extend_from_slice(b"<r/>");
    super::Xml::parse(std::str::from_utf8(&header).ok()?).ok()?;

    let mut view: Arc<[u8]> = bytes.into();
    for byte in Arc::get_mut(&mut view)?.get_mut(start..end)? {
        if !matches!(byte, b'\n' | b'\r') {
            *byte = b' ';
        }
    }
    Some(view)
}
