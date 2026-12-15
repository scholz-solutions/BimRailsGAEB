use bimrails_gaeb::{Decimal, Document, EstimateData, IssueData, Schema, version};
use std::{error::Error, fs, path::Path};

fn import(source: &Document, table: &str) -> Result<EstimateData, Box<dyn Error>> {
    let mut data = EstimateData::default();
    let editor = source.editor();
    assert_eq!(table.lines().count(), 28);
    for line in table.lines() {
        let parts: Vec<_> = line.split('\t').collect();
        let &[id, start, end, up] = parts.as_slice() else {
            return Err("invalid BVBS input".into());
        };
        let range = start.parse::<usize>()?..end.parse::<usize>()?;
        assert!(editor.element(id)?.to_bytes()? == source.as_bytes()[range]);
        if up != "-" {
            data.prices
                .insert(id.into(), Decimal::parse(up).ok_or("invalid BVBS UP")?);
        }
    }
    assert_eq!(data.prices.len(), 18);
    Ok(data)
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let out = root.join("bvbs-text");
    let issue = IssueData {
        date: "2026-11-17",
        program: &format!("bimrails-gaeb {}", version()),
        boq_id: None,
    };
    let cases = fs::read_to_string(out.join("probe.tsv"))?;
    let source = cases
        .lines()
        .next()
        .and_then(|row| row.split('\t').nth(4))
        .ok_or("missing BVBS source")?;
    let raw = fs::read(source)?;
    let doc = Document::read(&raw);
    let data = import(&doc, &fs::read_to_string(out.join("inputs.tsv"))?)?;
    let estimate = doc.prepare_estimate(&issue, &data)?;
    let invitation = estimate.document.derive(
        "83",
        &IssueData {
            boq_id: Some("a6371bdd-7fdc-4b7e-a88c-109205ede7cb"),
            ..issue
        },
    )?;
    assert_eq!(estimate.open, []);
    assert_eq!(invitation.open, []);
    assert!(doc.as_bytes() == raw);
    let docs = [doc, estimate.document, invitation.document];
    assert_eq!(cases.lines().count(), docs.len());
    for (row, result) in cases.lines().zip(docs) {
        let parts: Vec<_> = row.split('\t').collect();
        let &[xsd, path, "3.3", phase, _, _] = parts.as_slice() else {
            return Err("invalid BVBS text case".into());
        };
        let profile = result.profile().ok_or("missing profile")?;
        assert_eq!((profile.version, profile.phase), ("3.3", phase));
        assert_eq!(result.diagnostics(), []);
        assert_eq!(result.check_rules()?, []);
        assert_eq!(Schema::compile(xsd)?.validate(&result), []);
        assert!(result.to_bytes().as_ref() == fs::read(path)?);
    }
    Ok(())
}
