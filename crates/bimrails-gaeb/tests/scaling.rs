//! Release timings for the independently validated BVBS X83/X84 pair.
use bimrails_gaeb::{Document, Schema};
use std::fs::File;
use std::hint::black_box;
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

const ROUNDS: usize = 9;
const TARGET_NS: u128 = 40_000_000;

struct Case {
    size: usize,
    data: Vec<u8>,
    doc: Document,
    bid: Document,
    changed: Document,
    output: File,
    saved: PathBuf,
}

fn load(
    root: &Path,
    size: usize,
    request: &Schema,
    response: &Schema,
    timings: &Path,
) -> Result<Case, Box<dyn std::error::Error>> {
    let data = std::fs::read(root.join(format!("scale-83-{size}.xml")))?;
    let reply = std::fs::read(root.join(format!("scale-84-{size}.xml")))?;
    let edited = std::fs::read(root.join(format!("scale-change-83-{size}.xml")))?;
    let changed = Document::read(&edited);
    let doc = Document::read(&data);
    let bid = Document::read(&reply);
    let empty: [bimrails_gaeb::Diagnostic; 0] = [];
    assert_eq!(request.validate(&doc), empty);
    assert_eq!(response.validate(&bid), empty);
    assert_eq!(doc.check_rules()?, empty);
    assert_eq!(bid.check_rules()?, empty);
    assert_eq!(request.validate(&changed), empty);
    assert_eq!(changed.check_rules()?, empty);
    assert_eq!(changed.to_bytes().as_ref(), edited);
    check_difference(&doc, &changed, size)?;
    assert_eq!(doc.check_bid(&bid)?, empty);
    assert_eq!(doc.compare_bids(&[&bid])?.len(), size);
    assert_eq!(doc.to_bytes().as_ref(), data);
    assert_eq!(bid.to_bytes().as_ref(), reply);
    let saved = timings.with_file_name(format!("save-{size}.xml"));
    File::create_new(&saved)?.set_len(data.len() as u64 + 1)?;
    Ok(Case {
        saved,
        size,
        data,
        doc,
        bid,
        changed,
        output: File::create_new(timings.with_file_name(format!("write-{size}.xml")))?,
    })
}

fn check_difference(
    doc: &Document,
    changed: &Document,
    size: usize,
) -> Result<(), bimrails_gaeb::Diagnostic> {
    let results = doc.differences(changed)?;
    assert_eq!(results.len(), 1);
    let path = format!(
        "/GAEB[1]/Award[1]/BoQ[1]/BoQBody[1]/BoQCtgy[1]/BoQBody[1]\
         /BoQCtgy[1]/BoQBody[1]/Itemlist[1]/Item[{size}]/Qty[1]/text()[1]"
    );
    assert_eq!(results[0].path, path);
    assert_eq!(results[0].before.as_deref(), Some("1.000"));
    assert_eq!(results[0].after.as_deref(), Some("2.000"));
    Ok(())
}

fn write(case: &Case) {
    let mut output = &case.output;
    let written = output
        .rewind()
        .and_then(|()| output.write_all(case.doc.to_bytes().as_ref()));
    assert!(written.is_ok(), "{written:?}");
}

fn batch<T>(case: &Case, op: &impl Fn(&Case) -> T, calls: u64) -> u128 {
    let start = Instant::now();
    for _ in 0..calls {
        black_box(op(black_box(case)));
    }
    start.elapsed().as_nanos()
}

fn calibrate<T>(case: &Case, op: &impl Fn(&Case) -> T) -> u64 {
    black_box(op(black_box(case)));
    let mut calls = 1;
    loop {
        let ns = batch(case, op, calls);
        if ns >= 2_000_000 {
            let target = (u128::from(calls) * TARGET_NS).div_ceil(ns);
            return u64::try_from(target).unwrap_or(calls).max(3);
        }
        calls *= 2;
    }
}

fn measure<T>(
    out: &mut impl Write,
    cases: &[Case; 2],
    name: &str,
    op: impl Fn(&Case) -> T,
) -> std::io::Result<()> {
    let calls = cases.each_ref().map(|case| calibrate(case, &op));
    for round in 0..ROUNDS {
        let order = if round % 2 == 0 { [0, 1] } else { [1, 0] };
        for i in order {
            let case = &cases[i];
            let count = calls[i];
            let elapsed = batch(case, &op, count);
            writeln!(out, "{name}\t{}\t{round}\t{count}\t{elapsed}", case.size)?;
        }
    }
    Ok(())
}

#[test]
#[ignore = "run via verification/scaling.py after independent XSD validation"]
fn scaling() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::path::PathBuf::from(std::env::var("GAEB_SCALE")?).join("generated");
    let request = Schema::compile(std::env::var("GAEB_SCHEMA")?)?;
    let response = Schema::compile(std::env::var("GAEB_BID_SCHEMA")?)?;
    let timings = std::path::PathBuf::from(std::env::var("GAEB_TIMINGS")?);
    let cases = [
        load(&root, 28, &request, &response, &timings)?,
        load(&root, 2800, &request, &response, &timings)?,
    ];
    let mut out = File::create_new(&timings)?;
    measure(&mut out, &cases, "read", |c| Document::read(&c.data))?;
    measure(&mut out, &cases, "schema", |c| request.validate(&c.doc))?;
    measure(&mut out, &cases, "rules", |c| c.doc.check_rules())?;
    measure(&mut out, &cases, "check_bid", |c| c.doc.check_bid(&c.bid))?;
    measure(&mut out, &cases, "differences", |c| {
        c.doc.differences(&c.changed)
    })?;
    measure(&mut out, &cases, "to_bytes", |c| c.doc.to_bytes())?;
    measure(&mut out, &cases, "write", write)?;
    measure(&mut out, &cases, "save", |c| {
        let saved = std::fs::write(&c.saved, c.doc.to_bytes());
        assert!(saved.is_ok(), "{saved:?}");
    })?;
    measure(&mut out, &cases, "copy", |c| {
        c.doc.to_bytes().as_ref().to_vec()
    })?;
    for mut case in cases {
        case.output.rewind()?;
        let mut bytes = Vec::new();
        case.output.read_to_end(&mut bytes)?;
        assert!(bytes == case.data);
        assert!(std::fs::read(case.saved)? == case.data);
    }
    Ok(())
}
