//! Rules every answer document follows relative to the document it answers.

use super::{Node, fields::child, parse_written, scalar};
use crate::{Diagnostic, Document};

const SOURCE: &str = "GAEB 3.2 §11.2.3, 3.3 §11.2.2, 3.4 §12.2.2";
const COPIED: &str =
    "GAEBInfo copied from the source document instead of naming the exporting program";

// Version and VersDate name the format, so an answer shares them by design.
// Everything else identifies one export run: an identical remainder is a copy.
type Run<'a> = Vec<(&'a str, Option<String>)>;

fn export_run<'a>(root: Node<'a, 'a>) -> Option<(Node<'a, 'a>, Run<'a>)> {
    let info = child(root, "GAEBInfo")?;
    let fields = info
        .children()
        .filter(|n| n.is_element() && !matches!(n.tag_name().name(), "Version" | "VersDate"))
        .map(|n| (n.tag_name().name(), scalar(n)))
        .collect();
    Some((info, fields))
}

impl Document {
    /// Report an answer whose `GAEBInfo` repeats this source's export data.
    pub(super) fn copied_header(&self, answer: &Self) -> Option<Diagnostic> {
        let profile = answer.profile()?;
        if !profile.version.translator().own_header {
            return None;
        }
        let (source, reply) = (parse_written(self).ok()?, parse_written(answer).ok()?);
        let (_, expected) = export_run(source.root_element())?;
        let (_, found) = export_run(reply.root_element())?;
        (!found.is_empty() && found == expected).then(|| Diagnostic {
            rule_source: Some(SOURCE),
            ..answer.located(answer.start_at("/GAEBInfo"), "pair.gaebinfo", COPIED.into())
        })
    }

    /// Append [`Self::copied_header`] findings for each source of an answer.
    pub(super) fn with_header(
        mut findings: Vec<Diagnostic>,
        answer: &Self,
        sources: &[&Self],
    ) -> Vec<Diagnostic> {
        findings.extend(sources.iter().filter_map(|s| s.copied_header(answer)));
        findings
    }
}
