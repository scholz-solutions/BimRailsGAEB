use bimrails_gaeb::{
    AlternativeData, Decimal, Derivation, Diagnostic, Document, IssueData, Schema,
};
use std::{
    collections::{HashMap, hash_map::Entry},
    error::Error,
    fs,
    path::Path,
};

fn inputs(prices: &str, controls: &str) -> Result<AlternativeData, Box<dyn Error>> {
    let mut bid = super::preparation::reference(prices)?;
    for line in controls.lines() {
        let [key, tag, value]: [&str; 3] = line
            .split('\t')
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "invalid control")?;
        let amount = Decimal::parse(value).ok_or("invalid number")?;
        match tag {
            "DiscountPcnt" => {
                bid.section_discounts.insert(key.into(), amount);
            }
            "DiscountAmt" => {
                bid.section_amounts.insert(key.into(), amount);
            }
            "VAT" => bid.vat = Some(amount),
            _ => {}
        }
    }
    Ok(AlternativeData {
        permitted: true,
        statuses: bid
            .prices
            .keys()
            .map(|k| (k.clone(), "Modified".into()))
            .collect(),
        bid,
        ..AlternativeData::default()
    })
}

fn prepare(doc: &Document, phase: &str, data: &AlternativeData) -> Result<Derivation, Diagnostic> {
    let issue = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        ..IssueData::default()
    };
    if phase == "84" {
        doc.prepare_bid(&issue, &data.bid)
    } else {
        doc.prepare_alternative(&issue, data)
    }
}

fn rejected(
    doc: &Document,
    phase: &str,
    data: &AlternativeData,
    version: &str,
) -> Result<(), Box<dyn Error>> {
    let check = |invalid: &AlternativeData, code: &str| -> Result<(), Box<dyn Error>> {
        let error = prepare(doc, phase, invalid)
            .err()
            .ok_or("invalid section bid accepted")?;
        assert_eq!(error.code, code);
        Ok(())
    };
    let rate = if version == "3.1" {
        "1.001"
    } else {
        "1.0000001"
    };
    for (pct, id, amount, code) in [
        (true, "unknown", "2", "phase.id"),
        (false, "position_1_0", "2", "phase.id"),
        (true, "boq", rate, "phase.discount"),
        (false, "section_2", "2.001", "phase.discount"),
        (false, "boq", "2", "phase.input"),
    ] {
        let mut invalid = data.clone();
        let fields = if pct {
            &mut invalid.bid.section_discounts
        } else {
            &mut invalid.bid.section_amounts
        };
        fields.clear();
        fields.insert(id.into(), Decimal::parse(amount).ok_or("bad test value")?);
        check(&invalid, code)?;
    }
    let mut partial = data.clone();
    partial.bid.prices.remove("position_1_5");
    partial.bid.section_amounts.insert(
        "section_2".into(),
        Decimal::parse("2.001").ok_or("bad amount")?,
    );
    check(&partial, "phase.discount")?;
    if phase == "85" && matches!(version, "3.1" | "3.2") {
        let mut invalid = data.clone();
        invalid.bid.vat = None;
        invalid.reference_name = Some("Basis".into());
        check(&invalid, "phase.input")?;
    }
    Ok(())
}

fn totals(doc: &Document, controls: &str, partial: bool) -> Result<(), Box<dyn Error>> {
    let tree = roxmltree::Document::parse(std::str::from_utf8(doc.as_bytes())?)?;
    let mut expected = controls
        .lines()
        .filter(|row| !partial || row.starts_with("section_2\t"));
    for group in tree.descendants().filter(|n| n.has_tag_name("Totals")) {
        let key = group
            .ancestors()
            .find_map(|n| n.attribute("ID"))
            .ok_or("missing scope")?;
        for node in group.children().filter(roxmltree::Node::is_element) {
            let fields: Vec<_> = expected
                .next()
                .ok_or("unexpected total")?
                .split('\t')
                .collect();
            let &[id, tag, value] = fields.as_slice() else {
                return Err("invalid control".into());
            };
            assert_eq!((key, node.tag_name().name()), (id, tag));
            let text = node.text().ok_or("empty total")?;
            if tag.starts_with("Discount") {
                assert_eq!(text, value);
            } else {
                assert_eq!(
                    text.parse::<bigdecimal::BigDecimal>()?,
                    value.parse::<bigdecimal::BigDecimal>()?
                );
            }
        }
    }
    assert!(expected.next().is_none());
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let prices = fs::read_to_string(root.join("preparation/data.tsv"))?;
    let records = fs::read_to_string(root.join("section_bids/cases.tsv"))?;
    assert_eq!(records.lines().count(), 20);
    let mut schemas = HashMap::new();
    for row in records.lines() {
        let fields: Vec<_> = row.split('\t').collect();
        let &[x, y, source, v, h, mode, table, stem, valid] = fields.as_slice() else {
            return Err("invalid section bid record".into());
        };
        for xsd in [x, y] {
            if let Entry::Vacant(slot) = schemas.entry(xsd) {
                slot.insert(Schema::compile(xsd)?);
            }
        }
        let raw = fs::read(source)?;
        let doc = Document::read(&raw);
        assert_eq!(schemas[x].validate(&doc), []);
        let controls = fs::read_to_string(table)?;
        let mut data = inputs(&prices, &controls)?;
        let full = prepare(&doc, h, &data)?;
        assert_eq!(full.open, []);
        let issues = if h == "84" {
            doc.check_bid(&full.document)?
        } else {
            doc.check_alternative(&full.document)?
        };
        assert_eq!(issues, []);
        if mode == "percent" {
            rejected(&doc, h, &data, v)?;
        }
        data.bid.prices.remove("position_1_0");
        let draft = prepare(&doc, h, &data)?;
        assert!(draft.open.iter().map(|d| d.code).eq(["phase.price"]));
        for (result, ext, good) in [(full, "xml", true), (draft, "draft", valid == "1")] {
            let reply = result.document;
            assert_eq!(schemas[y].validate(&reply).is_empty(), good);
            totals(&reply, &controls, ext == "draft")?;
            assert!(reply.as_bytes() == fs::read(Path::new(stem).with_extension(ext))?);
        }
        assert!(doc.as_bytes() == raw);
    }
    Ok(())
}
