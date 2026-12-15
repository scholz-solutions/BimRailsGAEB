use bimrails_gaeb::{Document, IssueData, Schema};
use std::{
    collections::{HashMap, hash_map::Entry},
    error::Error,
    fs,
    path::Path,
};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("calculations/cases.tsv"))?;
    let mut schemas = HashMap::new();
    assert_eq!(cases.lines().count(), 46);
    for line in cases.lines() {
        let [x, a, y, b, expected, target]: [&str; 6] = line
            .split('\t')
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "calculation manifest")?;
        let bill = Document::read(&fs::read(a)?);
        let costs = Document::read(&fs::read(b)?);
        for (xsd, doc) in [(x, &bill), (y, &costs)] {
            let schema = match schemas.entry(xsd) {
                Entry::Occupied(hit) => hit.into_mut(),
                Entry::Vacant(slot) => slot.insert(Schema::compile(xsd)?),
            };
            assert!(schema.validate(doc).is_empty(), "{b}");
        }
        let mut got: Vec<_> = bill
            .check_calculation(&costs)?
            .iter()
            .map(|e| format!("{}@{}:{}", e.code, e.line, e.column))
            .collect();
        got.sort_unstable();
        let wanted = if expected.starts_with('!') {
            ""
        } else {
            expected.trim_matches('-')
        };
        assert_eq!(got.join(","), wanted, "{b}");
        imported(&bill, &costs, &schemas[x], expected, target)?;
        assert_eq!(bill.as_bytes(), fs::read(a)?);
        assert_eq!(costs.as_bytes(), fs::read(b)?);
        assert!(bill.check_calculation(&bill).is_err());
    }
    Ok(())
}

fn imported(
    bill: &Document,
    costs: &Document,
    schema: &Schema,
    expected: &str,
    target: &str,
) -> Result<(), Box<dyn Error>> {
    let issue = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        boq_id: None,
    };
    assert!(
        costs
            .derive("80", &issue)
            .is_err_and(|e| e.code == "phase.bill")
    );
    let answer = bill.import_calculation(&issue, costs);
    if target == "-" {
        let code = expected
            .trim_start_matches('!')
            .split('@')
            .next()
            .ok_or("error code")?;
        assert!(answer.is_err_and(|e| e.code == code));
    } else {
        let answer = answer?;
        assert_eq!(answer.open, []);
        let result = answer.document;
        assert_eq!(result.profile(), bill.profile());
        assert_eq!(schema.validate(&result), []);
        assert_eq!(result.check_calculation(costs)?, []);
        assert_eq!(result.as_bytes(), fs::read(target)?);
        assert_eq!(
            result
                .import_calculation(&issue, costs)?
                .document
                .as_bytes(),
            result.as_bytes()
        );
    }

    Ok(())
}
