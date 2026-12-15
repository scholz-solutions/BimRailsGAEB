use bimrails_gaeb::{Document, Schema};
use std::{error::Error, fs, path::Path};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("fuzz/cases.tsv"))?;
    assert_ne!(cases, "");
    let mut previous = "";
    let mut compiled = None;
    for line in cases.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let &[xsd, file, valid] = fields.as_slice() else {
            return Err("invalid fuzz manifest".into());
        };
        if previous != xsd {
            compiled = Some(Schema::compile(xsd)?);
            previous = xsd;
        }
        let bytes = fs::read(file)?;
        let doc = Document::read(&bytes);
        super::verify_round_trip(&doc, &bytes, file);
        let errors = compiled
            .as_ref()
            .ok_or("missing fuzz schema")?
            .validate(&doc);
        assert_eq!(
            errors.is_empty(),
            valid == "1",
            "{file}: {:?}",
            errors.first()
        );
        assert!(
            errors
                .iter()
                .all(|e| e.line > 0 && e.column > 0 && !e.code.is_empty())
        );
        if doc.diagnostics().is_empty() {
            let _ = doc.check_rules();
        }
    }
    Ok(())
}
