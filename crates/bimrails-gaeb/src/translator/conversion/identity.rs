use super::{Diagnostic, Edition, Loss, Node, Plan, path, rewrite, scalar};

pub(super) fn edition(profile: crate::Profile, date: Node<'_, '_>) -> Option<Edition> {
    let value = scalar(date).unwrap_or_default();
    let find = |month| Edition::find(profile.version, profile.phase, month);
    // Only the 2007-06 XSD allows a VersDate outside the listed releases (tgVersDate).
    find(Some(value.trim_ascii()))
        .or_else(|| find(Some("2007-06")))
        .or_else(|| find(None))
}

// XML 1.0 §4.1. GAEB header digits are two-digit codes in decimal and
// hexadecimal. Keep the radix and any leading zeros of a character reference.
fn reference(raw: &str, digit: u8) -> Option<String> {
    let code = raw.strip_prefix("&#")?.strip_suffix(';')?;
    let (radix, digits) = code.strip_prefix('x').map_or(("", code), |s| ("x", s));
    let padding = digits.strip_suffix(digits.trim_start_matches('0'))?;
    let number = if radix.is_empty() {
        digit.to_string()
    } else {
        format!("{digit:x}")
    };
    Some(format!("&#{radix}{padding}{number};"))
}

impl Plan<'_> {
    pub(super) fn identity(
        &mut self,
        node: Node<'_, '_>,
        old: &str,
        new: &'static str,
    ) -> Result<(), Diagnostic> {
        let value = scalar(node).unwrap_or_default();
        if value.trim_ascii() != old || old.len() != new.len() {
            if value != new {
                self.losses.push(Loss {
                    path: path(node),
                    reason: "header value does not identify a reversible GAEB edition".into(),
                    offset: node.range().start,
                    original: self.doc.xml_bytes()[node.range()].to_vec(),
                });
            }
            return rewrite::scalar(self.doc, node, new, &mut self.edits);
        }
        if old == new {
            return Ok(());
        }
        // Keep boundaries of text, CDATA, comments and processing instructions.
        let mut spans = Vec::new();
        rewrite::scalar(self.doc, node, "", &mut spans)?;
        let error = || {
            self.doc.at(
                node.range().start,
                "xml.scalar",
                "invalid edition text".into(),
            )
        };
        let mut rest = new;
        for span in spans {
            let raw = std::str::from_utf8(&self.doc.xml_bytes()[span.range.clone()])
                .map_err(|_| error())?;
            if raw.starts_with("&#") {
                let text = quick_xml::escape::unescape(raw).map_err(|_| error())?;
                if !text.trim_ascii().is_empty() {
                    let digit = *rest.as_bytes().first().ok_or_else(error)?;
                    self.fragments
                        .push((span.range, reference(raw, digit).ok_or_else(error)?));
                    rest = &rest[1..];
                }
            } else {
                let width = raw.trim_ascii().len();
                if width > 0 {
                    let start = span.range.start + raw.len() - raw.trim_ascii_start().len();
                    let (part, tail) = rest.split_at_checked(width).ok_or_else(error)?;
                    self.fragments.push((start..start + width, part.into()));
                    rest = tail;
                }
            }
        }
        if !rest.is_empty() {
            return Err(error());
        }
        Ok(())
    }
}
