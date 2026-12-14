use bimrails_gaeb::{Conversion, Document, Schema};
use std::{collections::HashMap, error::Error, fs, path::Path};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("conversions.tsv"))?;
    assert_ne!(cases, "");
    let folder = root.join("conversion/audit");
    let results = fs::read_to_string(folder.join("results.tsv"))?;
    let judgments: HashMap<_, _> = results
        .lines()
        .filter_map(|row| {
            let mut fields = row.split('\t');
            let name = Path::new(fields.nth(1)?).file_name()?;
            Some((name, fields.nth(5)? == "valid"))
        })
        .collect();
    for (index, line) in cases.lines().enumerate() {
        let fields: Vec<_> = line.split('\t').collect();
        let &[source, version, phase, release, target, reference, mode] = fields.as_slice() else {
            return Err("invalid conversion reference".into());
        };
        let raw = fs::read(source)?;
        let doc = Document::read(&raw);
        if mode == "missing" {
            let error = doc.convert(target).err().ok_or("accepted missing phase")?;
            assert!(
                error.message.contains(target) && error.message.contains(phase),
                "{line}: {error}"
            );
            continue;
        }
        let forward = doc.convert(target)?;
        assert!(doc.as_bytes() == raw, "{line}");
        let output = &forward.document;
        let path = folder.join(format!("{index}.xml"));
        let valid = judgments
            .get(path.file_name().ok_or("missing output name")?)
            .ok_or("missing audit row")?;
        assert!(output.as_bytes() == fs::read(path)?, "{line}");
        assert_eq!(forward.open.is_empty(), *valid, "{line}");
        assert!(
            forward
                .open
                .iter()
                .all(|d| d.line > 0 && d.column > 0 && !d.code.is_empty()),
            "{line}"
        );
        let identity = output.profile().ok_or("missing target profile")?;
        assert_eq!(
            (identity.version, identity.phase),
            (target, phase),
            "{line}"
        );
        report(&forward, mode, line);
        let kept = retained(&raw, &fs::read(reference)?, &forward, line);
        let back = output.convert_release(version, release)?;
        if !matches!(mode, "project" | "forbidden") {
            assert!(back.losses.is_empty(), "{line}");
        }
        retained(output.as_bytes(), &kept, &back, line);
    }
    check_schemas(root)
}

fn check_schemas(root: &Path) -> Result<(), Box<dyn Error>> {
    let controls = fs::read_to_string(root.join("conversion/schema.tsv"))?;
    assert_ne!(controls, "");
    let mut previous = "";
    let mut schema = None;
    for line in controls.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let &[xsd, file, verdict] = fields.as_slice() else {
            return Err("invalid conversion verdict".into());
        };
        if xsd != previous {
            schema = Some(Schema::compile(xsd)?);
            previous = xsd;
        }
        let doc = Document::read(&fs::read(file)?);
        let errors = schema.as_ref().ok_or("missing schema")?.validate(&doc);
        assert_eq!(
            errors.is_empty(),
            verdict == "True",
            "{line}: {:?}",
            errors.first()
        );
        assert!(
            errors
                .iter()
                .all(|e| e.line > 0 && e.column > 0 && !e.code.is_empty()),
            "{file}"
        );
    }
    Ok(())
}

fn report(result: &Conversion, mode: &str, context: &str) {
    match mode {
        "preserve" | "required" => {
            assert!(result.losses.is_empty(), "{context}");
            if mode == "required" {
                assert!(
                    result
                        .open
                        .iter()
                        .any(|d| d.message.contains("BoQ") && d.line > 0 && d.column > 0),
                    "{context}"
                );
            } else {
                assert!(result.open.is_empty(), "{context}");
            }
        }
        "forbidden" => assert!(!result.losses.is_empty(), "{context}"),
        "project" => {}
        original => {
            assert_eq!(result.losses.len(), 1, "{context}");
            let path = if original.contains("xml:space") {
                "/GAEB/@xml:space"
            } else {
                "/GAEB/PrjInfo/PrjID"
            };
            assert_eq!(result.losses[0].path, path, "{context}");
            assert_eq!(result.losses[0].original, original.as_bytes(), "{context}");
            assert!(result.open.is_empty(), "{context}");
        }
    }
}

fn retained(raw: &[u8], projected: &[u8], result: &Conversion, context: &str) -> Vec<u8> {
    let mut source = Vec::with_capacity(raw.len());
    let mut expected = Vec::with_capacity(projected.len());
    let (mut original, mut target) = (0, 0);
    for loss in &result.losses {
        assert!(
            !loss.path.is_empty() && !loss.reason.is_empty(),
            "{context}"
        );
        let start = loss.offset;
        let end = start + loss.original.len();
        assert!(
            original <= start && start < end && end <= raw.len(),
            "{context}"
        );
        assert_eq!(&raw[start..end], loss.original, "{context}");
        // The namespace precedes these fields. Version and VersDate have fixed width.
        let shifted = projected.len() - (raw.len() - start);
        let after = shifted + loss.original.len();
        assert_eq!(&projected[shifted..after], loss.original, "{context}");
        source.extend_from_slice(&raw[original..start]);
        expected.extend_from_slice(&projected[target..shifted]);
        (original, target) = (end, after);
    }
    source.extend_from_slice(&raw[original..]);
    expected.extend_from_slice(&projected[target..]);
    assert!(result.document.as_bytes() == expected, "{context}");
    source
}
