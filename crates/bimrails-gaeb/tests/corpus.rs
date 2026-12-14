//! Public API checks driven by the independently validated manifest.
use bimrails_gaeb::{Document, Schema};
use std::fs;

#[test]
#[ignore = "requires verification/check.py and external GAEB/BVBS archives"]
fn conformance() {
    let path = std::env::var("GAEB_CASES").expect("GAEB_CASES");
    let path = std::path::Path::new(&path);
    let manifest = fs::read_to_string(path).expect("case manifest");
    assert_ne!(manifest, "");
    let mut previous = "";
    let mut compiled = None;
    for (index, line) in manifest.lines().enumerate() {
        let row: Vec<_> = line.split('\t').collect();
        let &[xsd, file, version, phase, family, kind, verdict] = row.as_slice() else {
            panic!("bad manifest row {line}")
        };
        if xsd != previous {
            compiled = Some(Schema::compile(xsd).expect("compile XSD"));
            previous = xsd;
        }
        let bytes = fs::read(file).expect("instance");
        let doc = Document::read(&bytes);
        assert!(bytes == doc.as_bytes(), "round trip {file}");
        if matches!(kind, "valid" | "foreign" | "date") {
            assert!(
                doc.diagnostics().is_empty(),
                "{file}: {:?}",
                doc.diagnostics()
            );
            let id = doc.profile().expect("identified");
            assert_eq!(
                (id.version, id.phase, id.family),
                (version, phase, family),
                "{file}"
            );
        } else {
            assert!(!doc.diagnostics().is_empty(), "{file}");
            assert!(doc.profile().is_none(), "{file}");
        }
        let errors = compiled.as_ref().expect("compiled schema").validate(&doc);
        if verdict == "True" {
            let reference = path.with_file_name("decimals").join(format!("{index}.tsv"));
            let expected = fs::read_to_string(reference).expect("XSD decimal oracle");
            verify_decimals(&doc, &expected, file).expect("decimal reference");
        }
        verify_locations(kind, &bytes, &errors).expect("generated source");
        assert_eq!(
            errors.is_empty(),
            verdict == "True",
            "{file}: {:?}",
            errors.first()
        );
        assert!(
            errors
                .iter()
                .all(|e| e.line > 0 && e.column > 0 && !e.code.is_empty()),
            "{file}"
        );
    }
}

fn verify_locations(
    kind: &str,
    bytes: &[u8],
    errors: &[bimrails_gaeb::Diagnostic],
) -> Result<(), &'static str> {
    let tags: &[&str] = match kind {
        "version" => &["<Version>"],
        "phase" => &["<DP>"],
        "date" => &["<Date>"],
        "multiple" => &["<Version>", "<Date>", "<DP>"],
        _ => &[],
    };
    for tag in tags {
        let text = std::str::from_utf8(bytes).map_err(|_| "invalid UTF-8")?;
        let (prefix, _) = text.split_once(tag).ok_or("missing mutated tag")?;
        let line = prefix.split('\n').count();
        let column = prefix
            .rsplit('\n')
            .next()
            .unwrap_or_default()
            .chars()
            .count()
            + 1;
        assert!(
            errors.iter().any(|e| (e.line, e.column) == (line, column)),
            "{tag} at {line}:{column}, got {errors:?}"
        );
    }
    Ok(())
}

fn verify_decimals(doc: &Document, expected: &str, file: &str) -> Result<(), &'static str> {
    assert_eq!(doc.decimals().len(), expected.lines().count(), "{file}");
    for (field, row) in doc.decimals().iter().zip(expected.lines()) {
        let columns: Vec<_> = row.split('\t').collect();
        let &[name, lexical, value] = columns.as_slice() else {
            panic!("oracle row {row}")
        };
        assert_eq!(field.name, name);
        assert_eq!(
            field.number.lexical(),
            lexical
                .replace("\\n", "\n")
                .replace("\\r", "\r")
                .replace("\\t", "\t")
        );
        assert_eq!(
            field.number.value(),
            &value
                .parse::<bigdecimal::BigDecimal>()
                .map_err(|_| "oracle number")?
        );
    }
    Ok(())
}
