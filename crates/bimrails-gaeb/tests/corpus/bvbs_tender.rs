use bimrails_gaeb::{Decimal, Document, IssueData, Schema, bid_subtotal, version};
use std::{error::Error, fs, path::Path};

// BVBS AVA §1.2, PDF 46 pp. 3–10, archives 48 and 49.
fn printed_notes(source: &[u8], request: &Document, bid: &Document) -> Result<(), Box<dyn Error>> {
    let source = roxmltree::Document::parse(str::from_utf8(source)?)?;
    let request = roxmltree::Document::parse(str::from_utf8(request.as_bytes())?)?;
    let bid = roxmltree::Document::parse(str::from_utf8(bid.as_bytes())?)?;
    super::bvbs_import::printed_notes(&request);
    let extra = |n: &roxmltree::Node<'_, '_>| n.tag_name().name() == "AddText";
    let expected = source.descendants().filter(extra);
    let actual = request.descendants().filter(extra);
    assert_eq!(expected.clone().count(), 9);
    assert_eq!(actual.clone().count(), 9);
    for (a, b) in expected.zip(actual) {
        assert_eq!(a.descendants().count(), b.descendants().count());
        for (old, new) in a.descendants().zip(b.descendants()) {
            assert_eq!(old.ancestors().count(), new.ancestors().count());
            assert_eq!(old.tag_name().name(), new.tag_name().name());
            assert_eq!(old.text(), new.text());
            assert!(old.attributes().eq(new.attributes()));
        }
    }
    assert!(
        bid.descendants()
            .all(|n| !matches!(n.tag_name().name(), "AddText" | "image"))
    );
    Ok(())
}

fn table(request: &Document, bid: &Document, expected: &str) -> Result<(), Box<dyn Error>> {
    assert_eq!(request.check_bid(bid)?, []);
    let rows = request.compare_bids(&[bid])?;
    let path = ["1", "10", "20"].map(str::to_owned);
    let subtotal = bid_subtotal(&rows, 0, &path).ok_or("missing BVBS subtotal")?;
    super::bvbs_ava::section_surcharge(&request.bid_totals(bid)?, &subtotal)?;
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

fn check_declared(request: &Document, bid: &Document, path: &str) -> Result<(), Box<dyn Error>> {
    let issues = request.check_bid(bid)?;
    let count = |code: &str| issues.iter().filter(|d| d.code == code).count();
    // BVBS 46 pp. 29–31, 43 and archives 48/49.
    let missing = path.ends_with("-incomplete.X84") || path.ends_with("-mismatch.X84");
    if missing || path.ends_with("-stale.X84") {
        assert_eq!(count("bid.amount"), if missing { 62 } else { 63 });
        assert_eq!(count("bid.basis"), 6);
        let sums = if missing { 20 } else { 26 };
        assert_eq!(count("bid.total"), sums);
        let project = usize::from(path.ends_with("-mismatch.X84"));
        assert_eq!(count("bid.project"), project);
        assert_eq!(count("bid.gross"), usize::from(!missing));
        let unanswered = usize::from(missing && bid.profile().is_some_and(|p| p.version != "3.1"));
        assert_eq!(count("bid.offer-missing"), unanswered);
        assert_eq!(
            issues.len(),
            sums + project + unanswered + if missing { 68 } else { 70 }
        );
    } else {
        assert_eq!(issues, []);
    }
    Ok(())
}

fn declared_sums(dir: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(dir.join("sums.tsv"))?;
    assert_eq!(cases.lines().count(), 78);
    let mut schemas = std::collections::HashMap::new();
    for line in cases.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let &[xsd, path, _, phase, source, expected] = fields.as_slice() else {
            return Err("invalid sum probe".into());
        };
        let bid = Document::read(&fs::read(path)?);
        if let std::collections::hash_map::Entry::Vacant(slot) = schemas.entry(xsd) {
            slot.insert(Schema::compile(xsd)?);
        }
        assert_eq!(schemas[xsd].validate(&bid), []);
        if phase == "83" {
            assert_eq!(expected, "request");
            assert_eq!(bid.check_rules()?, []);
            continue;
        }
        let request = Document::read(&fs::read(source)?);
        let issues = request.check_bid(&bid)?;
        let mut sites = Vec::new();
        for d in issues {
            assert!(d.message.contains('§'));
            sites.push(format!("{}@{}:{}", d.code, d.line, d.column));
        }
        let mut reference: Vec<_> = expected.split(',').filter(|s| *s != "-").collect();
        sites.sort_unstable();
        reference.sort_unstable();
        assert_eq!(sites, reference, "{path}");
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
        check_declared(&request, &bid, path)?;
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
    declared_sums(&dir)?;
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
        if v == "3.3" {
            printed_notes(&raw, &request.document, &bid.document)?;
        }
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
