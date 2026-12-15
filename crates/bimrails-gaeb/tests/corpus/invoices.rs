use bimrails_gaeb::{Diagnostic, Document, Schema};
use std::{
    collections::{HashMap, hash_map::Entry},
    error::Error,
    fs,
    path::Path,
};

fn sites(errors: &[Diagnostic]) -> Vec<String> {
    let mut sites: Vec<_> = errors
        .iter()
        .filter(|e| e.code.starts_with("invoice."))
        .map(|e| format!("{}@{}:{}", e.code, e.line, e.column))
        .collect();
    sites.sort();
    sites
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("invoices/cases.tsv"))?;
    let mut schemas = HashMap::new();
    assert_eq!(cases.lines().count(), 205);
    for line in cases.lines() {
        let [x, a, y, b, expected]: [&str; 5] = line
            .split('\t')
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "invoice manifest")?;
        let source = Document::read(&fs::read(a)?);
        let reply = Document::read(&fs::read(b)?);
        for (xsd, doc) in [(x, &source), (y, &reply)] {
            let schema = match schemas.entry(xsd) {
                Entry::Occupied(hit) => hit.into_mut(),
                Entry::Vacant(slot) => slot.insert(Schema::compile(xsd)?),
            };
            assert!(schema.validate(doc).is_empty(), "{b}");
        }
        let mut wanted: Vec<_> = expected.split(',').filter(|s| *s != "-").collect();
        wanted.sort_unstable();
        assert_eq!(sites(&source.check_invoice(&reply)?), wanted, "{b}");
        wanted.retain(|d| d.starts_with("invoice.approval@") || d.starts_with("invoice.amount@"));
        assert_eq!(sites(&reply.check_rules()?), wanted, "{b}");
    }
    Ok(())
}
