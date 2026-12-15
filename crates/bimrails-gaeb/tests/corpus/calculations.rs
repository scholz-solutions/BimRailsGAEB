use bimrails_gaeb::{Document, Schema};
use std::{
    collections::{HashMap, hash_map::Entry},
    error::Error,
    fs,
    path::Path,
};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("calculations/cases.tsv"))?;
    let mut schemas = HashMap::new();
    assert_eq!(cases.lines().count(), 37);
    for line in cases.lines() {
        let [x, a, y, b, expected]: [&str; 5] = line
            .split('\t')
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "calculation manifest")?;
        let bill = Document::read(&fs::read(a)?);
        let costs = Document::read(&fs::read(b)?);
        for (xsd, doc) in [(x, &bill), (y, &costs)] {
            let schema = match schemas.entry(xsd) {
                Entry::Occupied(hit) => hit.into_mut(),
                Entry::Vacant(slot) => slot.insert(Schema::compile(xsd)?),
            };
            assert!(schema.validate(doc).is_empty(), "{b}");
        }
        let mut got: Vec<_> = bill
            .check_calculation(&costs)?
            .iter()
            .map(|e| format!("{}@{}:{}", e.code, e.line, e.column))
            .collect();
        got.sort_unstable();
        assert_eq!(got.join(","), expected.trim_matches('-'), "{b}");
        assert!(bill.check_calculation(&bill).is_err());
    }
    Ok(())
}
