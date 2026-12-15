use bimrails_gaeb::{Document, Schema};
use std::{error::Error, fs, path::Path};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let manifest = fs::read_to_string(root.join("item_digits/cases.tsv"))?;
    let cases: Vec<_> = manifest
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .collect();
    assert_eq!(cases.len(), 128);
    for group in cases.chunk_by(|a, b| a.first() == b.first()) {
        let schema = Schema::compile(group[0][0])?;
        for row in group {
            let &[_, path, _, _, _, code, site] = row.as_slice() else {
                return Err("invalid item digit case".into());
            };
            let doc = Document::read(&fs::read(path)?);
            assert_eq!(schema.validate(&doc), [], "{path}");
            let found: Vec<_> = doc
                .check_rules()?
                .into_iter()
                .filter(|d| d.code.starts_with("item.") && d.code.ends_with("-digits"))
                .map(|d| (d.code, format!("{}:{}", d.line, d.column)))
                .collect();
            let expected = (code != "-").then(|| (code, site.to_owned()));
            assert_eq!(found, expected.as_slice(), "{path}");
        }
    }
    Ok(())
}
