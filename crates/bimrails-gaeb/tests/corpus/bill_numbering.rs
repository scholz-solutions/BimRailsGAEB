use bimrails_gaeb::{Document, Schema};
use std::{error::Error, fs, path::Path};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let manifest = fs::read_to_string(root.join("numbering/cases.tsv"))?;
    let cases: Vec<_> = manifest
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .collect();
    assert_eq!(cases.len(), 153);
    for group in cases.chunk_by(|a, b| a.first() == b.first()) {
        let schema = Schema::compile(group[0][0])?;
        for row in group {
            let &[_, path, _, _, _, _, expected] = row.as_slice() else {
                return Err("invalid numbering case".into());
            };
            let doc = Document::read(&fs::read(path)?);
            assert_eq!(schema.validate(&doc), [], "{path}");
            let actual: Vec<_> = doc
                .check_rules()?
                .iter()
                .filter(|d| d.code.starts_with("oz."))
                .map(|d| format!("{}@{}:{}", d.code, d.line, d.column))
                .collect();
            let wanted = expected.trim_start_matches('-').split_whitespace();
            assert!(
                actual.iter().map(String::as_str).eq(wanted),
                "{path}: expected {expected}, got {actual:?}"
            );
        }
    }
    Ok(())
}
