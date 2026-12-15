use bimrails_gaeb::{Decimal, Derivation, Document, IssueData, Purchase, Schema};
use std::{
    collections::{BTreeMap, HashMap, hash_map::Entry},
    error::Error,
    fs,
    path::Path,
};

const ISSUE: IssueData<'_> = IssueData {
    date: "2026-11-17",
    program: "AVA Prüfung & Partner 1.2",
    boq_id: None,
};

fn derive(doc: &Document, mode: &str) -> Result<Derivation, Box<dyn Error>> {
    if mode == "draft" {
        return Ok(doc.derive("96", &ISSUE)?);
    }
    let input = Purchase {
        number: Some("B&125".into()),
        call_order: (mode == "CO").then(|| "COfromCO".into()),
        quantities: Some(BTreeMap::from([
            (
                "position_1_0".into(),
                Decimal::parse("23.40").ok_or("quantity")?,
            ),
            (
                "position_1_1".into(),
                Decimal::parse("68.13").ok_or("quantity")?,
            ),
        ])),
    };
    Ok(doc.prepare_purchase(&ISSUE, &input)?)
}

fn rejected(doc: &Document, ordinary: &Document) -> Result<(), Box<dyn Error>> {
    let first = "position_1_0";
    for (source, number, call, key, qty, expected) in [
        (
            ordinary,
            "B&125",
            Some("COfromCO"),
            first,
            "1",
            "phase.transition",
        ),
        (doc, "B&125", Some("COfromOffer"), first, "1", "phase.input"),
        (doc, "1234567890123456", None, first, "1", "phase.number"),
        (doc, "B&125", None, "unknown", "1", "phase.id"),
        (doc, "B&125", None, first, "180.68", "phase.quantity"),
        (doc, "B&125", None, first, "0", "phase.quantity"),
        (doc, "B&125", None, first, "-1", "phase.quantity"),
        (doc, "B&125", None, first, "0.001", "phase.quantity"),
    ] {
        let input = Purchase {
            number: Some(number.into()),
            call_order: call.map(str::to_owned),
            quantities: Some(BTreeMap::from([(
                key.into(),
                Decimal::parse(qty).ok_or("quantity")?,
            )])),
        };
        let failure = source.prepare_purchase(&ISSUE, &input).err();
        assert_eq!(failure.map(|e| e.code), Some(expected));
    }
    Ok(())
}

fn check_output(doc: &Document, response: &Document, mode: &str) -> Result<(), Box<dyn Error>> {
    let result = derive(doc, mode)?;
    assert!(result.document.as_bytes() == response.as_bytes());
    let open = result.open.iter().map(|d| d.code).collect::<Vec<_>>();
    let required: &[&str] = match mode {
        "draft" => &["phase.number", "phase.items"],
        "unkeyed" => &["phase.reference"],
        _ => &[],
    };
    assert_eq!(open, required);
    assert_eq!(response.check_rules()?, []);
    Ok(())
}

fn verify(schema: &Schema, row: &[&str; 7]) -> Result<(), Box<dyn Error>> {
    let &[_, source, path, version, mode, expected, ordinary] = row;
    let original = fs::read(source)?;
    let doc = Document::read(&original);
    let response = Document::read(&fs::read(path)?);
    let profile = response.profile().ok_or("missing call order profile")?;
    assert_eq!((profile.version, profile.phase), (version, "96"));
    assert_eq!(schema.validate(&response).is_empty(), mode != "invalid");
    if mode == "CO" {
        rejected(&doc, &Document::read(&fs::read(ordinary)?))?;
    }
    if !matches!(mode, "pair" | "invalid") {
        assert_eq!(schema.validate(&doc), []);
        check_output(&doc, &response, mode)?;
    }
    if !matches!(mode, "draft" | "unkeyed") {
        let issues = doc.check_order(&response)?;
        let sites = issues
            .iter()
            .map(|d| format!("{}@{}:{}", d.code, d.line, d.column))
            .collect::<Vec<_>>();
        assert_eq!(
            sites.join(","),
            if expected == "-" { "" } else { expected },
            "{path}"
        );
        assert!(issues.iter().all(|d| d.message.contains('§')));
    }
    assert!(doc.as_bytes() == original);
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("purchase-calls/cases.tsv"))?;
    assert_eq!(cases.lines().count(), 88);
    let mut schemas = HashMap::new();
    for line in cases.lines() {
        let parts = line.split('\t').collect::<Vec<_>>();
        let row: &[&str; 7] = parts.as_slice().try_into()?;
        let schema = match schemas.entry(row[0]) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => entry.insert(Schema::compile(row[0])?),
        };
        verify(schema, row)?;
    }
    Ok(())
}
