use bimrails_gaeb::{
    Bidder, CallOff, CallOffLine, Decimal, Derivation, Document, IssueData, Schema, TimeAward,
};
use std::{collections::HashMap, error::Error, fs, path::Path};

const ISSUE: IssueData<'_> = IssueData {
    date: "2026-11-17",
    program: "AVA Prüfung & Partner 1.2",
    boq_id: None,
};
const NO_ORDER: &[&str] = &[
    "time",
    "program-name",
    "contract",
    "contract",
    "bill-date",
    "site",
    "selection",
];

fn issued(result: &Derivation, missing: &[&str], raw: &[u8]) {
    let mut expected: Vec<_> = missing.iter().map(|name| format!("phase.{name}")).collect();
    let mut found: Vec<_> = result.open.iter().map(|d| d.code).collect();
    assert!(result.open.iter().all(|d| d.line > 0 && d.column > 0));
    expected.sort_unstable();
    found.sort_unstable();
    assert_eq!(found, expected);
    assert!(result.document.as_bytes() == raw);
}

fn framework(doc: &Document, bid: &Document, raw: &[u8], mode: &str) -> Result<(), Box<dyn Error>> {
    if mode == "unassigned" {
        let mut missing = vec!["time", "program-name", "agreement-date", "bid"];
        missing.extend(["required"; 12]);
        issued(&doc.derive("86ZR", &ISSUE)?, &missing, raw);
    } else if mode == "draft" {
        issued(
            &doc.award_time_bid(&ISSUE, bid, &TimeAward::default())?,
            &["time", "program-name", "agreement-date"],
            raw,
        );
    } else if mode == "frame" {
        let data = TimeAward {
            time: Some("14:16:40".into()),
            program_name: Some("nextbau".into()),
            agreement_date: Some("2013-09-01".into()),
        };
        issued(&doc.award_time_bid(&ISSUE, bid, &data)?, &[], raw);
    }
    Ok(())
}

fn line(row: &str) -> Result<CallOffLine, Box<dyn Error>> {
    let fields: Vec<_> = row.split('\t').collect();
    let &[src, id, qty, material, refs, _, _] = fields.as_slice() else {
        return Err("bad call-off inputs".into());
    };
    Ok(CallOffLine {
        source_id: src.into(),
        id: (!id.is_empty()).then(|| id.into()),
        quantity: Decimal::parse(qty),
        material: Decimal::parse(material),
        references: refs.split_whitespace().map(str::to_owned).collect(),
    })
}

fn rejections(doc: &Document, order: &CallOff) {
    let mut single = order.clone();
    single.lines.truncate(1);
    let mut unknown = single.clone();
    unknown.lines[0].source_id = "unknown".into();
    let mut repeated = single.clone();
    repeated.lines.push(order.lines[0].clone());
    let mut invalid_id = single.clone();
    invalid_id.lines[0].id = Some("1bad".into());
    let mut wrong_input = single.clone();
    wrong_input.lines[0].material = Decimal::parse("3.00");
    let mut quantity = single.clone();
    quantity.lines[0].quantity = Decimal::parse("1.0001");
    let mut material = single.clone();
    material.lines[0] = order.lines[6].clone();
    material.lines[0].material = Decimal::parse("1.001");
    let mut target = single;
    target.lines.push(order.lines[12].clone());
    target.lines[1].references = vec!["absent".into()];
    for (data, code) in [
        (unknown, "phase.id"),
        (repeated, "phase.id"),
        (invalid_id, "phase.id"),
        (wrong_input, "phase.input"),
        (quantity, "phase.quantity"),
        (material, "phase.material"),
        (target, "phase.reference"),
    ] {
        assert_eq!(
            doc.prepare_call_off(&ISSUE, &data).err().map(|d| d.code),
            Some(code)
        );
    }
}

fn unit_rejections(doc: &Document) {
    for (number, source, code) in [
        (Some("other"), "ID057DB540", "phase.award"),
        (None, "ID057DA870", "phase.reference"),
        (None, "ID057DB168", "phase.id"),
    ] {
        let data = CallOff {
            award_number: number.map(str::to_owned),
            lines: vec![CallOffLine {
                source_id: source.into(),
                ..CallOffLine::default()
            }],
            ..CallOff::default()
        };
        assert_eq!(
            doc.prepare_call_off(&ISSUE, &data).err().map(|d| d.code),
            Some(code)
        );
    }
}

