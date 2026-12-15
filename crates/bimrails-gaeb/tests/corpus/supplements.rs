use bimrails_gaeb::{Document, IssueData, Schema};
use std::{collections::BTreeSet, error::Error, fs, path::Path};

fn rejected(doc: &Document, issue: &IssueData<'_>, items: &BTreeSet<String>, banned: &str) {
    let errors = [
        "phase.id",
        "phase.supplement",
        "phase.supplement",
        "phase.supplement",
        "phase.reference",
    ];
    for (id, code) in ["unknown"].into_iter().chain(banned.split(',')).zip(errors) {
        let mut choices = items.clone();
        choices.insert(id.to_owned());
        let error = doc
            .request_supplement(issue, &choices)
            .err()
            .map(|d| d.code);
        assert_eq!(error, Some(code));
    }
}

fn verify(row: &[&str; 7], source: &Schema, target: &Schema) -> Result<(), Box<dyn Error>> {
    let &[_, _, path, answer, version, keys, banned] = row;
    let original = fs::read(path)?;
    let doc = Document::read(&original);
    assert_eq!(source.validate(&doc), []);
    let issue = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        boq_id: (version != "3.1").then_some("a6371bdd-7fdc-4b7e-a88c-109205ede7cb"),
    };
    let items = keys
        .split(',')
        .filter(|id| *id != "-")
        .map(str::to_owned)
        .collect::<BTreeSet<_>>();
    if items.len() == 4 {
        rejected(&doc, &issue, &items, banned);
    }
    let result = doc.request_supplement(&issue, &items)?;
    let open = result.open.iter().map(|d| d.code).collect::<Vec<_>>();
    let expected: &[&str] = if items.is_empty() {
        &["phase.items"]
    } else {
        &[]
    };
    assert_eq!(open, expected);
    let response = result.document;
    let profile = response.profile().ok_or("missing supplement profile")?;
    assert_eq!((profile.version, profile.phase), (version, "83"));
    assert!(response.as_bytes() == fs::read(answer)?);
    assert_eq!(target.validate(&response), []);
    assert_eq!(response.check_rules()?, []);
    assert!(doc.as_bytes() == original);
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("supplements/cases.tsv"))?;
    let rows = cases
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 20);
    for chunk in rows.as_chunks::<4>().0 {
        let source = Schema::compile(chunk[0][0])?;
        let target = Schema::compile(chunk[0][1])?;
        for fields in chunk {
            verify(fields.as_slice().try_into()?, &source, &target)?;
        }
    }
    Ok(())
}
