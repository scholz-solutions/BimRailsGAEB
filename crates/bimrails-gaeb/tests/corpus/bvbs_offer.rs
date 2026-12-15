use bimrails_gaeb::{AlternativeData, BidData, Bidder, Decimal, Document, IssueData, Schema};
use std::{error::Error, fs, path::Path};

pub(super) fn input(table: &str) -> Result<BidData, Box<dyn Error>> {
    let mut data = BidData::default();
    for line in table.lines() {
        match *line.split('\t').collect::<Vec<_>>().as_slice() {
            ["bidder", name, street, postal_code, city] => {
                data.bidder = Some(Bidder {
                    name: name.into(),
                    street: street.into(),
                    postal_code: postal_code.into(),
                    city: city.into(),
                });
            }
            ["UP", id, up] => {
                data.prices
                    .insert(id.into(), Decimal::parse(up).ok_or("invalid UP")?);
            }
            ["Markup", id, rate] => {
                data.markups
                    .insert(id.into(), Decimal::parse(rate).ok_or("invalid markup")?);
            }
            ["text", id, label, value] => {
                data.complements
                    .insert((id.into(), label.into()), value.into());
            }
            ["amount", "VAT", rate] => {
                data.vat = Some(Decimal::parse(rate).ok_or("invalid VAT")?);
            }
            ["amount", _, _] => {}
            _ => return Err("invalid BVBS input".into()),
        }
    }
    assert_eq!((data.prices.len(), data.markups.len()), (27, 1));
    Ok(data)
}

pub(super) fn amounts(table: &str, bid: &Document) -> Result<(), Box<dyn Error>> {
    let mut actual = bid.decimals().iter().filter(|field| {
        matches!(
            field.name,
            "UP" | "IT" | "ITMarkup" | "Markup" | "Total" | "VAT" | "VATAmount" | "TotalGross"
        )
    });
    for line in table.lines().filter_map(|row| row.strip_prefix("amount\t")) {
        let (tag, value) = line.split_once('\t').ok_or("invalid reference")?;
        let field = actual.next().ok_or("missing amount")?;
        assert_eq!(field.name, tag);
        assert_eq!(
            field.number.value(),
            Decimal::parse(value).ok_or("invalid decimal")?.value()
        );
    }
    assert!(actual.next().is_none());
    Ok(())
}

fn check_rate(
    out: &Path,
    doc: &Document,
    issue: &IssueData<'_>,
    schema: &Schema,
) -> Result<(), Box<dyn Error>> {
    if doc.profile().is_some_and(|p| p.version == "3.3") {
        let bad = Document::read(&fs::read(out.join("52-rate.X84"))?);
        assert_ne!(schema.validate(&bad), []);
    }
    if doc.profile().is_some_and(|p| p.version == "3.2") {
        let mut input = AlternativeData {
            reference_name: Some("Base".into()),
            ..AlternativeData::default()
        };
        input.bid.vat = Decimal::parse("19");
        assert!(
            doc.prepare_alternative(issue, &input)
                .is_err_and(|e| e.code == "phase.input")
        );
    }
    let data = BidData {
        vat: Decimal::parse("19.001"),
        ..BidData::default()
    };
    assert!(
        doc.prepare_bid(issue, &data)
            .is_err_and(|e| e.code == "phase.vat")
    );
    Ok(())
}

fn no_discounts(reference: &str, offer: &Document) -> Result<(), Box<dyn Error>> {
    // BVBS §1.22, offer 51 pp. 2–9 and X84 archive 53.
    let published = fs::read(reference)?;
    for bytes in [published.as_slice(), offer.as_bytes()] {
        let xml = roxmltree::Document::parse(str::from_utf8(bytes)?)?;
        assert!(!xml.descendants().any(|n| matches!(
            n.tag_name().name(),
            "DiscountPcnt" | "DiscountAmt" | "TotAfterDisc"
        )));
    }
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let out = root.join("bvbs-offer");
    let cases = fs::read_to_string(out.join("cases.tsv"))?;
    assert_eq!(cases.lines().count(), 3);
    let issue = IssueData {
        date: "2026-11-17",
        program: &format!("bimrails-gaeb {}", bimrails_gaeb::version()),
        ..IssueData::default()
    };
    for line in cases.lines() {
        let parts: Vec<_> = line.split('\t').collect();
        let &[archive, source, reference, version, xsd] = parts.as_slice() else {
            return Err("invalid BVBS case".into());
        };
        let raw = fs::read(source)?;
        let doc = Document::read(&raw);
        let table = fs::read_to_string(out.join(format!("{archive}.tsv")))?;
        let mut data = input(&table)?;
        let done = doc.prepare_bid(&issue, &data)?;
        assert_eq!(done.open, []);
        assert_eq!(doc.check_bid(&done.document)?, []);
        amounts(&table, &done.document)?;
        let count = if version == "3.3" {
            no_discounts(reference, &done.document)?;
            2
        } else {
            4
        };
        assert_eq!(data.complements.len(), count);
        data.complements.clear();
        let pending = doc.prepare_bid(&issue, &data)?;
        assert_eq!(pending.open.len(), count);
        assert!(pending.open.iter().all(|d| d.code == "phase.complement"));
        let missing = doc.check_bid(&pending.document)?;
        assert_eq!(missing.len(), count);
        assert!(missing.iter().all(|d| d.code == "bid.complement-missing"));
        let schema = Schema::compile(xsd)?;
        check_rate(&out, &doc, &issue, &schema)?;
        for (suffix, result) in [("open", pending), ("full", done)] {
            let bid = result.document;
            let profile = bid.profile().ok_or("missing X84 profile")?;
            assert_eq!((profile.version, profile.phase), (version, "84"));
            assert_eq!(schema.validate(&bid), []);
            assert!(bid.as_bytes() == fs::read(out.join(format!("{archive}-{suffix}.X84")))?);
        }
        assert!(doc.as_bytes() == raw);
    }
    Ok(())
}
