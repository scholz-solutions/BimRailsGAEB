use bimrails_gaeb::{Document, Schema};
use std::{
    collections::{HashMap, hash_map::Entry},
    error::Error,
    fs,
    path::Path,
};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("invoice_markup/cases.tsv"))?;
    assert_eq!(cases.lines().count(), 68);
    let mut schemas = HashMap::new();
    for row in cases.lines() {
        let [x, a, y, b, expected]: [&str; 5] = row
            .split('\t')
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "invalid invoice markup case")?;
        let order = Document::read(&fs::read(a)?);
        let bill = Document::read(&fs::read(b)?);
        for (xsd, document, file) in [(x, &order, a), (y, &bill, b)] {
            let schema = match schemas.entry(xsd) {
                Entry::Occupied(hit) => hit.into_mut(),
                Entry::Vacant(slot) => slot.insert(Schema::compile(xsd)?),
            };
            assert_eq!(schema.validate(document), [], "{file}");
            assert_eq!(document.check_rules()?, [], "{file}");
        }
        let mut found: Vec<_> = order
            .check_invoice(&bill)?
            .iter()
            .map(|d| format!("{}@{}:{}", d.code, d.line, d.column))
            .collect();
        found.sort_unstable();
        let wanted = expected.split(',').filter(|s| *s != "-");
        assert!(
            found.iter().map(String::as_str).eq(wanted),
            "{b}: {found:?} vs {expected}"
        );
    }
    Ok(())
}
