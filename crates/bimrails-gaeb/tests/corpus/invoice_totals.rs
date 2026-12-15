use bimrails_gaeb::{Document, Schema};
use std::{
    collections::{HashMap, hash_map::Entry},
    error::Error,
    fs,
    path::Path,
};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("invoice_totals/cases.tsv"))?;
    assert_eq!(cases.lines().count(), 65);
    let mut schemas = HashMap::new();
    for row in cases.lines() {
        let [xsd, path, _, _, _, expected]: [&str; 6] = row
            .split('\t')
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "invalid invoice totals case")?;
        let schema = match schemas.entry(xsd) {
            Entry::Occupied(hit) => hit.into_mut(),
            Entry::Vacant(slot) => slot.insert(Schema::compile(xsd)?),
        };
        let document = Document::read(&fs::read(path)?);
        assert_eq!(schema.validate(&document), [], "{path}");
        let found: Vec<_> = document
            .check_rules()?
            .iter()
            .map(|d| format!("{}@{}:{}", d.code, d.line, d.column))
            .collect();
        let wanted: Vec<_> = [expected].into_iter().filter(|s| *s != "-").collect();
        assert_eq!(found, wanted, "{path}");
    }
    Ok(())
}
