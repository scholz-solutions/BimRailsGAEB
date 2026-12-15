use bimrails_gaeb::{Decimal, Document, EstimateData, IssueData, Schema};
use std::{error::Error, fs, path::Path};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let issue = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        boq_id: None,
    };
    let mut estimate = EstimateData::default();
    let mut amounts = vec![];
    let table = fs::read_to_string(root.join("preparation/data.tsv"))?;
    for row in table.lines().skip(1) {
        let terms: Vec<_> = row.split('\t').collect();
        let &[key, up, it] = terms.as_slice() else {
            return Err("wrong estimate reference".into());
        };
        estimate.prices.insert(
            key.to_owned(),
            Decimal::parse(up).ok_or("invalid estimate price")?,
        );
        amounts.push(it);
    }
    assert_eq!(estimate.prices.len(), 11);
    let cases = fs::read_to_string(root.join("estimates/cases.tsv"))?;
    assert_eq!(cases.lines().count(), 6);
    for row in cases.lines() {
        let cols: Vec<_> = row.split('\t').collect();
        let &[schema, source, target, expected] = cols.as_slice() else {
            return Err("invalid estimate case".into());
        };
        let raw = fs::read(source)?;
        let doc = Document::read(&raw);
        assert_eq!(Schema::compile(schema)?.validate(&doc), []);
        let draft = doc.derive("82", &issue)?;
        assert_eq!(draft.open.len(), 11);
        assert!(draft.open.iter().all(|err| err.code == "phase.price"));
        assert!(
            !draft
                .document
                .decimals()
                .iter()
                .any(|v| matches!(v.name, "UP" | "IT" | "Total"))
        );
        let result = doc.prepare_estimate(&issue, &estimate)?;
        assert_eq!(result.open, []);
        let bill = result.document;
        assert_eq!(Schema::compile(target)?.validate(&bill), []);
        assert_eq!(fs::read(expected)?, bill.as_bytes());
        let values = |k| {
            bill.decimals()
                .iter()
                .filter(|v| v.name == k)
                .map(|v| v.number.lexical())
                .collect::<Vec<_>>()
        };
        assert_eq!(values("IT"), amounts);
        assert_eq!(values("Total"), ["48626.73", "48626.73"]);
        let mut bad = estimate.clone();
        bad.prices
            .insert("unknown".into(), Decimal::parse("0").ok_or("zero")?);
        assert_eq!(
            doc.prepare_estimate(&issue, &bad)
                .err()
                .ok_or("unknown ID accepted")?
                .code,
            "phase.id"
        );
        assert_eq!(doc.as_bytes(), raw);
    }
    Ok(())
}
