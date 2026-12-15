use bigdecimal::BigDecimal;
use bimrails_gaeb::{CostApproach, Document, IssueData, Schema};
use std::{
    collections::{HashMap, hash_map::Entry},
    error::Error,
    fs,
    path::Path,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn compare(actual: &CostApproach, row: &str) -> Result<()> {
    let [item, key, unit, quantity, performance, value, price]: [&str; 7] = row
        .split('\t')
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "invalid cost approach")?;
    assert_eq!(actual.item_id, item);
    assert_eq!(actual.key, key);
    assert_eq!(actual.unit, unit);
    for (number, text) in [
        (&actual.quantity, quantity),
        (&actual.performance, performance),
        (&actual.value, value),
    ] {
        if text.is_empty() {
            assert!(number.is_none(), "{row}");
        } else {
            let decimal = number.as_ref().ok_or("missing cost operand")?;
            assert_eq!(decimal.lexical(), text, "{row}");
            assert_eq!(decimal.value(), &text.parse::<BigDecimal>()?, "{row}");
        }
    }
    let expected = (!price.is_empty())
        .then(|| price.parse::<BigDecimal>())
        .transpose()?;
    assert_eq!(actual.unit_cost, expected, "{row}");
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<()> {
    let cases = fs::read_to_string(root.join("cost_approaches/cases.tsv"))?;
    assert_eq!(cases.lines().count(), 69);
    let mut schemas = HashMap::new();
    for row in cases.lines() {
        let [xsd, path, valid, rule, expected]: [&str; 5] = row
            .split('\t')
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "invalid X52 import case")?;
        let schema = match schemas.entry(xsd) {
            Entry::Occupied(hit) => hit.into_mut(),
            Entry::Vacant(slot) => slot.insert(Schema::compile(xsd)?),
        };
        let raw = fs::read(path)?;
        let doc = Document::read(&raw);
        assert_eq!(schema.validate(&doc).is_empty(), valid == "1", "{path}");
        let codes: Vec<_> = doc
            .check_rules()?
            .iter()
            .map(|d| d.code)
            .filter(|s| s.starts_with("cost."))
            .collect();
        assert_eq!(codes.join(","), rule.trim_matches('-'), "{path}");
        if expected == "-" {
            assert!(
                doc.cost_approaches().is_err_and(|e| e.code == "cost.unit"),
                "{path}"
            );
        } else {
            let reference = fs::read_to_string(expected)?;
            let found = doc.cost_approaches()?;
            assert!(!found.is_empty(), "{path}");
            assert_eq!(found.len(), reference.lines().count(), "{path}");
            for (approach, line) in found.iter().zip(reference.lines()) {
                compare(approach, line)?;
            }
        }
        assert!(doc.as_bytes() == raw);
    }
    check_conflicts(root)
}

fn check_conflicts(root: &Path) -> Result<()> {
    let issue = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        ..IssueData::default()
    };
    for version in ["3.2", "3.3", "3.4"] {
        let out = root.join("cost_approaches");
        let raw = fs::read(out.join(format!("{version}-80-keys.xml")))?;
        let bill = Document::read(&raw);
        let costs = Document::read(&fs::read(out.join(format!("{version}-52-keys.xml")))?);
        assert_eq!(bill.check_calculation(&costs)?, []);
        let result = bill.import_calculation(&issue, &costs);
        assert!(result.is_err_and(|e| e.code == "cost.conflict"));
        assert!(bill.as_bytes() == raw);
    }
    Ok(())
}
