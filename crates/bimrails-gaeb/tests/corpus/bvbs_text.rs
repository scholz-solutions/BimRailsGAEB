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

fn header(result: &Document, issue: &IssueData<'_>) -> Result<(), Box<dyn Error>> {
    let profile = result.profile().ok_or("missing profile")?;
    let tree = roxmltree::Document::parse(str::from_utf8(result.as_bytes())?)?;
    let info = tree
        .root_element()
        .children()
        .find(|n| n.has_tag_name((profile.namespace, "GAEBInfo")))
        .ok_or("missing GAEBInfo")?;
    let fields = [
        ("Version", "3.3"),
        ("VersDate", "2021-05"),
        ("Date", issue.date),
        ("ProgSystem", issue.program),
    ];
    if profile.phase == "81" {
        assert_eq!(
            info.children().filter(roxmltree::Node::is_element).count(),
            fields.len()
        );
    }
    for (tag, value) in fields {
        let field = info
            .children()
            .find(|n| n.has_tag_name((profile.namespace, tag)));
        assert_eq!(field.and_then(|n| n.text()), Some(value));
    }
    Ok(())
}

fn issuers(out: &Path, schema: &Schema, issue: &IssueData<'_>) -> Result<(), Box<dyn Error>> {
    for index in 0..3 {
        let data = fs::read(out.join(format!("issuer-{index}.X81")))?;
        let doc = Document::read(&data);
        assert_eq!(schema.validate(&doc), []);
        let next = doc.reissue(schema, issue.date, issue.program)?;
        assert_eq!(schema.validate(&next), []);
        header(&next, issue)?;
        assert!(doc.as_bytes() == data);
    }
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let out = root.join("bvbs-text");
    let issue = IssueData {
        date: "2026-11-17",
        program: &format!("bimrails-gaeb {}", version()),
        boq_id: None,
    };
    let cases = fs::read_to_string(out.join("probe.tsv"))?;
    let first = cases.lines().next().ok_or("missing BVBS source")?;
    let [xsd, _, "3.3", "81", source, _] = first.split('\t').collect::<Vec<_>>()[..] else {
        return Err("invalid BVBS X81 case".into());
    };
    let raw = fs::read(source)?;
    let doc = Document::read(&raw);
    let data = import(&doc, &fs::read_to_string(out.join("inputs.tsv"))?)?;
    let schema = Schema::compile(xsd)?;
    let issued = doc.reissue(&schema, issue.date, issue.program)?;
    issuers(&out, &schema, &issue)?;
    let estimate = issued.prepare_estimate(&issue, &data)?;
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
    let docs = [issued, estimate.document, invitation.document];
    assert_eq!(cases.lines().count(), docs.len());
    for (row, result) in cases.lines().zip(docs) {
        let parts: Vec<_> = row.split('\t').collect();
        let &[xsd, path, "3.3", phase, _, _] = parts.as_slice() else {
            return Err("invalid BVBS text case".into());
        };
        let profile = result.profile().ok_or("missing profile")?;
        assert_eq!((profile.version, profile.phase), ("3.3", phase));
        header(&result, &issue)?;
        assert_eq!(result.diagnostics(), []);
        assert_eq!(result.check_rules()?, []);
        assert_eq!(Schema::compile(xsd)?.validate(&result), []);
        assert!(result.to_bytes().as_ref() == fs::read(path)?);
    }
    Ok(())
}