fn call_off(doc: &Document, table: &str, raw: &[u8], mode: &str) -> Result<(), Box<dyn Error>> {
    if mode == "empty" {
        issued(
            &doc.prepare_call_off(&ISSUE, &CallOff::default())?,
            NO_ORDER,
            raw,
        );
        issued(&doc.derive("86ZE", &ISSUE)?, NO_ORDER, raw);
        return Ok(());
    }
    let order = CallOff {
        award_number: (mode == "assigned").then(|| "BVBS-4711".into()),
        time: Some("14:22:39".into()),
        program_name: Some("nextbau".into()),
        contract_number: Some("2013-02-Z".into()),
        contract_date: Some("2013-08-31".into()),
        bill_date: Some("2013-08-30".into()),
        start: Some("2013-09-01".into()),
        end: Some("2014-09-01".into()),
        sites: vec![Bidder {
            name: "Muster-Bauunternehmen GmbH".into(),
            street: "Schillerplatz 1".into(),
            postal_code: "99423".into(),
            city: "Weimar".into(),
        }],
        lines: fs::read_to_string(table)?
            .lines()
            .map(line)
            .collect::<Result<_, _>>()?,
    };
    let expected: &[&str] = match mode {
        "partial" => &["quantity", "material", "reference"],
        "no-award" => &["required"],
        _ => &[],
    };
    issued(&doc.prepare_call_off(&ISSUE, &order)?, expected, raw);
    if mode == "order" {
        rejections(doc, &order);
    } else if mode == "unit" {
        unit_rejections(doc);
    }
    Ok(())
}

fn check_source(doc: &Document, raw: &[u8], mode: &str) {
    assert_eq!(doc.as_bytes(), raw);
    if mode == "ordinary" {
        assert_eq!(
            doc.derive("86ZE", &ISSUE).err().map(|d| d.code),
            Some("phase.transition")
        );
    }
}

fn verify(schema: &Schema, row: &[&str; 8]) -> Result<(), Box<dyn Error>> {
    let &[_, source, bid, path, mode, code, point, valid] = row;
    let original = fs::read(source)?;
    let raw = fs::read(path)?;
    let doc = Document::read(&original);
    let reply = Document::read(&raw);
    assert_eq!(
        schema.validate(&reply).is_empty(),
        valid == "True",
        "{path}"
    );
    let phase = reply.profile().ok_or("missing contract phase")?.phase;
    if phase == "86" {
        check_source(&doc, &raw, mode);
        return Ok(());
    }
    let issues = if phase == "86ZR" {
        let quoted = fs::read(bid)?;
        let offer = Document::read(&quoted);
        framework(&doc, &offer, &raw, mode)?;
        let found = if matches!(mode, "draft" | "unassigned") {
            Vec::new()
        } else {
            doc.check_time_award(&offer, &reply)?
        };
        assert!(offer.as_bytes() == quoted);
        found
    } else {
        if bid != "-" || mode == "empty" {
            call_off(&doc, bid, &raw, mode)?;
        }
        if matches!(mode, "partial" | "empty" | "no-award") {
            Vec::new()
        } else {
            doc.check_call_off(&reply)?
        }
    };
    if code == "-" {
        assert_eq!(issues, [], "{path}");
    } else {
        assert!(
            issues
                .iter()
                .any(|d| d.code == code && format!("{}:{}", d.line, d.column) == point),
            "{path} {code} at {point} {issues:?}"
        );
    }
    assert!(doc.as_bytes() == original && reply.as_bytes() == raw);
    Ok(())
}

fn rejected_awards(root: &Path) -> Result<(), Box<dyn Error>> {
    for record in fs::read_to_string(root.join("time-bid/cases.tsv"))?.lines() {
        let row: Vec<_> = record.split('\t').collect();
        let (expected, day) = match row[5] {
            "fault-0" => ("time.award", "2013-09-01"),
            "original" => ("phase.agreement-date", "2026-02-29"),
            _ => continue,
        };
        let request = Document::read(&fs::read(row[2])?);
        let offer = Document::read(&fs::read(row[3])?);
        let options = TimeAward {
            time: Some("14:16:40".into()),
            program_name: Some("nextbau".into()),
            agreement_date: Some(day.into()),
        };
        let error = request
            .award_time_bid(&ISSUE, &offer, &options)
            .err()
            .ok_or("bad framework accepted")?;
        assert_eq!(error.code, expected);
    }
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    rejected_awards(root)?;
    let cases = fs::read_to_string(root.join("time-contract/cases.tsv"))?;
    let mut schemas = HashMap::new();
    let mut frames = 0;
    let mut orders = 0;
    for entry in cases.lines() {
        let fields: Vec<_> = entry.split('\t').collect();
        let row: &[&str; 8] = fields.as_slice().try_into()?;
        if let std::collections::hash_map::Entry::Vacant(slot) = schemas.entry(row[0]) {
            slot.insert(Schema::compile(row[0])?);
        }
        verify(&schemas[row[0]], row)?;
        frames += usize::from(row[4] == "frame");
        orders += usize::from(row[4] == "order");
    }
    assert!(frames >= 53 && orders >= 3);
    Ok(())
}
