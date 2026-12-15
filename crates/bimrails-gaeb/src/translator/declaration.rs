use crate::{Diagnostic, location::prefix};
use quick_xml::events::BytesStart;

// The UTF-8 reader can also decode the ASCII subset of these encodings.
fn compatible(name: &str, body: &str) -> bool {
    name.eq_ignore_ascii_case("UTF-8")
        || (["US-ASCII", "ASCII", "ISO-8859-1", "Latin1"]
            .iter()
            .any(|enc| name.eq_ignore_ascii_case(enc))
            && body.is_ascii())
}

// XML 1.0 §§2.8–2.9, 4.3.3. roxmltree checks declaration order but
// discards the pseudo-attribute values.
pub(super) fn check(source: &str) -> Result<(), Diagnostic> {
    let xml = source.strip_prefix('\u{feff}').unwrap_or(source);
    if !xml.starts_with("<?xml ") {
        return Ok(());
    }
    let Some((decl, body)) = xml[2..].split_once("?>") else {
        return Ok(());
    };
    for attr in BytesStart::from_content(decl, 3).attributes() {
        let Ok(attr) = attr else {
            break;
        };
        let key = attr.key.0;
        let (code, message) = match (key, attr.value.as_ref()) {
            ("version", "1.0") | ("standalone", "yes" | "no") => continue,
            ("encoding", name) if compatible(name, body) => continue,
            ("encoding", _) => ("xml.encoding", "expected UTF-8 input"),
            ("version", _) => ("xml.version", "expected XML 1.0"),
            ("standalone", _) => ("xml.standalone", "expected yes or no"),
            _ => ("xml.syntax", "unexpected XML declaration attribute"),
        };
        let offset = source.find(key).unwrap_or_default();
        let (line, column) = prefix(&source.as_bytes()[..offset]);
        return Err(Diagnostic {
            code,
            message: message.into(),
            line,
            column,
        });
    }
    Ok(())
}
