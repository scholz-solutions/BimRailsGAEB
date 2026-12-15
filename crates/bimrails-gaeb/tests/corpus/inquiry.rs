use bimrails_gaeb::{Decimal, Document, Inquiry, IssueData, Schema};
use std::{
    collections::{BTreeMap, HashMap, hash_map::Entry},
    error::Error,
    fs,
    path::Path,
};

fn selection(key: &str, mode: &str) -> Result<Inquiry, Box<dyn Error>> {
    let articles = match mode {
        "exact" => BTreeMap::from([((key.into(), 1), None)]),
        "open" => BTreeMap::from([((key.into(), 2), None)]),
        "both" => BTreeMap::from([
            ((key.into(), 1), None),
            (
                (key.into(), 2),
                Some(Decimal::parse("6.20").ok_or("quantity")?),
            ),
        ]),
        _ => return Err("unknown selection".into()),
    };
    Ok(Inquiry {
        number: Some("P&93".into()),
        articles,
    })
}

fn rejected(doc: &Document, issue: &IssueData<'_>, key: &str) -> Result<(), Box<dyn Error>> {
    let invalid = Decimal::parse("0.001").ok_or("quantity")?;
    for (id, index, quantity, code) in [
        ("unknown", 1, None, "phase.id"),
        (key, 3, None, "phase.id"),
        (key, 1, Some(invalid), "phase.quantity"),
    ] {
        let inquiry = Inquiry {
            number: None,
            articles: BTreeMap::from([((id.into(), index), quantity)]),
        };
        assert_eq!(
            doc.prepare_inquiry(issue, &inquiry).err().map(|d| d.code),
            Some(code)
        );
    }
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("inquiry/cases.tsv"))?;
    let mut schemas = HashMap::new();
    let issue = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        ..IssueData::default()
    };
    assert_eq!(cases.lines().count(), 16);
    for line in cases.lines() {
        let row: Vec<_> = line.split('\t').collect();
        let &[origin, xsd, source, path, version, key, mode] = row.as_slice() else {
            return Err("invalid inquiry case".into());
        };
        for file in [origin, xsd] {
            if let Entry::Vacant(slot) = schemas.entry(file) {
                slot.insert(Schema::compile(file)?);
            }
        }
        let raw = fs::read(source)?;
        let doc = Document::read(&raw);
        assert_eq!(schemas[origin].validate(&doc), []);
        let result = if mode == "empty" {
            doc.derive("93", &issue)?
        } else {
            doc.prepare_inquiry(&issue, &selection(key, mode)?)?
        };
        let open = result.open.iter().map(|e| e.code).collect::<Vec<_>>();
        let expected: &[&str] = match mode {
            "open" => &["phase.quantity"],
            "empty" => &["phase.items"],
            _ => &[],
        };
        assert_eq!(open, expected);
        let target = result.document;
        let profile = target.profile().ok_or("missing profile")?;
        assert_eq!((profile.version, profile.phase), (version, "93"));
        assert!(target.as_bytes() == fs::read(path)?);
        assert_eq!(
            schemas[xsd].validate(&target).is_empty(),
            !(version == "3.1" && mode == "open")
        );
        assert_eq!(target.check_rules()?, []);
        if mode == "exact" {
            rejected(&doc, &issue, key)?;
        }
        assert!(doc.as_bytes() == raw);
    }
    Ok(())
}
