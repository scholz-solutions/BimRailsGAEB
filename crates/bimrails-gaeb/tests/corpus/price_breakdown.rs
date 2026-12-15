use bimrails_gaeb::{Document, Schema};
use std::{error::Error, fs, path::Path};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let manifest = fs::read_to_string(root.join("price_breakdown/cases.tsv"))?;
    let cases: Vec<_> = manifest
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .collect();
    assert_eq!(cases.len(), 15);
    for group in cases.chunk_by(|a, b| a.first() == b.first()) {
        let schema = Schema::compile(group[0][0])?;
        for row in group {
            let &[_, path, _, _, _, code, site] = row.as_slice() else {
                return Err("invalid unit price case".into());
            };
            let doc = Document::read(&fs::read(path)?);
            assert_eq!(schema.validate(&doc), [], "{path}");
            let errors = doc.check_rules()?;
            if code == "-" {
                assert_eq!(errors, [], "{path}");
            } else {
                let [issue] = errors.as_slice() else {
                    return Err(format!("{path}: {errors:?}").into());
                };
                assert_eq!(issue.code, code, "{path}");
                assert_eq!(format!("{}:{}", issue.line, issue.column), site, "{path}");
            }
        }
    }
    Ok(())
}
