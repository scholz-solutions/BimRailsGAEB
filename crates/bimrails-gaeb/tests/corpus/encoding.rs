use bimrails_gaeb::{Document, Schema};
use std::{error::Error, fs, path::Path};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("encoding/cases.tsv"))?;
    assert_ne!(cases, "");
    let mut previous = "";
    let mut schema = None;
    for line in cases.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let &[
            xsd,
            file,
            version,
            phase,
            family,
            kind,
            valid,
            row,
            col,
            reference,
            offsets,
        ] = fields.as_slice()
        else {
            return Err("invalid encoding manifest".into());
        };
        if previous != xsd {
            schema = Some(Schema::compile(xsd)?);
            previous = xsd;
        }
        let bytes = fs::read(file)?;
        let doc = Document::read(&bytes);
        super::verify_round_trip(&doc, &bytes, file);
        if matches!(kind, "DP" | "surrogate" | "mismatch") {
            assert!(
                doc.profile().is_none() && !doc.diagnostics().is_empty(),
                "{file}"
            );
        } else {
            assert!(
                doc.diagnostics().is_empty(),
                "{file}: {:?}",
                doc.diagnostics()
            );
            let id = doc.profile().ok_or("missing UTF-16 profile")?;
            assert_eq!(
                (id.version, id.phase, id.family),
                (version, phase, family),
                "{file}"
            );
            super::verify_decimals(&doc, &fs::read_to_string(reference)?, file)?;
            let expected = offsets
                .split(',')
                .map(str::parse)
                .collect::<Result<Vec<usize>, _>>()?;
            let actual: Vec<_> = doc.decimals().iter().map(|f| f.offset).collect();
            assert_eq!(actual, expected, "{file}");
        }
        let errors = schema
            .as_ref()
            .ok_or("missing UTF-16 schema")?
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
                .all(|d| d.line > 0 && d.column > 0 && !d.code.is_empty())
        );
        if row != "0" {
            let at = (row.parse()?, col.parse()?);
            assert!(
                errors.iter().any(|e| (e.line, e.column) == at),
                "{file}: {errors:?}"
            );
        }
    }
    Ok(())
}
