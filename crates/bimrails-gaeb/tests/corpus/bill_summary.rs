use bimrails_gaeb::{Document, IssueData, Schema};
use std::{
    collections::{BTreeMap, HashMap, hash_map::Entry},
    error::Error,
    fs,
    path::Path,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const ISSUE: IssueData<'_> = IssueData {
    date: "2026-11-17",
    program: "AVA Prüfung & Partner 1.2",
    boq_id: None,
};

fn rejected(source: &Document, phase: &str, details: Option<&Document>) {
    let result = source.prepare_invoice_without_items(phase, &ISSUE, details);
    assert_eq!(result.err().map(|d| d.code), Some("phase.input"));
}

fn derive(source: &Document, header: &Document, phase: &str, out: &Path) -> Result<Document> {
    let raw = source.to_bytes();
    let result = source.prepare_invoice_without_items(phase, &ISSUE, Some(header))?;
    assert_eq!(result.open, []);
    assert_eq!(result.document.check_rules()?, []);
    assert_eq!(source.check_invoice(&result.document)?, []);
    assert!(result.document.as_bytes() == fs::read(out.join("ready.xml"))?);
    let draft = source.prepare_invoice_without_items(phase, &ISSUE, None)?;
    assert!(draft.document.as_bytes() == fs::read(out.join("pending.xml"))?);
    let mut required = vec!["InvoiceCreator"];
    if phase == "89" {
        required.extend([
            "InvoiceHeader",
            "InvoiceRecipient",
            "InvoiceShare",
            "TotalGross",
        ]);
    }
    let mut fields = Vec::new();
    for issue in &draft.open {
        assert_eq!(issue.code, "phase.required");
        fields.push(issue.message.rsplit('/').next().ok_or("missing field")?);
    }
    fields.sort_unstable();
    assert_eq!(fields, required);
    assert!(source.as_bytes() == raw.as_ref());
    Ok(result.document)
}

pub(super) fn check(root: &Path) -> Result<()> {
    let cases = fs::read_to_string(root.join("bill_summary/cases.tsv"))?;
    assert_eq!(cases.lines().count(), 5);
    let mut schemas = HashMap::new();
    for row in cases.lines() {
        let [x, y, path, folder, phase, site]: [&str; 6] = row
            .split('\t')
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "invalid invoice summary case")?;
        for xsd in [x, y] {
            if let Entry::Vacant(slot) = schemas.entry(xsd) {
                slot.insert(Schema::compile(xsd)?);
            }
        }
        let out = Path::new(folder);
        let case = Path::new(path);
        let original = fs::read(case.join("source.X86"))?;
        let source = Document::read(&original);
        let bare = Document::read(&fs::read(out.join("bare.X86"))?);
        let details = fs::read(out.join("details.xml"))?;
        let header = Document::read(&details);
        assert_eq!(schemas[x].validate(&bare), []);
        assert_eq!(schemas[y].validate(&header), []);
        let ready = derive(&bare, &header, phase, out)?;
        assert_eq!(schemas[y].validate(&ready), []);
        let pending = Document::read(&fs::read(out.join("pending.xml"))?);
        assert_ne!(schemas[y].validate(&pending), []);
        if phase == "89" {
            derive(&source, &header, phase, out)?;
        } else {
            rejected(&source, phase, Some(&header));
            rejected(&source, phase, None);
            let issues = source.check_invoice(&ready)?;
            let [issue] = issues.as_slice() else {
                return Err(format!("expected invoice.bill for {folder}: {issues:?}").into());
            };
            assert_eq!(issue.code, "invoice.bill");
            assert_eq!(format!("{}:{}", issue.line, issue.column), site);
        }
        let full = Document::read(&fs::read(case.join("expected.xml"))?);
        rejected(&bare, phase, Some(&full));
        let normal = source.prepare_invoice(phase, &ISSUE, &BTreeMap::new(), None)?;
        assert_eq!(
            normal
                .open
                .iter()
                .filter(|d| d.code == "phase.quantity")
                .count(),
            11
        );
        assert!(normal.document.as_bytes() == fs::read(case.join("empty.xml"))?);
        assert!(source.as_bytes() == original && header.as_bytes() == details);
    }
    Ok(())
}
