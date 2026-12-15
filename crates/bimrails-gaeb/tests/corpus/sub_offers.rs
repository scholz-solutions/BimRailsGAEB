use bimrails_gaeb::{BidData, Decimal, Diagnostic, Document, IssueData, Schema, SubBid};
use std::{collections::BTreeMap, error::Error, fs, path::Path};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const ISSUE: IssueData<'_> = IssueData {
    date: "2026-11-17",
    program: "AVA Prüfung & Partner 1.2",
    boq_id: None,
};

pub(super) fn values(item: &str, free: bool, mode: &str) -> Result<BTreeMap<(String, u8), SubBid>> {
    let mut bids = BTreeMap::new();
    if mode == "empty" {
        return Ok(bids);
    }
    let mut first = SubBid {
        price: Decimal::parse("1250.000"),
        ..SubBid::default()
    };
    if free && mode != "quantity" {
        first.quantity = Decimal::parse("2.000");
    }
    if mode != "components" {
        for amount in ["500.000", "350.000", "400.000", "0.000"] {
            first
                .components
                .push(Some(Decimal::parse(amount).ok_or("invalid component")?));
        }
    }
    if mode != "second" {
        bids.insert((item.into(), 1), first);
    }
    if mode != "price" {
        bids.insert(
            (item.into(), 2),
            SubBid {
                price: Decimal::parse("1000.000"),
                ..SubBid::default()
            },
        );
    }
    Ok(bids)
}

fn reject(request: &Document, denied: &Document, item: &str, data: &mut BidData) -> Result<()> {
    let price = |value| SubBid {
        price: Decimal::parse(value),
        ..SubBid::default()
    };
    let qty = |value| SubBid {
        quantity: Decimal::parse(value),
        ..SubBid::default()
    };
    let split = |value: Option<&str>, n| SubBid {
        price: value.and_then(Decimal::parse),
        components: vec![Decimal::parse("0"); n],
        ..SubBid::default()
    };
    let mut invalid = vec![
        (request, "unknown", 1, price("1"), "phase.id"),
        (request, item, 3, price("1"), "phase.id"),
        (denied, item, 2, price("1"), "phase.input"),
        (request, item, 2, qty("33"), "phase.input"),
        (request, item, 2, price("0.0001"), "phase.input"),
        (request, item, 2, price("10000000000"), "phase.input"),
        (request, item, 1, split(None, 4), "phase.components"),
        (request, item, 1, split(Some("0"), 5), "phase.components"),
        (request, item, 1, split(Some("0"), 7), "phase.components"),
    ];
    if request.profile().is_some_and(|p| p.version != "3.1") {
        invalid.extend([
            (request, item, 1, split(Some("1"), 4), "phase.components"),
            (request, item, 1, qty("0.0001"), "phase.input"),
            (request, item, 1, qty("100000000"), "phase.input"),
        ]);
    }
    for (doc, key, num, value, code) in invalid {
        data.subitems = [((key.into(), num), value)].into();
        let err = doc
            .prepare_bid(&ISSUE, data)
            .err()
            .ok_or("accepted invalid subitem")?;
        assert_eq!(err.code, code);
    }
    Ok(())
}

fn diagnostics(issues: &[Diagnostic], expected: &str, case: &str) {
    let mut actual: Vec<_> = issues
        .iter()
        .map(|d| format!("{}@{}:{}", d.code, d.line, d.column))
        .collect();
    actual.sort_unstable();
    assert_eq!(actual.join(","), expected.trim_matches('-'), "{case}");
}

fn edition(root: &Path, line: &str) -> Result<()> {
    let fields: Vec<_> = line.split('\t').collect();
    let &[key, v, label, owner, item] = fields.as_slice() else {
        return Err("invalid subitem edition".into());
    };
    let folder = root.join("sub_offers").join(key);
    let read = |stem: &str, phase: u8| -> Result<Document> {
        Ok(Document::read(&fs::read(
            folder.join(format!("{stem}.X{phase}")),
        )?))
    };
    let series = label.get(4..6).ok_or("invalid BVBS reference")?;
    let table = fs::read_to_string(root.join(format!("bvbs-offer/{series}.tsv")))?;
    let mut data = super::bvbs_offer::input(&table)?;
    let terms = fs::read_to_string(root.join(format!("awards/{label}.tsv")))?;
    let award = super::awards::choices(&terms, owner == "True")?;
    reject(&read("request", 83)?, &read("denied", 83)?, item, &mut data)?;
    let pairs = fs::read_to_string(folder.join("pairs.tsv"))?;
    assert_eq!(pairs.lines().count(), if v == "3.1" { 12 } else { 14 });
    for case in pairs.lines() {
        let cols: Vec<_> = case.split('\t').collect();
        let &[mode, s, b, c, pending, expected] = cols.as_slice() else {
            return Err("invalid subitem case".into());
        };
        let source = read(s, 83)?;
        let bid = read(b, 84)?;
        if mode != "-" {
            data.subitems = values(item, v != "3.1", mode)?;
            let trial = source.prepare_bid(&ISSUE, &data)?;
            diagnostics(&trial.open, pending, case);
            assert!(trial.document.as_bytes() == bid.as_bytes(), "{case}");
        }
        let mut errors = source.check_bid(&bid)?;
        if c != "-" {
            assert_eq!(errors, [], "{case}");
            let order = read(c, 86)?;
            if mode == "full" {
                let done = source.award_bid(&ISSUE, &bid, &award)?;
                assert_eq!(done.open, []);
                assert!(done.document.as_bytes() == order.as_bytes(), "{case}");
            }
            errors = source.check_award(&bid, &order)?;
        }
        diagnostics(&errors, expected, case);
    }
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<()> {
    let folder = root.join("sub_offers");
    let probes = fs::read_to_string(folder.join("probe.tsv"))?;
    let mut previous = "";
    let mut schema = None;
    for row in probes.lines() {
        let mut columns = row.split('\t');
        let x = columns.next().ok_or("missing subitem schema")?;
        let path = columns.next().ok_or("missing subitem file")?;
        if x != previous {
            schema = Some(Schema::compile(x)?);
            previous = x;
        }
        let doc = Document::read(&fs::read(path)?);
        assert_eq!(
            schema.as_ref().ok_or("missing schema")?.validate(&doc),
            [],
            "{path}"
        );
    }
    let cases = fs::read_to_string(folder.join("cases.tsv"))?;
    assert_eq!(cases.lines().count(), 5);
    for line in cases.lines() {
        edition(root, line)?;
    }
    Ok(())
}
