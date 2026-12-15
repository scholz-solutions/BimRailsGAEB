use bimrails_gaeb::{Decimal, Document, IssueData, Purchase, Schema};
use std::{
    collections::{BTreeMap, HashMap, hash_map::Entry},
    error::Error,
    fs,
    path::Path,
};

fn rejected(doc: &Document, issue: &IssueData<'_>, key: &str) -> Result<(), Box<dyn Error>> {
    for (number, call, id, qty, code) in [
        (Some("1234567890123456"), None, key, "1", "phase.number"),
        (None, Some("V"), key, "1", "phase.input"),
        (None, None, key, "0.001", "phase.quantity"),
        (None, None, "unknown", "1", "phase.id"),
        (None, None, "position_1_2", "1", "phase.input"),
    ] {
        let input = Purchase {
            number: number.map(str::to_owned),
            call_order: call.map(str::to_owned),
            quantities: Some(BTreeMap::from([(
                id.into(),
                Decimal::parse(qty).ok_or("quantity")?,
            )])),
        };
        assert_eq!(
            doc.prepare_purchase(issue, &input).err().map(|e| e.code),
            Some(code)
        );
    }
    Ok(())
}

fn verify(schemas: &HashMap<&str, Schema>, row: &[&str; 8]) -> Result<(), Box<dyn Error>> {
    let &[xsd, origin, source, path, version, key, expected, proof] = row;
    let issue = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        ..IssueData::default()
    };
    let original = fs::read(source)?;
    let doc = Document::read(&original);
    let result = if key == "-" {
        doc.derive("96", &issue)?
    } else {
        if Path::new(source)
            .parent()
            .is_some_and(|p| p.ends_with("purchase"))
        {
            rejected(&doc, &issue, key)?;
        }
        doc.prepare_purchase(
            &issue,
            &Purchase {
                number: Some("A&125".into()),
                call_order: Some("COfromOffer".into()),
                quantities: Some(BTreeMap::from([(
                    key.into(),
                    Decimal::parse("23.40").ok_or("quantity")?,
                )])),
            },
        )?
    };
    let open = result.open.iter().map(|d| d.code).collect::<Vec<_>>();
    assert_eq!(open.join(","), if expected == "-" { "" } else { expected });
    let target = result.document;
    let profile = target.profile().ok_or("missing order profile")?;
    assert_eq!((profile.version, profile.phase), (version, "96"));
    assert!(target.as_bytes() == fs::read(path)?);
    assert_eq!(schemas[origin].validate(&doc), []);
    assert_eq!(schemas[xsd].validate(&target), []);
    assert_eq!(target.check_rules()?, []);
    if proof != "-" {
        assert_eq!(target.check_order(&Document::read(&fs::read(proof)?))?, []);
    }
    assert!(doc.as_bytes() == original);
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("purchase/cases.tsv"))?;
    let mut schemas = HashMap::new();
    assert!(cases.lines().count() >= 191);
    for line in cases.lines() {
        let parts: Vec<_> = line.split('\t').collect();
        let row: &[&str; 8] = parts.as_slice().try_into()?;
        for &path in &row[..2] {
            if let Entry::Vacant(slot) = schemas.entry(path) {
                slot.insert(Schema::compile(path)?);
            }
        }
        verify(&schemas, row)?;
    }
    Ok(())
}
