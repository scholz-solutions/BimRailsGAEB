use bimrails_gaeb::{BidData, Diagnostic, Document, IssueData, Schema};
use std::collections::{HashMap, hash_map::Entry};
use std::{error::Error, fs, path::Path};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const ISSUE: IssueData<'_> = IssueData {
    date: "2026-11-17",
    program: "AVA Prüfung & Partner 1.2",
    boq_id: None,
};

fn diagnostics(issues: &[Diagnostic], expected: &str, path: &str) {
    let mut found: Vec<_> = issues
        .iter()
        .map(|d| format!("{}@{}:{}", d.code, d.line, d.column))
        .collect();
    found.sort_unstable();
    assert_eq!(found.join(","), expected.trim_matches('-'), "{path}");
}

fn answers(data: &mut BidData, mode: &str) {
    let mut texts = vec![("DBDGJNLA", "Dr. Müller & Sohn")];
    if mode == "double" {
        texts.extend([
            ("aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa", "Fabrikat A"),
            ("bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb", "Typ <B>"),
        ]);
    } else {
        texts.push(("DBDGFLOA", "Fabrikat A"));
    }
    data.complements = texts
        .into_iter()
        .filter(|(id, _)| *id != mode)
        .map(|(id, text)| ((id.into(), "61".into()), text.into()))
        .collect();
}

fn validate(out: &Path) -> Result<()> {
    let mut schemas = HashMap::new();
    let files = fs::read_to_string(out.join("probe.tsv"))?;
    for row in files.lines() {
        let mut columns = row.split('\t');
        let xsd = columns.next().ok_or("missing schema")?;
        let path = columns.next().ok_or("missing file")?;
        let schema = match schemas.entry(xsd) {
            Entry::Occupied(hit) => hit.into_mut(),
            Entry::Vacant(slot) => slot.insert(Schema::compile(xsd)?),
        };
        let doc = Document::read(&fs::read(path)?);
        assert_eq!(schema.validate(&doc), [], "{path}");
    }
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<()> {
    let out = root.join("remark_answers");
    validate(&out)?;
    let table = fs::read_to_string(root.join("preparation/data.tsv"))?;
    let mut data = super::preparation::reference(&table)?;
    let cases = fs::read_to_string(out.join("cases.tsv"))?;
    assert_eq!(cases.lines().count(), 60);
    for line in cases.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let &[source, path, kind, pending, expected] = fields.as_slice() else {
            return Err("invalid remark answer case".into());
        };
        let original = fs::read(source)?;
        let request = Document::read(&original);
        let raw = fs::read(path)?;
        if kind != "-" {
            answers(&mut data, kind);
            let result = request.prepare_bid(&ISSUE, &data)?;
            diagnostics(&result.open, pending, path);
            assert!(result.document.as_bytes() == raw, "{path}");
            if kind == "double" {
                answers(&mut data, "complete");
                let error = request
                    .prepare_bid(&ISSUE, &data)
                    .err()
                    .ok_or("ambiguous PerfDescr label accepted")?;
                assert_eq!(error.code, "phase.complement");
            }
        }
        let errors = request.check_bid(&Document::read(&raw))?;
        diagnostics(&errors, expected, path);
        assert!(request.as_bytes() == original);
    }
    check_orders(&out)
}

fn check_orders(out: &Path) -> Result<()> {
    let choices = super::awards::choices("", false)?;
    let table = fs::read_to_string(out.join("orders.tsv"))?;
    assert_eq!(table.lines().count(), 69);
    for line in table.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let &[source, bid, path, variant, expected] = fields.as_slice() else {
            return Err("invalid remark order case".into());
        };
        let inputs = [fs::read(source)?, fs::read(bid)?, fs::read(path)?];
        let [request, offer, order] = inputs.each_ref().map(|bytes| Document::read(bytes));
        if variant == "derived" {
            let result = request.award_bid(&ISSUE, &offer, &choices)?;
            assert_eq!(result.open, [], "{path}");
            assert!(result.document.as_bytes() == inputs[2], "{path}");
        }
        let issues = request.check_award(&offer, &order)?;
        diagnostics(&issues, expected, path);
        for (doc, input) in [&request, &offer, &order].into_iter().zip(inputs) {
            assert!(doc.as_bytes() == input);
        }
    }
    Ok(())
}
