use bimrails_gaeb::{Document, Editor, Schema};
use std::{error::Error, fs, path::Path};

fn step(schema: &Schema, editor: &Editor, row: &[&str]) -> Result<(), Box<dyn Error>> {
    let &[_, _, op, key, arg, path, status, expected] = row else {
        return Err("invalid lot case".into());
    };
    let previous = editor.document()?;
    let snapshot = previous.as_bytes().to_vec();
    let handle = editor.element(key)?;
    let saved = handle.to_bytes()?;
    let raw = fs::read(path)?;
    let candidate = Document::read(&raw);
    assert_eq!(schema.validate(&candidate), []);
    let found = candidate
        .check_rules()?
        .iter()
        .map(|e| format!("{}@{}:{}", e.code, e.line, e.column))
        .collect::<Vec<_>>()
        .join(" ");
    assert_eq!(
        if found.is_empty() { "-" } else { &found },
        expected,
        "{row:?}"
    );
    let (functional, live) = match op {
        "renumber" => (
            previous.renumber(schema, key, arg, None),
            editor.renumber(schema, key, arg, None),
        ),
        "move_to" => (
            previous.move_to(schema, key, arg),
            editor.move_to(schema, key, arg),
        ),
        "move_before" => (
            previous.move_before(schema, key, arg),
            editor.move_before(schema, key, arg),
        ),
        _ => return Err("unknown lot operation".into()),
    };
    if status == "ok" {
        live?;
        assert!(functional?.as_bytes() == raw && editor.document()?.as_bytes() == raw);
    } else {
        let (code, _) = expected.split_once('@').ok_or("missing fault location")?;
        assert!(functional.is_err_and(|e| e.code == code), "{row:?}");
        assert!(live.is_err_and(|e| e.code == code), "{row:?}");
        assert!(editor.document()?.as_bytes() == snapshot && handle.to_bytes()? == saved);
    }
    assert!(previous.as_bytes() == snapshot);
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("lot_edits/cases.tsv"))?;
    let rows: Vec<_> = cases
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .collect();
    assert_eq!(rows.len(), 85);
    for group in rows.chunk_by(|a, b| a.get(..2) == b.get(..2)) {
        let &[xsd, source, ..] = group[0].as_slice() else {
            return Err("missing lot source".into());
        };
        let schema = Schema::compile(xsd)?;
        let raw = fs::read(source)?;
        let doc = Document::read(&raw);
        assert_eq!(schema.validate(&doc), []);
        let issues = doc.check_rules()?;
        assert_eq!(
            issues.len(),
            if source.ends_with("Musterdatei_3.1_2008-004.X86") {
                4
            } else {
                0
            }
        );
        assert!(issues.iter().all(|d| d.code == "total.category-tax"));
        let editor = doc.editor();
        for row in group {
            step(&schema, &editor, row)?;
            assert!(doc.as_bytes() == raw);
        }
    }
    Ok(())
}
