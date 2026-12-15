use bimrails_gaeb::{Bidder, Decimal, Document, IssueData, Schema, TimeBid};
use std::{collections::HashMap, error::Error, fs, path::Path};

const ISSUE: IssueData<'_> = IssueData {
    date: "2026-11-17",
    program: "AVA Prüfung & Partner 1.2",
    boq_id: None,
};

fn supplied(table: &str) -> Result<TimeBid, Box<dyn Error>> {
    let mut bid = TimeBid {
        time: Some("14:09:38".into()),
        program_name: Some("nextbau".into()),
        bid_date: Some("2013-08-26".into()),
        bidder: Some(Bidder {
            name: "Muster-Bauunternehmen GmbH".into(),
            street: "Schillerplatz 1".into(),
            postal_code: "99423".into(),
            city: "Weimar".into(),
        }),
        ..TimeBid::default()
    };
    for row in table.lines() {
        let fields: Vec<_> = row.split('\t').collect();
        let &[key, field, amount] = fields.as_slice() else {
            return Err("invalid rate".into());
        };
        let rates = match field {
            "BidUpDownPct" => &mut bid.percentages,
            "UP" => &mut bid.prices,
            "Markup" => &mut bid.markups,
            _ => return Err("unexpected time bid value".into()),
        };
        rates.insert(key.into(), Decimal::parse(amount).ok_or("invalid amount")?);
    }
    Ok(bid)
}

fn rejections(doc: &Document, bid: &TimeBid, category: &str) -> Result<(), Box<dyn Error>> {
    let mut time = bid.clone();
    time.time = Some("24:00:01".into());
    let mut program = bid.clone();
    program.program_name = Some("a".repeat(61));
    let mut calendar = bid.clone();
    calendar.bid_date = Some("2026-02-29".into());
    let mut bidder = bid.clone();
    bidder.bidder.as_mut().ok_or("missing bidder")?.name = "x".repeat(41);
    for (data, code) in [
        (time, "phase.time"),
        (program, "phase.program-name"),
        (calendar, "phase.bid-date"),
        (bidder, "phase.bidder"),
    ] {
        assert_eq!(
            doc.prepare_time_bid(&ISSUE, &data).err().map(|d| d.code),
            Some(code)
        );
    }
    for (field, key, value, expected) in [
        ("percent", "unknown", "0", "phase.id"),
        ("percent", category, "0.0000001", "phase.percent"),
        ("percent", category, "1000.000001", "phase.percent"),
        (
            "price",
            bid.prices.keys().next().ok_or("missing price")?,
            "0.0001",
            "phase.price",
        ),
        (
            "markup",
            bid.markups.keys().next().ok_or("missing markup")?,
            "0.0000001",
            "phase.markup",
        ),
        ("percent", category, "1.00", "phase.level"),
    ] {
        let mut data = bid.clone();
        let values = match field {
            "price" => &mut data.prices,
            "markup" => &mut data.markups,
            _ => &mut data.percentages,
        };
        values.insert(key.into(), Decimal::parse(value).ok_or("invalid rate")?);
        let err = doc
            .prepare_time_bid(&ISSUE, &data)
            .err()
            .ok_or("bad time bid accepted")?;
        assert_eq!(err.code, expected);
        assert!(err.line > 0 && err.column > 0);
    }
    Ok(())
}

fn prepare(doc: &Document, table: &str, mode: &str) -> Result<Document, Box<dyn Error>> {
    let mut bid = supplied(table)?;
    let mut expected = Vec::new();
    if mode == "draft" {
        expected.extend([
            "phase.time",
            "phase.program-name",
            "phase.bidder",
            "phase.bid-date",
        ]);
        expected.extend(std::iter::repeat_n("phase.percent", bid.percentages.len()));
        expected.extend(std::iter::repeat_n("phase.price", bid.prices.len()));
        expected.extend(std::iter::repeat_n("phase.markup", bid.markups.len()));
        bid = TimeBid::default();
    } else if mode == "partial" {
        let (category, _) = table.split_once('\t').ok_or("missing category")?;
        rejections(doc, &bid, category)?;
        assert!(bid.percentages.remove(category).is_some());
        expected.push("phase.percent");
    }
    let result = doc.prepare_time_bid(&ISSUE, &bid)?;
    if mode == "draft" {
        let generic = doc.derive("84Z", &ISSUE)?;
        assert!(generic.document.as_bytes() == result.document.as_bytes());
        assert_eq!(generic.open, result.open);
    }
    assert!(result.open.iter().all(|d| d.line > 0 && d.column > 0));
    let mut found: Vec<_> = result.open.iter().map(|d| d.code).collect();
    expected.sort_unstable();
    found.sort_unstable();
    assert_eq!(found, expected);
    Ok(result.document)
}

fn verify(schemas: &HashMap<&str, Schema>, row: &[&str; 8]) -> Result<(), Box<dyn Error>> {
    let &[xsd, target, source, path, table, mode, sites, valid] = row;
    let original = fs::read(source)?;
    let raw = fs::read(path)?;
    let doc = Document::read(&original);
    let reply = Document::read(&raw);
    assert_eq!(schemas[xsd].validate(&doc), [], "{source}");
    assert_eq!(
        schemas[target].validate(&reply).is_empty(),
        valid == "True",
        "{path}"
    );
    if matches!(mode, "draft" | "partial" | "full") {
        let issued = prepare(&doc, &fs::read_to_string(table)?, mode)?;
        assert!(issued.as_bytes() == raw, "{path}");
    }
    if mode != "draft" {
        let mut found: Vec<_> = doc
            .check_time_bid(&reply)?
            .iter()
            .map(|d| format!("{}@{}:{}", d.code, d.line, d.column))
            .collect();
        let mut expected: Vec<_> = sites.split_whitespace().collect();
        found.sort_unstable();
        expected.sort_unstable();
        assert_eq!(found, expected, "{path}");
    }
    assert!(doc.as_bytes() == original && reply.as_bytes() == raw);
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let table = fs::read_to_string(root.join("time-bid/cases.tsv"))?;
    let mut schemas = HashMap::new();
    let mut count = 0;
    for line in table.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let row: &[&str; 8] = fields.as_slice().try_into()?;
        for key in &row[..2] {
            if let std::collections::hash_map::Entry::Vacant(slot) = schemas.entry(*key) {
                slot.insert(Schema::compile(key)?);
            }
        }
        verify(&schemas, row)?;
        count += usize::from(row[5] == "full");
    }
    assert!(count >= 50);
    Ok(())
}
