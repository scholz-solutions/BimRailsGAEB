use bimrails_gaeb::{Document, Schema};
use std::{error::Error, fs, path::Path};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let manifest = fs::read_to_string(root.join("markup_changes/cases.tsv"))?;
    let cases: Vec<_> = manifest
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .collect();
    assert_eq!(cases.len(), 53);
    for group in cases.chunk_by(|a, b| a.first() == b.first()) {
        let schema = Schema::compile(group[0][0])?;
        for row in group {
            let &[_, path, _, _, _, kind, site] = row.as_slice() else {
                return Err("invalid markup change case".into());
            };
            let doc = Document::read(&fs::read(path)?);
            assert_eq!(schema.validate(&doc).is_empty(), kind != "xsd", "{path}");
            let issues = doc.check_rules()?;
            if kind == "rule" {
                let [issue] = issues.as_slice() else {
                    return Err(format!("{path}: {issues:?}").into());
                };
                assert_eq!(issue.code, "item.change-status", "{path}");
                assert_eq!(format!("{}:{}", issue.line, issue.column), site, "{path}");
            } else {
                assert!(issues.is_empty(), "{path}: {issues:?}");
            }
        }
    }
    Ok(())
}
