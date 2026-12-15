use bimrails_gaeb::{Document, Schema};
use std::{collections::BTreeSet, error::Error, fs, path::Path};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("type_probes/cases.tsv"))?;
    assert!(cases.lines().any(|line| line.ends_with("\ttype-invalid")));
    let mut previous = "";
    let mut schema = None;
    for line in cases.lines() {
        let row: Vec<_> = line.split('\t').collect();
        let &[xsd, source, _, _, count, kind] = row.as_slice() else {
            return Err("invalid type probe row".into());
        };
        if previous != xsd {
            schema = Some(Schema::compile(xsd)?);
            previous = xsd;
        }
        let doc = Document::read(&fs::read(source)?);
        let errors = schema
            .as_ref()
            .ok_or("missing probe schema")?
            .validate(&doc);
        let expected = match kind {
            "type" => BTreeSet::new(),
            "type-invalid" => (2..count.parse::<usize>()? + 2).collect(),
            _ => return Err("invalid type probe".into()),
        };
        let actual: BTreeSet<_> = errors.iter().map(|e| e.line).collect();
        assert_eq!(actual, expected, "{source}");
        assert!(errors.iter().all(|e| !e.code.is_empty() && e.column > 0));
    }
    Ok(())
}
