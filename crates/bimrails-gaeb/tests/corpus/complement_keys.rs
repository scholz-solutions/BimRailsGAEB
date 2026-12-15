use bimrails_gaeb::{Document, IssueData, Schema};
use std::{error::Error, fs, path::Path};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn identifiers(raw: &[u8]) -> Result<Vec<String>> {
    let xml = roxmltree::Document::parse(str::from_utf8(raw)?)?;
    Ok(xml
        .descendants()
        .filter_map(|n| match n.tag_name().name() {
            "TextComplement" if n.attribute("Kind") == Some("Bidder") => n.attribute("MarkLbl"),
            "SubDNo" => n.text(),
            _ => None,
        })
        .map(str::to_owned)
        .collect())
}

fn carried(raw: &[u8]) -> Result<()> {
    let xml = roxmltree::Document::parse(str::from_utf8(raw)?)?;
    let mut replies = Vec::new();
    let mut prices = Vec::new();
    for node in xml.descendants() {
        let field = |tag: &str| {
            node.descendants()
                .find(|n| n.tag_name().name() == tag)
                .and_then(|n| n.text())
        };
        match node.tag_name().name() {
            "TextComplement" if node.attribute("Kind") == Some("Bidder") => {
                let label = node
                    .attribute("MarkLbl")
                    .ok_or("missing MarkLbl")?
                    .parse::<u16>()?;
                if matches!(label, 60 | 61) {
                    assert_eq!(node.attribute("Empty"), None);
                    let body = node
                        .children()
                        .find(|n| n.tag_name().name() == "ComplBody")
                        .ok_or("missing ComplBody")?;
                    let span = body
                        .children()
                        .find(|n| n.tag_name().name() == "span")
                        .and_then(|n| n.text());
                    replies.push((label, span));
                }
            }
            "SubDescr" => {
                let number = field("SubDNo").ok_or("missing SubDNo")?.parse::<u16>()?;
                prices.push((number, field("UP")));
            }
            _ => {}
        }
    }
    assert_eq!(replies, [(60, Some("55")), (61, Some("56"))]);
    assert_eq!(prices, [(1, Some("1250.000")), (2, Some("1000.000"))]);
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<()> {
    let out = root.join("complement_keys");
    let cases = fs::read_to_string(out.join("cases.tsv"))?;
    assert_eq!(cases.lines().count(), 5);
    let issue = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        ..IssueData::default()
    };
    for row in cases.lines() {
        let fields: Vec<_> = row.split('\t').collect();
        let &[key, name, owner, x, y, z, text, price] = fields.as_slice() else {
            return Err("invalid bidder text key case".into());
        };
        let original = fs::read(out.join(format!("{key}.X83")))?;
        let answer = fs::read(out.join(format!("{key}.X84")))?;
        let request = Document::read(&original);
        let bid = Document::read(&answer);
        assert_eq!(Schema::compile(x)?.validate(&request), []);
        assert_eq!(Schema::compile(y)?.validate(&bid), []);
        assert_eq!(request.check_bid(&bid)?, []);
        let table = fs::read_to_string(root.join(format!("awards/{name}.tsv")))?;
        let choices = super::awards::choices(&table, owner == "True")?;
        let done = request.award_bid(&issue, &bid, &choices)?;
        assert_eq!(done.open, []);
        let schema = Schema::compile(z)?;
        for (suffix, expected) in [
            ("", None),
            ("-derived", None),
            ("-equivalent", None),
            ("-text", Some(text)),
            ("-price", Some(price)),
        ] {
            let raw = fs::read(out.join(format!("{key}{suffix}.X86")))?;
            let order = Document::read(&raw);
            assert_eq!(schema.validate(&order), []);
            if suffix == "-derived" {
                assert!(done.document.as_bytes() == raw);
                assert_eq!(identifiers(&raw)?, identifiers(&original)?);
            }
            if expected.is_none() {
                carried(&raw)?;
            }
            let errors = request.check_award(&bid, &order)?;
            let actual = errors
                .iter()
                .map(|d| format!("{}@{}:{}", d.code, d.line, d.column));
            assert!(actual.eq(expected), "{key}{suffix}: {errors:?}");
        }
        assert!(request.as_bytes() == original && bid.as_bytes() == answer);
    }
    Ok(())
}
