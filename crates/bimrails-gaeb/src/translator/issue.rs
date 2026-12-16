//! Writes the `GAEBInfo` creation date and issuing program of a reissued or edited document.
//! GAEB 3.2 §11.2.3, 3.3 §11.2.2, 3.4 §12.2.2.

use super::{
    Node,
    edits::append::wrap,
    error,
    fields::child,
    parse,
    rewrite::{Changes, apply, replace, whitespace},
};
use crate::{Diagnostic, Document, IssueData, SchemaValidator};
use quick_xml::escape::escape;

// GAEB 3.2 §11.2.3, 3.3 §11.2.2, 3.4 §12.2.2; tgGAEBInfo(QD).
pub(super) fn header<'a>(
    doc: &Document,
    root: Node<'a, 'a>,
    data: &IssueData<'_>,
    changes: &mut Changes,
) -> Result<Node<'a, 'a>, Diagnostic> {
    let info =
        child(root, "GAEBInfo").ok_or_else(|| error(root, "gaeb.missing", "missing GAEBInfo"))?;
    let issued =
        child(info, "Date").ok_or_else(|| error(info, "gaeb.missing", "missing GAEBInfo/Date"))?;
    let creation = data
        .date
        .ok_or_else(|| error(issued, "phase.date", "missing creation date"))?;
    replace(doc, issued, creation.as_str(), changes)?;
    if data.program.chars().count() > 60 {
        return Err(error(
            info,
            "phase.program",
            "ProgSystem exceeds 60 characters",
        ));
    }
    if data.program.is_empty() {
        return Ok(info);
    }
    if let Some(program) = child(info, "ProgSystem") {
        replace(doc, program, data.program, changes)?;
    } else {
        let after = child(info, "Time").unwrap_or(issued);
        let at = after.range().end;
        let field = wrap(info, "ProgSystem", &escape(data.program));
        changes.push((at..at, format!("{}{field}", whitespace(after))));
    }
    Ok(info)
}

impl Document {
    /// Reissue in the same phase with a new date and program including version.
    /// Drops the previous creation time, converter name and certification.
    ///
    /// # Errors
    /// Rejects missing or invalid issuer data and schema violations.
    pub fn reissue(
        &self,
        schema: &dyn SchemaValidator,
        date: &str,
        program: &str,
    ) -> Result<Self, crate::Error> {
        self.identified()?;
        let xml = parse(self)?;
        let root = xml.root_element();
        // BVBS Texterstellung 3.3 §2.13 requires the issuing program and version.
        if program.trim().is_empty() {
            return Err(error(root, "phase.program", "missing ProgSystem").into());
        }
        let issuer = IssueData::try_new(date, program, None)?;
        let mut changes = Changes::new();
        let info = header(self, root, &issuer, &mut changes)?;
        for name in ["Time", "ProgName", "Certific"] {
            if let Some(node) = child(info, name) {
                changes.push((node.range(), String::new()));
            }
        }
        let result = apply(self, &changes)?;
        if let Some(error) = schema.validate(&result).into_iter().next() {
            return Err(error.into());
        }
        Ok(result)
    }
}
