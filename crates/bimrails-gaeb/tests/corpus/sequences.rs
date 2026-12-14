use bimrails_gaeb::{Document, Schema};
use std::{error::Error, fs, path::Path};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("sequences/cases.tsv"))?;
    let rows: Vec<_> = cases
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .collect();
    assert_eq!(rows.len(), 96);
    for batch in rows.chunk_by(|a, b| a.get(..3) == b.get(..3)) {
        assert_eq!(batch.len(), 12);
        let &[xsd, source, ..] = batch[0].as_slice() else {
            return Err("missing X81 source".into());
        };
        let schema = Schema::compile(xsd)?;
        let mut raw = fs::read(source)?;
        let mut doc = Document::read(&raw);
        for row in batch {
            let &[_, _, _, op, key, arg, index, status, target] = row.as_slice() else {
                return Err("invalid sequence step".into());
            };
            let result = match op {
                "remove" => doc.remove(&schema, key),
                "move_before" => doc.move_before(&schema, key, arg),
                "insert_before" => doc.insert_before(&schema, key, &fs::read(arg)?),
                "replace" => doc.replace(&schema, key, &fs::read(arg)?),
                "renumber" => doc.renumber(&schema, key, arg, (!index.is_empty()).then_some(index)),
                _ => return Err("unknown edit".into()),
            };
            assert!(doc.as_bytes() == raw, "{target}");
            if status == "ok" {
                doc = result?;
                raw = fs::read(target)?;
                assert!(doc.as_bytes() == raw, "{target}");
                assert!(
                    doc.diagnostics().is_empty() && doc.check_rules()?.is_empty(),
                    "{target}"
                );
                assert!(schema.validate(&doc).is_empty(), "{target}");
            } else {
                assert!(result.is_err(), "{target}");
            }
        }
    }
    Ok(())
}
