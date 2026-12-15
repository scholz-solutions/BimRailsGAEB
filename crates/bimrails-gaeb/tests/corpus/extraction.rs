use bimrails_gaeb::{Document, IssueData, Schema};
use std::{collections::HashMap, error::Error, fs, path::Path};

const ISSUE: IssueData<'_> = IssueData {
    date: "2026-11-17",
    program: "AVA Prüfung & Partner 1.2",
    boq_id: None,
};
const METHOD: &str = "REB23003-2009";
type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn derive(doc: &Document, kind: &str, raw: &[u8]) -> Result<()> {
    let result = if kind == "supplied" {
        doc.prepare_measurements(&ISSUE, Some(METHOD))?
    } else {
        doc.derive("31", &ISSUE)?
    };
    let expected: &[&str] = match kind {
        "empty" => &["phase.measurements", "phase.method"],
        "method" => &["phase.method"],
        _ => &[],
    };
    let mut codes: Vec<_> = result.open.iter().map(|d| d.code).collect();
    codes.sort_unstable();
    assert_eq!(codes, expected);
    assert!(result.open.iter().all(|d| d.line > 0 && d.column > 0));
    assert!(result.document.as_bytes() == raw);
    if kind == "extract" {
        assert_eq!(doc.measurements()?, result.document.measurements()?);
        assert_eq!(
            doc.prepare_measurements(&ISSUE, Some("REB23003-1979"))
                .err()
                .map(|e| e.code),
            Some("phase.method")
        );
    }
    Ok(())
}

fn values(reply: &Document, path: &Path) -> Result<()> {
    let data = fs::read_to_string(path.with_extension("expected"))?;
    let mut table = data.lines();
    for item in reply.measurements()? {
        super::measurements::verify(&mut table, &item)?;
    }
    assert!(table.next().is_none());
    Ok(())
}

fn verify(schema: &Schema, row: &[&str; 6]) -> Result<()> {
    let &[_, source, path, kind, code, point] = row;
    let original = fs::read(source)?;
    let raw = fs::read(path)?;
    let doc = Document::read(&original);
    let reply = Document::read(&raw);
    assert!(reply.diagnostics().is_empty(), "{path}");
    assert_eq!(
        schema.validate(&reply).is_empty(),
        !matches!(kind, "empty" | "method"),
        "{path}"
    );
    if matches!(kind, "extract" | "empty" | "method" | "supplied") {
        derive(&doc, kind, &raw)?;
    }
    if matches!(kind, "extract" | "native" | "supplied") {
        values(&reply, Path::new(path))?;
    }
    if !matches!(kind, "empty" | "method" | "source") {
        let issues = doc.check_measurements(&reply)?;
        if code == "-" {
            assert!(issues.is_empty(), "{path} {issues:?}");
        } else {
            assert!(
                issues
                    .iter()
                    .any(|d| d.code == format!("measurement.{code}")
                        && format!("{}:{}", d.line, d.column) == point),
                "{path} {issues:?}"
            );
        }
    }
    assert!(doc.as_bytes() == original && reply.as_bytes() == raw);
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<()> {
    let cases = fs::read_to_string(root.join("extraction/cases.tsv"))?;
    let mut schemas = HashMap::new();
    let mut count = 0;
    for line in cases.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let row: &[&str; 6] = fields.as_slice().try_into()?;
        if let std::collections::hash_map::Entry::Vacant(slot) = schemas.entry(row[0]) {
            slot.insert(Schema::compile(row[0])?);
        }
        verify(&schemas[row[0]], row)?;
        count += usize::from(row[3] == "extract");
    }
    assert_eq!(count, 31);
    Ok(())
}
