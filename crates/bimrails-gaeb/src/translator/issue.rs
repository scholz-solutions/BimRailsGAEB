//! Writes the `GAEBInfo` creation date and issuing program of a reissued or edited document.
//! GAEB 3.2 §11.2.3, 3.3 §11.2.2, 3.4 §12.2.2.

use crate::{At, Diagnostic, Document, IssueData, SchemaValidator, generated::central as c};

// GAEB 3.2 §11.2.3, 3.3 §11.2.2, 3.4 §12.2.2; tgGAEBInfo(QD).
pub(super) fn header<'m>(
    doc: &Document,
    model: &'m mut c::Root,
    data: &IssueData<'_>,
) -> Result<&'m mut c::GAEBInfo, Diagnostic> {
    let root = model.element().1.at();
    let info = match model {
        c::Root::GAEB(g) => g.gaeb_info.as_deref_mut(),
        c::Root::GAEBCost(g) => g.gaeb_info.as_deref_mut(),
    }
    .ok_or_else(|| doc.at(At::of(root), "gaeb.missing", "missing GAEBInfo".into()))?;
    if info.date.is_none() {
        return Err(doc.at(
            At::of(info.at),
            "gaeb.missing",
            "missing GAEBInfo/Date".into(),
        ));
    }
    let creation = data.date.ok_or_else(|| {
        doc.at(
            At::child(info.at, "Date"),
            "phase.date",
            "missing creation date".into(),
        )
    })?;
    info.date = Some(creation.as_str().to_owned());
    if data.program.chars().count() > 60 {
        return Err(doc.at(
            At::of(info.at),
            "phase.program",
            "ProgSystem exceeds 60 characters".into(),
        ));
    }
    if !data.program.is_empty() {
        info.prog_system = Some(data.program.to_owned());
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
        let mut model = self
            .central()
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?
            .clone();
        // BVBS Texterstellung 3.3 §2.13 requires the issuing program and version.
        if program.trim().is_empty() {
            let root = At::of(model.element().1.at());
            return Err(self
                .at(root, "phase.program", "missing ProgSystem".into())
                .into());
        }
        let issuer = IssueData::try_new(date, program, None)?;
        let info = header(self, &mut model, &issuer)?;
        info.time = None;
        info.prog_name = None;
        info.certific = None;
        let result = self.rewrite(&model)?;
        if let Some(error) = schema.validate(&result).into_iter().next() {
            return Err(error.into());
        }
        Ok(result)
    }
}
