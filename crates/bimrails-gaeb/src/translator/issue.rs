//! Writes the `GAEBInfo` creation date and issuing program of a reissued or edited document.
//! GAEB 3.2 §11.2.3, 3.3 §11.2.2, 3.4 §12.2.2.

use super::{
    Node, error,
    fields::child,
    parse,
    tree::{Place, Tree},
    written,
};
use crate::{Diagnostic, Document, IssueData, SchemaValidator};

// GAEB 3.2 §11.2.3, 3.3 §11.2.2, 3.4 §12.2.2; tgGAEBInfo(QD).
pub(super) fn header<'a>(
    tree: &mut Tree,
    root: Node<'a, 'a>,
    data: &IssueData<'_>,
) -> Result<Node<'a, 'a>, Diagnostic> {
    let info =
        child(root, "GAEBInfo").ok_or_else(|| error(root, "gaeb.missing", "missing GAEBInfo"))?;
    let issued =
        child(info, "Date").ok_or_else(|| error(info, "gaeb.missing", "missing GAEBInfo/Date"))?;
    let creation = data
        .date
        .ok_or_else(|| error(issued, "phase.date", "missing creation date"))?;
    tree.set_text(Tree::node(issued), creation.as_str());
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
        tree.set_text(Tree::node(program), data.program);
    } else {
        let after = Tree::node(child(info, "Time").unwrap_or(issued));
        let ns = info.tag_name().namespace().unwrap_or_default();
        let field = tree.new_in(Tree::node(info), ns, "ProgSystem");
        let text = tree.new_text(data.program);
        tree.attach(text, Place::End(field));
        tree.insert_indented(field, Place::After(after));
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
        let mut tree = Tree::read(&xml);
        let info = header(&mut tree, root, &issuer)?;
        for name in ["Time", "ProgName", "Certific"] {
            if let Some(node) = child(info, name) {
                tree.remove_indented(Tree::node(node));
            }
        }
        let result = written(&tree)?;
        if let Some(error) = schema.validate(&result).into_iter().next() {
            return Err(error.into());
        }
        Ok(result)
    }
}
