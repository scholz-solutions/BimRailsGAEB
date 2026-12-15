use bimrails_gaeb::{Decimal, Derivation, Document, IssueData, OrderPrice, OrderReply, Schema};
use std::{error::Error, fs, path::Path};

fn input(table: &str, kind: &str, number: &str) -> Result<OrderReply, Box<dyn Error>> {
    let mut data = OrderReply {
        number: (number != "-").then(|| number.to_owned()),
        ..OrderReply::default()
    };
    for line in table.lines().filter(|r| r.starts_with(kind)) {
        match *line.split('\t').collect::<Vec<_>>().as_slice() {
            [_, key, "no supply"] => {
                data.unavailable.insert(key.into());
            }
            [_, key, net, basis, offer] => {
                data.prices.insert(
                    key.into(),
                    OrderPrice {
                        net_price: Decimal::parse(net),
                        price_basis: Decimal::parse(basis),
                        offer_price: Decimal::parse(offer),
                    },
                );
            }
            _ => return Err("invalid supplier inputs".into()),
        }
    }
    Ok(data)
}

fn amounts(table: &str, kind: &str, bid: &Document) {
    let mut actual = bid
        .decimals()
        .iter()
        .filter(|v| matches!(v.name, "OfferPrice" | "NetPrice" | "PriceBasis"));
    for row in table.lines().filter(|r| r.starts_with(kind)) {
        if let [_, _, net, basis, offer] = *row.split('\t').collect::<Vec<_>>().as_slice() {
            for (name, value) in [
                ("OfferPrice", offer),
                ("NetPrice", net),
                ("PriceBasis", basis),
            ] {
                if !value.is_empty() {
                    assert_eq!(
                        actual.next().map(|f| (f.name, f.number.lexical())),
                        Some((name, value))
                    );
                }
            }
        }
    }
    assert!(actual.next().is_none());
}

fn invalid(doc: &Document, issue: &IssueData<'_>, key: &str) {
    for (id, offer, conflict, code) in [
        (key, "0.001", false, "phase.price"),
        ("unknown", "1.00", false, "phase.id"),
        (key, "1.00", true, "phase.input"),
    ] {
        let mut data = OrderReply::default();
        data.prices.insert(
            id.into(),
            OrderPrice {
                offer_price: Decimal::parse(offer),
                ..OrderPrice::default()
            },
        );
        if conflict {
            data.unavailable.insert(id.into());
        }
        let result = doc.prepare_order_reply(issue, &data);
        assert_eq!(result.err().map(|e| e.code), Some(code));
    }
}

fn reply(
    request: &Document,
    table: &str,
    kind: &str,
    number: &str,
    phase: &str,
) -> Result<Derivation, Box<dyn Error>> {
    let issue = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        ..IssueData::default()
    };
    let data = input(table, kind, number)?;
    if kind == "quote" {
        invalid(
            request,
            &issue,
            data.prices.keys().next().ok_or("no quote")?,
        );
    }
    let prepare = || {
        if kind == "derive" {
            request.derive(phase, &issue)
        } else {
            request.prepare_order_reply(&issue, &data)
        }
    };
    let result = prepare()?;
    let again = prepare()?;
    assert_eq!(result.open, again.open);
    assert!(result.document.as_bytes() == again.document.as_bytes());
    Ok(result)
}

fn check_reply(line: &str, table: &str) -> Result<(), Box<dyn Error>> {
    let parts: Vec<_> = line.split('\t').collect();
    let &[xsd, source, _, path, version, phase, kind, number, count] = parts.as_slice() else {
        return Err("invalid order reply".into());
    };
    let raw = fs::read(source)?;
    let request = Document::read(&raw);
    let result = reply(&request, table, kind, number, phase)?;
    assert_eq!(result.open.len(), count.parse::<usize>()?);
    assert!(result.open.iter().all(|e| e.code == "phase.price"));
    let bid = result.document;
    let profile = bid.profile().ok_or("missing response profile")?;
    assert_eq!((profile.version, profile.phase), (version, phase));
    assert_eq!(request.check_order(&bid)?, []);
    assert_eq!(Schema::compile(xsd)?.validate(&bid), []);
    let expected = match (phase, kind) {
        ("97", "revise") => "expected",
        ("97", _) => "quote",
        _ => kind,
    };
    amounts(table, expected, &bid);
    assert!(bid.as_bytes() == fs::read(path)?);
    assert!(request.as_bytes() == raw);
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let out = root.join("order-reply");
    let cases = fs::read_to_string(out.join("cases.tsv"))?;
    let table = fs::read_to_string(out.join("prices.tsv"))?;
    assert_eq!(cases.lines().count(), 35);
    for line in cases.lines() {
        check_reply(line, &table)?;
    }
    Ok(())
}
