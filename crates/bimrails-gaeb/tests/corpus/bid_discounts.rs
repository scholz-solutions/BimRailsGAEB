use bimrails_gaeb::{
    AlternativeData, Bidder, Decimal, Derivation, Diagnostic, Document, IssueData, Schema,
};
use roxmltree::Node;
use std::{
    collections::{HashMap, hash_map::Entry},
    error::Error,
    fs,
    path::Path,
};

fn field<'a>(node: Node<'a, '_>, tag: &str) -> Option<&'a str> {
    node.children().find(|n| n.has_tag_name(tag))?.text()
}

fn inputs(xml: &str) -> Result<AlternativeData, Box<dyn Error>> {
    let tree = roxmltree::Document::parse(xml)?;
    let address = tree
        .descendants()
        .find(|n| n.has_tag_name("CTR"))
        .and_then(|n| n.children().find(|c| c.has_tag_name("Address")))
        .ok_or("missing bidder")?;
    let mut offer = AlternativeData {
        permitted: true,
        ..AlternativeData::default()
    };
    offer.bid.bidder = Some(Bidder {
        name: field(address, "Name1").ok_or("name")?.into(),
        street: field(address, "Street").ok_or("street")?.into(),
        postal_code: field(address, "PCode").ok_or("postal code")?.into(),
        city: field(address, "City").ok_or("city")?.into(),
    });
    for item in tree
        .descendants()
        .filter(|n| n.has_tag_name("Item") || n.has_tag_name("MarkupItem"))
    {
        let id = item.attribute("ID").ok_or("missing ID")?;
        offer.statuses.insert(id.into(), "Modified".into());
        let bid = &mut offer.bid;
        for (tag, values) in [
            ("UP", &mut bid.prices),
            ("Markup", &mut bid.markups),
            ("DiscountPcnt", &mut bid.discounts),
        ] {
            if let Some(text) = field(item, tag) {
                values.insert(id.into(), Decimal::parse(text).ok_or("invalid price")?);
            }
        }
    }
    Ok(offer)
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

fn rejected(doc: &Document, phase: &str, data: &AlternativeData) -> Result<(), Box<dyn Error>> {
    let id = "position_1_0";
    let (scale, digits) = if doc.profile().ok_or("missing profile")?.version == "3.1" {
        ("1.001", "1234.56")
    } else {
        ("1.0000001", "1234.123456")
    };
    let check = |invalid: &AlternativeData, expected: &str| -> Result<(), Box<dyn Error>> {
        let error = prepare(doc, phase, invalid)
            .err()
            .ok_or("accepted invalid discount")?;
        assert_eq!(error.code, expected, "{phase}");
        Ok(())
    };
    let mut invalid = data.clone();
    for rate in [scale, digits] {
        invalid
            .bid
            .discounts
            .insert(id.into(), Decimal::parse(rate).ok_or("invalid rate")?);
        check(&invalid, "phase.discount")?;
    }
    let mut invalid = data.clone();
    invalid.bid.discounts.insert(
        "unknown".into(),
        Decimal::parse("1.5").ok_or("invalid rate")?,
    );
    check(&invalid, "phase.id")?;
    let mut invalid = data.clone();
    invalid.bid.prices.remove(id);
    check(&invalid, "phase.input")?;
    if phase == "85" {
        invalid.statuses.insert(id.into(), "N/A".into());
        check(&invalid, "phase.id")?;
    }
    Ok(())
}

fn verify(expected: &str, actual: &Document, path: &str) -> Result<(), Box<dyn Error>> {
    let controls = roxmltree::Document::parse(expected)?;
    for name in ["UP", "Markup", "ITMarkup", "IT", "DiscountPcnt", "Total"] {
        let mut observed = actual.decimals().iter().filter(|f| f.name == name);
        for node in controls.descendants().filter(|n| n.has_tag_name(name)) {
            let text = node.text().ok_or("missing expected amount")?;
            let f = observed.next().ok_or("missing offer field")?;
            assert_eq!(
                f.number.value(),
                &text.parse::<bigdecimal::BigDecimal>()?,
                "{name} {path}"
            );
            if name == "DiscountPcnt" {
                assert_eq!(f.number.lexical(), text, "{path}");
            }
        }
        assert!(observed.next().is_none(), "{name} {path}");
    }
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let folder = root.join("bid_discounts");
    let probes = fs::read_to_string(folder.join("probe.tsv"))?;
    assert_eq!(probes.lines().count(), 60);
    let mut schemas = HashMap::new();
    for line in probes.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let &[xsd, file, _, _, _, kind] = fields.as_slice() else {
            return Err("invalid discount probe".into());
        };
        if let Entry::Vacant(slot) = schemas.entry(xsd) {
            slot.insert(Schema::compile(xsd)?);
        }
        let doc = Document::read(&fs::read(file)?);
        assert_eq!(
            schemas[xsd].validate(&doc).is_empty(),
            kind == "valid",
            "{file}"
        );
    }
    let records = fs::read_to_string(folder.join("cases.tsv"))?;
    assert_eq!(records.lines().count(), 20);
    for line in records.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let &[schema, source, target, phase] = fields.as_slice() else {
            return Err("invalid discount case".into());
        };
        let raw = fs::read(source)?;
        let request = Document::read(&raw);
        let reference = fs::read_to_string(target)?;
        let offer = inputs(&reference)?;
        let result = prepare(&request, phase, &offer)?;
        assert_eq!(result.open, [], "{source}");
        let reply = result.document;
        assert_eq!(schemas[schema].validate(&reply), [], "{target}");
        let issues = if phase == "84" {
            request.check_bid(&reply)?
        } else {
            request.check_alternative(&reply)?
        };
        assert_eq!(issues, [], "{target}");
        verify(&reference, &reply, target)?;
        if !source.contains("-marked") {
            rejected(&request, phase, &offer)?;
        }
        assert!(request.as_bytes() == raw);
    }
    Ok(())
}
