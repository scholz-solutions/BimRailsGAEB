use super::awards::{amounts, choices};
use bimrails_gaeb::{Document, IssueData, Schema};
use std::{error::Error, fs, path::Path};

fn rejected(
    request: &Document,
    offer: &Document,
    issue: &IssueData<'_>,
    data: &bimrails_gaeb::AwardData,
    last: &str,
) -> Result<(), Box<dyn Error>> {
    for (id, value) in [("missing", "Approved"), (last, "Filed")] {
        let mut invalid = data.clone();
        invalid.supplements.insert(id.into(), value.into());
        let error = request
            .award_bid(issue, offer, &invalid)
            .err()
            .ok_or("invalid decision accepted")?;
        assert_eq!(error.code, "phase.supplement");
    }
    Ok(())
}

fn exercise(root: &Path, line: &str, issue: &IssueData<'_>) -> Result<(), Box<dyn Error>> {
    let columns: Vec<_> = line.split('\t').collect();
    let &[index, key, bid, xsd, owner, decisions, number, status] = columns.as_slice() else {
        return Err("invalid supplement case".into());
    };
    let folder = root.join("supplement_awards");
    let target = |kind| fs::read(folder.join(format!("{index}-{kind}.X86")));
    let raw = fs::read(folder.join(format!("{index}-request.X83")))?;
    let quoted = fs::read(bid)?;
    let request = Document::read(&raw);
    let offer = Document::read(&quoted);
    assert_eq!(request.check_rules()?, []);
    assert_eq!(request.check_bid(&offer)?, []);
    let schema = Schema::compile(xsd)?;
    let table = fs::read_to_string(root.join(format!("awards/{key}.tsv")))?;
    let mut data = choices(&table, owner == "True")?;
    let mut last = "";
    for entry in decisions.split_whitespace() {
        let (id, value) = entry.split_once('=').ok_or("missing supplement status")?;
        data.supplements.insert(id.into(), value.into());
        last = id;
    }
    let mut partial = data.clone();
    partial.supplements.remove(last).ok_or("missing decision")?;
    let draft = request.award_bid(issue, &offer, &partial)?;
    let open: Vec<_> = draft
        .open
        .iter()
        .map(|d| d.code)
        .filter(|c| *c != "phase.required")
        .collect();
    assert_eq!(open, ["phase.supplement"]);
    assert!(draft.document.as_bytes() == target("draft")?);
    assert_ne!(schema.validate(&draft.document), []);
    let full = request.award_bid(issue, &offer, &data)?;
    assert_eq!(full.open, []);
    let doc = full.document;
    assert!(doc.as_bytes() == target("full")?);
    assert_eq!(schema.validate(&doc), []);
    assert_eq!(doc.check_rules()?, []);
    assert_eq!(request.check_award(&offer, &doc)?, []);
    amounts(&doc, &table)?;
    for (field, site) in [("number", number), ("status", status)] {
        let wrong = Document::read(&target(field)?);
        assert_eq!(schema.validate(&wrong), []);
        let errors = request.check_award(&offer, &wrong)?;
        let [diagnostic] = errors.as_slice() else {
            return Err(format!("{index}-{field}: {errors:?}").into());
        };
        assert_eq!(diagnostic.code, "award.supplement");
        assert_eq!(format!("{}:{}", diagnostic.line, diagnostic.column), site);
    }
    rejected(&request, &offer, issue, &data, last)?;
    assert!(request.as_bytes() == raw && offer.as_bytes() == quoted);
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("supplement_awards/cases.tsv"))?;
    assert_eq!(cases.lines().count(), 4);
    let issue = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        ..IssueData::default()
    };
    for line in cases.lines() {
        exercise(root, line, &issue)?;
    }
    Ok(())
}
