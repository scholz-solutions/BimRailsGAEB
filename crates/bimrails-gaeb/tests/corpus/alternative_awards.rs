use super::awards::{amounts, choices};
use bimrails_gaeb::{Document, IssueData, Schema};
use std::{collections::HashMap, error::Error, fs, path::Path};

fn derive(
    root: &Path,
    key: &str,
    request: &Document,
    offer: &Document,
    order: &Document,
) -> Result<(), Box<dyn Error>> {
    let table = fs::read_to_string(root.join(format!("awards/{key}.tsv")))?;
    let decisions = choices(&table, key == "bvbs52-0")?;
    let issue = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        ..IssueData::default()
    };
    let result = request.award_bid(&issue, offer, &decisions)?;
    assert_eq!(result.open, []);
    assert!(order.as_bytes() == result.document.as_bytes());
    assert_eq!(result.document.check_rules()?, []);
    amounts(&result.document, &table)
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("alternative_awards/cases.tsv"))?;
    assert_eq!(cases.lines().count(), 40);
    let mut schemas = HashMap::new();
    for row in cases.lines() {
        let fields: Vec<_> = row.split('\t').collect();
        let &[key, _, x83, source, x85, bid, x86, contract, code, location] = fields.as_slice()
        else {
            return Err("invalid X85 award inputs".into());
        };
        let raw = [fs::read(source)?, fs::read(bid)?, fs::read(contract)?];
        let docs = raw.each_ref().map(|bytes| Document::read(bytes));
        for (xsd, doc) in [x83, x85, x86].into_iter().zip(&docs) {
            if let std::collections::hash_map::Entry::Vacant(slot) = schemas.entry(xsd) {
                slot.insert(Schema::compile(xsd)?);
            }
            assert_eq!(schemas[xsd].validate(doc), [], "{row}");
        }
        let [request, offer, order] = &docs;
        let issues = request.check_award(offer, order)?;
        if code == "-" {
            assert_eq!(issues, [], "{row}");
            derive(root, key, request, offer, order)?;
        } else {
            assert!(
                issues
                    .iter()
                    .any(|d| d.code == code && format!("{}:{}", d.line, d.column) == location),
                "{row} {issues:?}"
            );
        }
        if code == "phase.reference" {
            let error = request
                .award_bid(
                    &IssueData::default(),
                    offer,
                    &bimrails_gaeb::AwardData::default(),
                )
                .err()
                .ok_or("missing base offer accepted")?;
            assert_eq!(error.code, code);
        }
        for (doc, input) in docs.iter().zip(raw) {
            assert!(doc.as_bytes() == input);
        }
    }
    Ok(())
}
