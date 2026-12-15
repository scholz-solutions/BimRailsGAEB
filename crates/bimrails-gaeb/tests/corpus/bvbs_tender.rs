use bimrails_gaeb::{Decimal, Document, IssueData, Schema, version};
use std::{error::Error, fs, path::Path};

fn table(request: &Document, bid: &Document, expected: &str) -> Result<(), Box<dyn Error>> {
    assert_eq!(request.check_bid(bid)?, []);
    let rows = request.compare_bids(&[bid])?;
    assert_eq!(rows.len(), 74);
    assert_eq!(rows.len(), expected.lines().count());
    for (row, line) in rows.into_iter().zip(expected.lines()) {
        let fields: Vec<_> = line.split('\t').collect();
        let &[oz, rate, amount] = fields.as_slice() else {
            return Err("invalid tender prices".into());
        };
        let mut parts = row.number.categories;
        parts.push(row.number.item);
        parts.extend(row.number.index);
        assert_eq!(parts.join("."), oz);
        let [cell] = row.offers.as_slice() else {
            return Err("missing bid column".into());
        };
        let price = cell.unit_price.as_ref().or(cell.markup_percent.as_ref());
        assert_eq!(
            price.map(Decimal::value),
            Some(Decimal::parse(rate).ok_or("invalid rate")?.value())
        );
        let total = if amount == "-" { "0" } else { amount };
        assert_eq!(
            cell.contribution.as_ref(),
            Some(Decimal::parse(total).ok_or("invalid amount")?.value())
        );
    }
    Ok(())
}

fn net_totals(dir: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(dir.join("totals.tsv"))?;
    assert_eq!(cases.lines().count(), 19);
    for line in cases.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let &[xsd, path, _, "84", source, reference] = fields.as_slice() else {
            return Err("invalid tender totals".into());
        };
        let request = Document::read(&fs::read(source)?);
        let bid = Document::read(&fs::read(path)?);
        assert_eq!(Schema::compile(xsd)?.validate(&bid), []);
        let totals = request.bid_totals(&bid);
        if path.ends_with("-mismatch.X84") {
            assert_eq!(totals.err().map(|e| e.code), Some("bid.project"));
            continue;
        }
        let actual = totals?;
        let expected = fs::read_to_string(reference)?;
        assert_eq!(actual.len(), expected.lines().count());
        for (i, (result, line)) in actual.iter().zip(expected.lines()).enumerate() {
            let (id, value) = line.split_once('\t').ok_or("invalid net amount")?;
            assert_eq!(result.id, id);
            if path.ends_with("-incomplete.X84") && i < 4 {
                assert!(result.total.is_none());
            } else {
                assert_eq!(result.total, Some(value.parse()?));
            }
        }
    }
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let dir = root.join("bvbs-tender");
    net_totals(&dir)?;
    let cases = fs::read_to_string(dir.join("probe.tsv"))?;
    let rows: Vec<_> = cases
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .collect();
    assert_eq!(rows.len(), 8);
    for pair in rows.as_chunks::<2>().0 {
        let (v, source) = (pair[0][2], pair[0][4]);
        let raw = fs::read(source)?;
        let doc = Document::read(&raw);
        let mut issue = IssueData {
            date: "2026-11-17",
            program: &format!("bimrails-gaeb {}", version()),
            boq_id: None,
        };
        if v != "3.1" {
            let (request, bid) = doc.export_tender(&issue)?;
            for result in [request, bid] {
                assert_eq!(result.open.len(), 1);
                assert_eq!(result.open[0].code, "phase.key");
            }
            issue.boq_id = Some("a6371bdd-7fdc-4b7e-a88c-109205ede7cb");
        }
        let (request, bid) = doc.export_tender(&issue)?;
        assert!(doc.as_bytes() == raw);
        for (row, result) in pair.iter().zip([request, bid]) {
            assert_eq!(result.open, []);
            assert_eq!(result.document.diagnostics(), []);
            assert_eq!(result.document.check_rules()?, []);
            assert_eq!(Schema::compile(row[0])?.validate(&result.document), []);
            assert!(result.document.to_bytes().as_ref() == fs::read(row[1])?);
        }
        let request = Document::read(&fs::read(pair[0][1])?);
        let bid = Document::read(&fs::read(pair[1][1])?);
        table(
            &request,
            &bid,
            &fs::read_to_string(dir.join(format!("{v}.tsv")))?,
        )?;
    }
    Ok(())
}
