use bimrails_gaeb::{Document, IssueData, Schema};
use std::{error::Error, fs, path::Path};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("tender/cases.tsv"))?;
    let mut previous = "";
    let mut schema = None;
    let mut priced = 0;
    for line in cases.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let &[xsd, source, target, version, phase, kind, valid, key] = fields.as_slice() else {
            return Err("invalid tender case".into());
        };
        let checked = derive((source, target), (version, phase), kind, key, valid, line)?;
        priced += usize::from(kind == "priced");
        if previous != xsd {
            previous = xsd;
            schema = Some(Schema::compile(xsd)?);
        }
        let issues = schema.as_ref().ok_or("missing schema")?.validate(&checked);
        assert_eq!(
            issues.is_empty(),
            valid == "True",
            "{line}: {:?}",
            issues.first()
        );
    }
    assert!(priced >= 10);
    Ok(())
}

fn derive(
    (source, target): (&str, &str),
    (version, phase): (&str, &str),
    kind: &str,
    key: &str,
    valid: &str,
    line: &str,
) -> Result<Document, Box<dyn Error>> {
    let raw = fs::read(source)?;
    let doc = Document::read(&raw);
    let mut data = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        ..IssueData::default()
    };
    let checked = if matches!(kind, "invalid" | "input") {
        if kind == "invalid" {
            assert!(doc.derive("83", &data).is_err(), "{line}");
        }
        doc
    } else {
        let from = doc.profile().ok_or("missing source profile")?;
        assert_eq!((from.version, from.phase), (version, phase), "{line}");
        if key != "-" {
            let pending = doc.derive("83", &data)?;
            assert!(
                pending.open.iter().any(|d| d.message.contains("BoQID")),
                "{line}"
            );
            data.boq_id = Some(key);
        }
        let result = doc.derive("83", &data)?;
        assert_eq!(result.open.is_empty(), valid == "True", "{line}");
        assert!(doc.derive("97", &data).is_err(), "{line}");
        let again = doc.derive("83", &data)?;
        assert_eq!(result.open, again.open, "{line}");
        assert!(
            again.document.as_bytes() == result.document.as_bytes(),
            "{line}"
        );
        assert!(doc.as_bytes() == raw, "{line}");
        let to = result.document.profile().ok_or("missing target profile")?;
        assert_eq!((to.version, to.phase), (version, "83"), "{line}");
        assert!(result.document.as_bytes() == fs::read(target)?, "{line}");
        result.document
    };
    Ok(checked)
}
