use bimrails_gaeb::{Document, Schema};
use std::{error::Error, fs, path::Path};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("order-rules/cases.tsv"))?;
    assert_eq!(cases.lines().count(), 40);
    let mut last = "";
    let mut schema = None;
    let mut violations = 0;
    for row in cases.lines() {
        let [xsd, path, expected] = row.split('\t').collect::<Vec<_>>()[..] else {
            return Err("invalid order rule case".into());
        };
        if last != xsd {
            last = xsd;
            schema = Some(Schema::compile(xsd)?);
        }
        let doc = Document::read(&fs::read(path)?);
        assert_eq!(doc.diagnostics(), []);
        assert_eq!(schema.as_ref().ok_or("missing schema")?.validate(&doc), []);
        let issues = doc.check_rules()?;
        assert!(issues.iter().all(|issue| issue.message.contains('§')));
        violations += issues.len();
        let actual = issues
            .iter()
            .map(|e| format!("{}@{}:{}", e.code, e.line, e.column))
            .collect::<Vec<_>>()
            .join(",");
        assert_eq!(
            if actual.is_empty() { "-" } else { &actual },
            expected,
            "{path}"
        );
    }
    assert_eq!(violations, 30);
    Ok(())
}
