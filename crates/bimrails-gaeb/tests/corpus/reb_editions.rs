use bimrails_gaeb::{Document, Schema};
use std::{
    collections::{HashMap, hash_map::Entry},
    error::Error,
    fs,
    path::Path,
};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("reb-editions/cases.tsv"))?;
    let mut schemas = HashMap::new();
    assert_eq!(cases.lines().count(), 267);
    for line in cases.lines() {
        let [xsd, path, _, _, _, _, expected]: [&str; 7] = line
            .split('\t')
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "invalid REB edition case")?;
        let data = fs::read(path)?;
        let doc = Document::read(&data);
        let schema = match schemas.entry(xsd) {
            Entry::Occupied(hit) => hit.into_mut(),
            Entry::Vacant(slot) => slot.insert(Schema::compile(xsd)?),
        };
        assert!(schema.validate(&doc).is_empty(), "{path}");
        verify(&doc, path, expected)?;
    }
    Ok(())
}

fn verify(doc: &Document, path: &str, expected: &str) -> Result<(), Box<dyn Error>> {
    if expected == "reject" {
        let fault = doc
            .measurements()
            .err()
            .ok_or("accepted illegal REB takeoff")?;
        assert_eq!(fault.code, "measurement.row", "{path}");
        assert!(fault.line > 0 && fault.column > 0, "{path}");
        return Ok(());
    }
    let items = doc.measurements()?;
    assert_eq!(items.len(), expected.split(',').count(), "{path}");
    for (item, value) in items.iter().zip(expected.split(',')) {
        let total = if value == "-" {
            None
        } else {
            Some(value.parse()?)
        };
        assert_eq!(item.total, total, "{path}");
        assert_eq!(
            item.estimated,
            item.rows.iter().any(|r| r.row.chars().nth(12) == Some('S')),
            "{path}"
        );
        for row in &item.rows {
            if row.row.chars().nth(12) == Some('*') {
                let has_image = std::str::from_utf8(doc.as_bytes())?.contains("REB23003-2009");
                assert_eq!(row.image.as_deref(), has_image.then_some("image.jpg"));
            }
        }
    }
    Ok(())
}
