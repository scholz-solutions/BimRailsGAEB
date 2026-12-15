use bimrails_gaeb::{Decimal, Document, IssueData, Schema};
use std::{
    collections::{BTreeMap, HashMap, hash_map::Entry},
    error::Error,
    fs,
    path::Path,
};

fn pair(
    source: &Document,
    bill: &Document,
    billed: &str,
    local: &str,
) -> Result<(), Box<dyn Error>> {
    let count = bill
        .check_rules()?
        .iter()
        .filter(|d| d.code == "item.lump-invoice")
        .count();
    assert_eq!(count, local.parse::<usize>()?);
    let diagnostics = source.check_invoice(bill)?;
    if billed == "-" {
        assert_eq!(diagnostics, []);
    } else {
        let [issue] = diagnostics.as_slice() else {
            return Err(format!(
                "expected one invoice.lump-quantity at {billed}, got {diagnostics:?}"
            )
            .into());
        };
        assert_eq!(issue.code, "invoice.lump-quantity");
        assert_eq!(format!("{}:{}", issue.line, issue.column), billed);
    }
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let issue = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        ..IssueData::default()
    };
    let cases = fs::read_to_string(root.join("invoice_lump/cases.tsv"))?;
    assert_eq!(cases.lines().count(), 35);
    let mut schemas = HashMap::new();
    for row in cases.lines() {
        let [x, y, _, phase, dir, key, qty, billed, order, local]: [&str; 10] = row
            .split('\t')
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "invalid lump sum case")?;
        for xsd in [x, y] {
            if let Entry::Vacant(slot) = schemas.entry(xsd) {
                slot.insert(Schema::compile(xsd)?);
            }
        }
        let case = Path::new(dir);
        let raw = fs::read(case.join("contract.xml"))?;
        let source = Document::read(&raw);
        let bill = Document::read(&fs::read(case.join("bill.xml"))?);
        let header = Document::read(&fs::read(case.join("details.xml"))?);
        assert_eq!(schemas[x].validate(&source), []);
        assert_eq!(schemas[y].validate(&bill), []);
        assert_eq!(schemas[y].validate(&header), []);
        pair(&source, &bill, billed, local)?;
        let quantities = BTreeMap::from([(
            key.to_owned(),
            Decimal::parse(qty).ok_or("invalid BillQty")?,
        )]);
        let result = source.prepare_invoice(phase, &issue, &quantities, Some(&header));
        if billed == "-" {
            check_issued(&source, &schemas[y], case, qty, result?)?;
        } else {
            let error = result.err().ok_or("accepted excess lump sum quantity")?;
            assert_eq!(error.code, "phase.quantity");
            assert_eq!(format!("{}:{}", error.line, error.column), order);
        }
        assert!(source.as_bytes() == raw);
    }
    Ok(())
}

fn check_issued(
    source: &Document,
    schema: &Schema,
    case: &Path,
    qty: &str,
    issued: bimrails_gaeb::Derivation,
) -> Result<(), Box<dyn Error>> {
    assert_eq!(issued.open, []);
    let doc = issued.document;
    assert_eq!(source.check_invoice(&doc)?, []);
    assert_eq!(schema.validate(&doc), []);
    assert!(
        doc.decimals()
            .iter()
            .filter(|f| f.name == "BillQty")
            .map(|f| f.number.lexical())
            .eq([qty])
    );
    assert!(doc.as_bytes() == fs::read(case.join("issued.xml"))?);
    Ok(())
}
