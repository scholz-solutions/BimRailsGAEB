use bimrails_gaeb::{AwardData, Document, IssueData, Schema};
use std::{error::Error, fs, path::Path};

fn section(request: &Document, offer: &Document, order: &Document) -> Result<(), Box<dyn Error>> {
    let issue = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        ..IssueData::default()
    };
    let data = AwardData {
        contract_number: Some("BR-2026".into()),
        contract_date: Some(issue.date.into()),
        alternatives: [("1".into(), "0".into()), ("100".into(), "1".into())].into(),
        provisional: ["DBDGLNJI", "DBDGKKHI", "DBDGCAPI", "DBDGJCCI", "DAKAABIA"]
            .map(|key| (key.into(), true))
            .into(),
        ..AwardData::default()
    };
    let result = request.award_bid(&issue, offer, &data)?;
    assert_eq!(result.open, []);
    assert!(result.document.as_bytes() == order.as_bytes());
    assert_eq!(order.check_rules()?, []);
    let totals = order.bill_totals()?;
    assert_eq!(totals.len(), 1);
    assert_eq!(totals[0].net, Some("1421001810.05".parse()?));
    assert_eq!(totals[0].gross, Some("1690992153.96".parse()?));
    Ok(())
}

fn verify(schema: &Schema, row: &[&str; 6]) -> Result<(), Box<dyn Error>> {
    let &[_, source, bid, contract, code, expected] = row;
    let inputs = [fs::read(source)?, fs::read(bid)?, fs::read(contract)?];
    let [request, offer, order] = inputs.each_ref().map(|bytes| Document::read(bytes));
    assert_eq!(schema.validate(&order), [], "{contract}");
    if Path::new(contract).ends_with("section.X86") {
        section(&request, &offer, &order)?;
    }
    let issues = request.check_award(&offer, &order)?;
    if code == "-" {
        assert_eq!(issues, [], "{contract}");
    } else {
        for point in expected.split_whitespace() {
            assert!(
                issues
                    .iter()
                    .any(|d| d.code == code && format!("{}:{}", d.line, d.column) == point),
                "{contract} {code} at {point} {issues:?}"
            );
        }
    }
    for (doc, input) in [request, offer, order].iter().zip(inputs) {
        assert!(doc.as_bytes() == input, "{contract}");
    }
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("award_pairs/cases.tsv"))?;
    assert_eq!(cases.lines().count(), 141);
    let mut previous = "";
    let mut schema = None;
    for line in cases.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let row: &[&str; 6] = fields.as_slice().try_into()?;
        if row[0] != previous {
            schema = Some(Schema::compile(row[0])?);
            previous = row[0];
        }
        verify(schema.as_ref().ok_or("missing contract schema")?, row)?;
    }
    Ok(())
}
