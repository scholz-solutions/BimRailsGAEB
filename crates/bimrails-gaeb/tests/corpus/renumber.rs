use bimrails_gaeb::{Document, Schema};
use std::{error::Error, fs, path::Path};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("renumber/cases.tsv"))?;
    let rows: Vec<_> = cases
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .collect();
    assert_eq!(rows.len(), 155);
    for batch in rows.chunk_by(|a, b| a.get(..2) == b.get(..2)) {
        let &[xsd, source, ..] = batch[0].as_slice() else {
            return Err("missing renumbering source".into());
        };
        let schema = Schema::compile(xsd)?;
        let raw = fs::read(source)?;
        let doc = Document::read(&raw);
        assert!(
            doc.diagnostics().is_empty() && doc.check_rules()?.is_empty(),
            "{source}"
        );
        assert!(schema.validate(&doc).is_empty(), "{source}");
        for row in batch {
            let &[_, _, key, part, index, status, target] = row.as_slice() else {
                return Err("invalid renumbering case".into());
            };
            let index = (!index.is_empty()).then_some(index);
            let result = doc.renumber(&schema, key, part, index);
            assert!(doc.as_bytes() == raw, "{target}");
            if status == "ok" {
                let changed = result?;
                assert!(changed.as_bytes() == fs::read(target)?, "{target}");
                assert!(
                    changed.diagnostics().is_empty() && changed.check_rules()?.is_empty(),
                    "{target}"
                );
                assert!(schema.validate(&changed).is_empty(), "{target}");
            } else {
                let problem = result.err().ok_or("invalid renumbering accepted")?;
                let candidate = Document::read(&fs::read(target)?);
                assert_eq!(
                    schema.validate(&candidate).is_empty(),
                    status != "xsd",
                    "{target}"
                );
                if status.starts_with("oz.") {
                    assert_eq!(problem.code, status, "{target}");
                }
            }
        }
    }
    Ok(())
}
