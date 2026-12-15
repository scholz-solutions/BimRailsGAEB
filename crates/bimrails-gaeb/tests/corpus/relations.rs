use bimrails_gaeb::Document;
use std::{error::Error, fs, path::Path};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let sites = fs::read_to_string(root.join("relations.tsv"))?;
    let mut clean = 0;
    let mut violations = 0;
    for row in sites.lines() {
        let [target, code, line, column] = row.split('\t').collect::<Vec<_>>()[..] else {
            return Err("invalid relation reference".into());
        };
        let issues = Document::read(&fs::read(target)?).check_rules()?;
        if code == "ok" {
            assert!(issues.is_empty(), "{target}: {issues:?}");
            clean += 1;
        } else {
            let expected = (code, line.parse()?, column.parse()?);
            assert!(
                issues
                    .iter()
                    .any(|d| (d.code, d.line, d.column) == expected),
                "{target}: expected {expected:?}, got {issues:?}"
            );
            violations += 1;
        }
    }
    assert_eq!((clean, violations), (74, 48));
    Ok(())
}
