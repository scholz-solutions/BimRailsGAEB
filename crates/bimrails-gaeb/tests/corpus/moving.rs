use bimrails_gaeb::{Document, Schema};
use std::{error::Error, fs, path::Path};

fn verify(doc: &Document, schema: &Schema, row: &[&str]) -> Result<(), Box<dyn Error>> {
    let &[_, _, op, parent, arg, status, target] = row else {
        return Err("invalid destination case".into());
    };
    let editor = doc.editor();
    let (functional, live) = match op {
        "append" => {
            let bytes = fs::read(arg)?;
            (
                doc.append(schema, parent, &bytes),
                editor.append(schema, parent, &bytes),
            )
        }
        "insert_before" => {
            let bytes = fs::read(arg)?;
            (
                doc.insert_before(schema, parent, &bytes),
                editor.insert_before(schema, parent, &bytes),
            )
        }
        "move_before" => (
            doc.move_before(schema, arg, parent),
            editor.move_before(schema, arg, parent),
        ),
        "move" => (
            doc.move_to(schema, arg, parent),
            editor.move_to(schema, arg, parent),
        ),
        _ => return Err("unknown operation".into()),
    };
    if status == "ok" {
        live?;
        let expected = fs::read(target)?;
        let changed = functional?;
        assert!(
            changed.as_bytes() == expected && editor.document()?.as_bytes() == expected,
            "{target}"
        );
        assert!(
            schema.validate(&changed).is_empty() && changed.check_rules()?.is_empty(),
            "{target}"
        );
    } else {
        assert!(functional.is_err() && live.is_err(), "{row:?}");
        assert!(editor.document()?.as_bytes() == doc.as_bytes());
        let code = match status {
            "digits" => "oz.category-digits",
            "cycle" => "edit.move",
            "container" => "edit.kind",
            "oz.duplicate" => status,
            _ => return Ok(()),
        };
        assert!(functional.is_err_and(|d| d.code == code));
        assert!(live.is_err_and(|d| d.code == code));
    }
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("moving/cases.tsv"))?;
    let rows: Vec<_> = cases
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .collect();
    assert_eq!(rows.len(), 111);
    for batch in rows.chunk_by(|a, b| a.get(..2) == b.get(..2)) {
        let &[xsd, source, ..] = batch[0].as_slice() else {
            return Err("missing move source".into());
        };
        let schema = Schema::compile(xsd)?;
        let raw = fs::read(source)?;
        let doc = Document::read(&raw);
        assert!(
            doc.diagnostics().is_empty()
                && schema.validate(&doc).is_empty()
                && doc.check_rules()?.is_empty()
        );
        for row in batch {
            verify(&doc, &schema, row)?;
            assert!(doc.as_bytes() == raw);
        }
    }
    Ok(())
}
