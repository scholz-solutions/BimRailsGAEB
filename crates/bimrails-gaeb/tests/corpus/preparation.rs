use bimrails_gaeb::{BidData, Bidder, Decimal, Document, IssueData, Schema};
use std::{error::Error, fs, path::Path};

pub(super) fn reference(table: &str) -> Result<BidData, Box<dyn Error>> {
    let mut rows = table.lines();
    let address: Vec<_> = rows.next().ok_or("missing address")?.split('\t').collect();
    let &[name, street, postal_code, city] = address.as_slice() else {
        return Err("invalid bidder address".into());
    };
    let mut data = BidData {
        bidder: Some(Bidder {
            name: name.into(),
            street: street.into(),
            postal_code: postal_code.into(),
            city: city.into(),
        }),
        ..BidData::default()
    };
    for row in rows {
        let parts: Vec<_> = row.split('\t').collect();
        let &[key, price, _] = parts.as_slice() else {
            return Err("invalid bid reference".into());
        };
        data.prices
            .insert(key.to_owned(), Decimal::parse(price).ok_or("invalid UP")?);
    }
    assert_eq!(data.prices.len(), 11);
    Ok(data)
}

fn numbers(bid: &Document, table: &str) -> Result<(), Box<dyn Error>> {
    let fields = |name| bid.decimals().iter().filter(move |v| v.name == name);
    assert!(fields("Qty").next().is_none());
    for (column, name) in [(1, "UP"), (2, "IT")] {
        let mut values = fields(name);
        for row in table.lines().skip(1) {
            let expected = row
                .split('\t')
                .nth(column)
                .and_then(Decimal::parse)
                .ok_or("invalid amount")?;
            assert_eq!(
                values.next().ok_or("missing amount")?.number.value(),
                expected.value()
            );
        }
        assert!(values.next().is_none());
    }
    assert_eq!(fields("Total").count(), 2);
    for total in fields("Total") {
        assert_eq!(
            total.number.value(),
            Decimal::parse("48626.73").ok_or("invalid total")?.value()
        );
    }
    Ok(())
}

fn complete(
    request: &Document,
    bid: &Document,
    issue: &IssueData<'_>,
    data: &BidData,
    version: &str,
    table: &str,
) -> Result<(), Box<dyn Error>> {
    assert_eq!(bid.diagnostics(), []);
    let to = bid.profile().ok_or("missing X84 profile")?;
    assert_eq!((to.version, to.phase), (version, "84"));
    assert_eq!(request.check_bid(bid)?, []);
    numbers(bid, table)?;
    let again = request.prepare_bid(issue, data)?;
    assert_eq!(again.open, []);
    assert!(again.document.as_bytes() == bid.as_bytes());

    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let out = root.join("preparation");
    let table = fs::read_to_string(out.join("data.tsv"))?;
    let cases = fs::read_to_string(out.join("cases.tsv"))?;
    assert_eq!(cases.lines().count(), 6);
    let issue = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        ..IssueData::default()
    };
    for line in cases.lines() {
        let parts: Vec<_> = line.split('\t').collect();
        let &[source, target, path, version, address_valid, price_valid] = parts.as_slice() else {
            return Err("invalid preparation case".into());
        };
        let raw = fs::read(path)?;
        let request = Document::read(&raw);
        assert_eq!(request.diagnostics(), []);
        let from = request.profile().ok_or("missing X83 profile")?;
        assert_eq!((from.version, from.phase), (version, "83"));
        assert_eq!(Schema::compile(source)?.validate(&request), []);
        let schema = Schema::compile(target)?;
        let stem = Path::new(path)
            .file_stem()
            .ok_or("missing filename")?
            .to_string_lossy();
        for (index, code, valid) in [
            (1, None, "True"),
            (2, Some("phase.bidder"), address_valid),
            (3, Some("phase.price"), price_valid),
        ] {
            let mut data = reference(&table)?;
            if index == 2 {
                data.bidder = None;
            }
            if index == 3 {
                data.prices.pop_first();
            }
            let result = request.prepare_bid(&issue, &data)?;
            let bid = result.document;
            assert!(result.open.iter().map(|d| d.code).eq(code), "{line}");
            if index == 1 {
                complete(&request, &bid, &issue, &data, version, &table)?;
            }
            assert!(bid.as_bytes() == fs::read(out.join(format!("{stem}-{index}.X84")))?);
            assert_eq!(schema.validate(&bid).is_empty(), valid == "True", "{line}");
        }
        assert!(request.as_bytes() == raw);
    }
    Ok(())
}
