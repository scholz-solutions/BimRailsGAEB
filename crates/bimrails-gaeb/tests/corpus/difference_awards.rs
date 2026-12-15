use super::awards::{amounts, choices};
use bimrails_gaeb::{Document, IssueData, Schema};
use std::{error::Error, fs, path::Path};

const NAME: &str = "Hauptangebot Bären & Söhne <02>";

fn case(root: &Path, row: &[&str; 10]) -> Result<(), Box<dyn Error>> {
    let &[
        key,
        source,
        bid,
        x84,
        primary,
        other,
        x86,
        contract,
        changed,
        point,
    ] = row;
    let raw = [
        fs::read(source)?,
        fs::read(bid)?,
        fs::read(primary)?,
        fs::read(other)?,
        fs::read(contract)?,
        fs::read(changed)?,
    ];
    let docs = raw.each_ref().map(|bytes| Document::read(bytes));
    let [request, offer, base, wrong, order, altered] = &docs;
    for (xsd, pair) in [(x84, [base, wrong]), (x86, [order, altered])] {
        let schema = Schema::compile(xsd)?;
        for doc in pair {
            assert_eq!(schema.validate(doc), []);
        }
    }
    let table = fs::read_to_string(root.join(format!("awards/{key}.tsv")))?;
    let decisions = choices(&table, false)?;
    let issue = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        ..IssueData::default()
    };
    let selected = (NAME, base);
    let result = request.award_difference(&issue, offer, selected, &decisions)?;
    assert_eq!(result.open, []);
    assert!(order.as_bytes() == result.document.as_bytes());
    assert_eq!(result.document.check_rules()?, []);
    amounts(&result.document, &table)?;
    assert_eq!(request.check_difference_award(offer, selected, order)?, []);
    let issues = request.check_difference_award(offer, selected, altered)?;
    assert!(
        issues
            .iter()
            .any(|d| d.code == "award.price" && format!("{}:{}", d.line, d.column) == point)
    );
    for (reference, code) in [
        (("Unbekannt", base), "alternative.reference"),
        ((NAME, wrong), "phase.bidder"),
    ] {
        let error = request
            .award_difference(&issue, offer, reference, &decisions)
            .err()
            .ok_or("accepted an unrelated base")?;
        assert_eq!(error.code, code);
    }
    for (doc, input) in docs.iter().zip(raw) {
        assert!(doc.as_bytes() == input);
    }
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("difference_awards/cases.tsv"))?;
    assert_eq!(cases.lines().count(), 3);
    for line in cases.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        case(root, fields.as_slice().try_into()?)?;
    }
    Ok(())
}
