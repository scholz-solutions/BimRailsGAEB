use bimrails_gaeb::{Document, IssueData, Schema};
use std::{
    collections::{HashMap, hash_map::Entry},
    error::Error,
    fs,
    path::Path,
};

fn verify(schema: &Schema, row: &[&str; 6]) -> Result<(), Box<dyn Error>> {
    let &[_, source, path, version, mode, locations] = row;
    let issue = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        ..IssueData::default()
    };
    let original = fs::read(source)?;
    let doc = Document::read(&original);
    let data = fs::read(path)?;
    let reply = Document::read(&data);
    assert_eq!(
        schema.validate(&reply).is_empty(),
        mode != "edition",
        "{path}"
    );
    if mode == "edition" {
        assert_eq!(
            doc.derive("87", &issue).err().map(|e| e.code),
            Some("phase.edition")
        );
        return Ok(());
    }
    if mode == "derive" {
        if version == "3.1" {
            assert_eq!(schema.validate(&doc), []);
        }
        let result = doc.derive("87", &issue)?;
        assert_eq!(result.open, []);
        assert!(result.document.as_bytes() == data, "{path}");
    }
    let profile = reply.profile().ok_or("missing confirmation profile")?;
    assert_eq!((profile.version, profile.phase), (version, "87"));
    let issues = doc.check_confirmation(&reply)?;
    if locations == "-" {
        assert_eq!(issues, [], "{path}");
    } else {
        let code = format!("confirmation.{mode}");
        for location in locations.split_whitespace() {
            assert!(
                issues
                    .iter()
                    .any(|d| d.code == code && format!("{}:{}", d.line, d.column) == location),
                "{path} {location} {issues:?}"
            );
        }
    }
    assert!(doc.as_bytes() == original);
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("confirmation/cases.tsv"))?;
    let mut schemas = HashMap::new();
    let mut derived = 0;
    for line in cases.lines() {
        let parts: Vec<_> = line.split('\t').collect();
        let row: &[&str; 6] = parts.as_slice().try_into()?;
        let schema = match schemas.entry(row[0]) {
            Entry::Occupied(hit) => hit.into_mut(),
            Entry::Vacant(vacant) => vacant.insert(Schema::compile(row[0])?),
        };
        verify(schema, row)?;
        derived += usize::from(row[4] == "derive");
    }
    assert!(derived >= 348);
    Ok(())
}
