use bigdecimal::BigDecimal;
use bimrails_gaeb::{Decimal, Document, IssueData, Measurement, PositionNumber, Schema};
use std::{collections::BTreeMap, error::Error, fs, path::Path};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn oz(number: &PositionNumber) -> String {
    number
        .categories
        .iter()
        .chain([&number.item])
        .chain(&number.index)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(".")
}

fn contract(path: &Path) -> Result<Vec<String>> {
    let doc = Document::read(&fs::read(fs::read_to_string(path)?)?);
    let keys: Vec<_> = doc
        .reconcile_items(&doc)?
        .iter()
        .map(|r| oz(&r.number))
        .collect();
    assert_eq!(keys.len(), 20);
    for expected in [
        "001.001.0010.1",
        "001.001.0010.A",
        "999.999.9999",
        "999.999.9999.z",
    ] {
        assert!(keys.iter().any(|key| key == expected));
    }
    let area = keys
        .iter()
        .position(|s| s == "001.002.0030")
        .ok_or("missing 001.002.0030")?;
    let quantity = doc
        .decimals()
        .iter()
        .filter(|n| n.name == "Qty")
        .nth(area)
        .ok_or("missing quantity")?;
    assert_eq!(quantity.number.lexical(), "12345678.012");
    let totals = doc.bill_totals()?;
    assert_eq!(totals.len(), 1);
    assert_eq!(totals[0].net, Some("1956485.20".parse()?));
    Ok(keys)
}

fn apply(schema: &Schema, source: &str, edits: &Path) -> Result<Document> {
    let raw = fs::read(source)?;
    let doc = Document::read(&raw);
    assert_eq!(doc.diagnostics(), []);
    assert_eq!(doc.profile().ok_or("missing profile")?.phase, "31");
    assert_eq!(schema.validate(&doc), []);
    let mut additions = BTreeMap::<String, Vec<String>>::new();
    for line in fs::read_to_string(edits)?.lines() {
        let (id, text) = line.split_once('\t').ok_or("missing takeoff")?;
        additions.entry(id.into()).or_default().push(text.into());
    }
    if additions.is_empty() {
        return Ok(doc);
    }
    let issue = IssueData {
        date: "2026-11-17",
        program: &format!("bimrails-gaeb {}", bimrails_gaeb::version()),
        ..IssueData::default()
    };
    let output = doc.add_takeoffs(schema, &issue, &additions)?;
    assert!(doc.as_bytes() == raw);
    assert_eq!(output.diagnostics(), []);
    assert_eq!(schema.validate(&output), []);
    Ok(output)
}

fn amount(value: &str) -> Result<Option<BigDecimal>> {
    Ok((!value.is_empty()).then(|| value.parse()).transpose()?)
}

pub(super) fn verify(lines: &mut std::str::Lines<'_>, measure: &Measurement) -> Result<()> {
    let fields = lines
        .next()
        .ok_or("missing measurement")?
        .split('\t')
        .collect::<Vec<_>>();
    let &[id, number, total, stated, length] = fields.as_slice() else {
        return Err("invalid measurement".into());
    };
    assert_eq!(measure.id, id);
    assert_eq!(oz(&measure.number), number);
    assert!(!measure.estimated);
    assert_eq!(measure.rows.len(), length.parse::<usize>()?);
    assert_eq!(measure.total, amount(total)?, "{number}");
    assert_eq!(
        measure.stated.as_ref().map_or_default(Decimal::lexical),
        stated
    );
    for row in &measure.rows {
        let columns = lines
            .next()
            .ok_or("missing row")?
            .split('\t')
            .collect::<Vec<_>>();
        let &[address, note, image, value, raw] = columns.as_slice() else {
            return Err("invalid row".into());
        };
        assert_eq!(row.row, raw);
        assert_eq!(row.address, address);
        assert_eq!(row.explanation, note, "{address}");
        assert_eq!(row.value, amount(value)?, "{address}");
        assert_eq!(row.image.as_deref(), (!image.is_empty()).then_some(image));
    }
    Ok(())
}

fn check_probes(out: &Path) -> Result<()> {
    let cases = fs::read_to_string(out.join("probe.tsv"))?;
    assert_eq!(cases.lines().count(), 7 + 2 * 59);
    let mut schemas = BTreeMap::new();
    for case in cases.lines().skip(7) {
        let fields = case.split('\t').collect::<Vec<_>>();
        let &[xsd, path, _, _, _, "reb", expected] = fields.as_slice() else {
            return Err("invalid REB mutation".into());
        };
        if let std::collections::btree_map::Entry::Vacant(slot) = schemas.entry(xsd) {
            slot.insert(Schema::compile(xsd)?);
        }
        let raw = fs::read(path)?;
        let doc = Document::read(&raw);
        assert_eq!(
            schemas[xsd].validate(&doc).is_empty(),
            expected != "schema",
            "{path}"
        );
        if matches!(expected, "schema" | "reject") {
            let error = doc
                .measurements()
                .err()
                .ok_or("accepted malformed REB row")?;
            assert_eq!(error.code, "measurement.row", "{path}");
            assert!(error.line > 0 && error.column > 0, "{path}");
        } else {
            let items = doc.measurements()?;
            let item = items.first().ok_or("missing REB measurement")?;
            assert_eq!(oz(&item.number), "001.001.0010");
            assert_eq!(item.total, amount(expected)?, "{path}");
        }
        assert!(doc.as_bytes() == raw);
    }
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<()> {
    let out = root.join("measurements");
    check_probes(&out)?;
    let ordered = contract(&out.join("contract"))?;
    assert!(fs::read(root.join("files/59/Musterzeichnung.jpg"))?.starts_with(&[0xff, 0xd8]));
    let cases = fs::read_to_string(out.join("cases.tsv"))?;
    assert_eq!(cases.lines().count(), 7);
    for line in cases.lines() {
        let fields = line.split('\t').collect::<Vec<_>>();
        let &[kind, xsd, source, target] = fields.as_slice() else {
            return Err("invalid measurement case".into());
        };
        let doc = apply(
            &Schema::compile(xsd)?,
            source,
            &out.join(format!("{kind}.add")),
        )?;
        assert!(doc.as_bytes() == fs::read(target)?);
        let items = doc.measurements()?;
        if kind == "sortsys" {
            assert_eq!(items.len(), 6);
        } else {
            assert!(
                items
                    .iter()
                    .map(|n| oz(&n.number))
                    .eq(ordered.iter().cloned())
            );
        }
        let table = fs::read_to_string(out.join(format!("{kind}.expected")))?;
        let mut lines = table.lines();
        for item in &items {
            verify(&mut lines, item)?;
        }
        assert!(lines.next().is_none());
    }
    Ok(())
}
