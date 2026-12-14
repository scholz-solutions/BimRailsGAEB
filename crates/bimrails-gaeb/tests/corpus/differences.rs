use bimrails_gaeb::Document;
use std::{collections::BTreeMap, error::Error, fs, path::Path};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let rows = fs::read_to_string(root.join("differences.tsv"))?;
    let mut cases = BTreeMap::new();
    for line in rows.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let &[first, second, path, before, after] = fields.as_slice() else {
            return Err("invalid xmldiff row".into());
        };
        cases.entry((first, second)).or_insert_with(Vec::new).push((
            path,
            before.strip_prefix('+'),
            after.strip_prefix('+'),
        ));
    }
    assert_ne!(cases, BTreeMap::new());
    for ((first, second), mut expected) in cases {
        let left = Document::read(&fs::read(first)?);
        let right = Document::read(&fs::read(second)?);
        assert_eq!(left.differences(&left)?, vec![], "{first}");
        let differences = left.differences(&right)?;
        let mut actual: Vec<_> = differences
            .iter()
            .map(|d| (d.path.as_str(), d.before.as_deref(), d.after.as_deref()))
            .collect();
        actual.sort_unstable();
        expected.sort_unstable();
        assert_eq!(actual, expected, "{first} -> {second}");
    }
    Ok(())
}
