use bimrails_gaeb::{AwardData, Bidder, Decimal, Document, IssueData, Schema};
use std::{error::Error, fs, path::Path};

pub(super) fn choices(table: &str, owner: bool) -> Result<AwardData, Box<dyn Error>> {
    let mut data = AwardData {
        contract_number: Some("BR-2026".into()),
        contract_date: Some("2026-11-17".into()),
        owner: owner.then(|| Bidder {
            name: "Auftraggeber".into(),
            street: "Mauerweg 1".into(),
            postal_code: "12345".into(),
            city: "Berlin".into(),
        }),
        ..AwardData::default()
    };
    for row in table.lines() {
        let fields: Vec<_> = row.split('\t').collect();
        match fields.as_slice() {
            ["alternatives", key, serial] => {
                data.alternatives.insert((*key).into(), (*serial).into());
            }
            ["provisional", key, accepted] => {
                data.provisional.insert((*key).into(), accepted.parse()?);
            }
            ["IT" | "Total", _] => {}
            _ => return Err("invalid contract input".into()),
        }
    }
    Ok(data)
}

pub(super) fn amounts(doc: &Document, table: &str) -> Result<(), Box<dyn Error>> {
    for name in ["IT", "Total"] {
        let mut actual: Vec<_> = doc
            .decimals()
            .iter()
            .filter(|v| v.name == name)
            .map(|v| v.number.value().clone())
            .collect();
        let mut expected = Vec::new();
        for row in table
            .lines()
            .filter_map(|s| s.strip_prefix(&format!("{name}\t")))
        {
            expected.push(Decimal::parse(row).ok_or("invalid amount")?.value().clone());
        }
        actual.sort();
        expected.sort();
        assert_eq!(actual, expected, "{name}");
    }
    Ok(())
}

fn pending(
    request: &Document,
    offer: &Document,
    data: &AwardData,
    issue: &IssueData<'_>,
) -> Result<Document, Box<dyn Error>> {
    let draft = request.award_bid(issue, offer, &AwardData::default())?;
    let expected = [
        ("phase.contract", 2),
        ("phase.owner", usize::from(data.owner.is_some())),
        ("phase.alternative", data.alternatives.len()),
        ("phase.provisional", data.provisional.len()),
    ];
    assert_eq!(
        draft
            .open
            .iter()
            .filter(|d| d.code != "phase.required")
            .count(),
        expected.iter().map(|(_, n)| n).sum::<usize>()
    );
    for (code, count) in expected {
        assert_eq!(
            draft
                .open
                .iter()
                .filter(|d| d.code == code && d.line > 0 && d.column > 0)
                .count(),
            count,
            "{code}"
        );
    }
    Ok(draft.document)
}

fn rejections(
    root: &Path,
    request: &Document,
    offer: &Document,
    data: &AwardData,
    issue: &IssueData<'_>,
) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("bvbs-offer/cases.tsv"))?;
    let path = cases
        .lines()
        .find(|line| line.starts_with("52\t"))
        .and_then(|line| line.split('\t').nth(2))
        .ok_or("missing BVBS offer")?;
    let original = Document::read(&fs::read(path)?);
    let mut group = data.clone();
    group.alternatives.insert("1".into(), "9".into());
    let mut item = data.clone();
    item.provisional.insert("unknown".into(), false);
    let mut invalid_day = data.clone();
    invalid_day.contract_date = Some("2025-02-29".into());
    for (selected, changes, code) in [
        (&original, data, "bid.complement"),
        (offer, &group, "phase.alternative"),
        (offer, &item, "phase.provisional"),
        (offer, &invalid_day, "phase.contract"),
    ] {
        let err = request
            .award_bid(issue, selected, changes)
            .err()
            .ok_or("invalid award accepted")?;
        assert_eq!(err.code, code);
        assert!(err.line > 0 && err.column > 0);
    }
    Ok(())
}

fn exercise(folder: &Path, line: &str, issue: &IssueData<'_>) -> Result<(), Box<dyn Error>> {
    let fields: Vec<_> = line.split('\t').collect();
    let &[key, source, bid, target, owner, partial] = fields.as_slice() else {
        return Err("invalid award inputs".into());
    };
    let raw = fs::read(source)?;
    let quoted = fs::read(bid)?;
    let request = Document::read(&raw);
    let offer = Document::read(&quoted);
    let table = fs::read_to_string(folder.join(format!("{key}.tsv")))?;
    let data = choices(&table, owner == "True")?;
    let schema = Schema::compile(target)?;
    assert_eq!(request.check_bid(&offer)?, []);
    if key == "bvbs52-0" {
        rejections(
            folder.parent().ok_or("missing corpus")?,
            &request,
            &offer,
            &data,
            issue,
        )?;
    }
    let draft = pending(&request, &offer, &data, issue)?;
    let full = request.award_bid(issue, &offer, &data)?;
    assert_eq!(full.open, [], "{line}");
    let again = request.award_bid(issue, &offer, &data)?;
    assert!(again.document.as_bytes() == full.document.as_bytes());
    amounts(&full.document, &table)?;
    for (i, doc, valid) in [(0, draft, partial == "True"), (1, full.document, true)] {
        let profile = doc.profile().ok_or("missing contract profile")?;
        assert_eq!(profile.phase, "86");
        assert_eq!(
            profile.version,
            request.profile().ok_or("missing source profile")?.version
        );
        assert_eq!(schema.validate(&doc).is_empty(), valid, "{line}");
        assert!(
            doc.as_bytes() == fs::read(folder.join(format!("{key}-{i}.X86")))?,
            "{line}"
        );
    }
    assert!(request.as_bytes() == raw && offer.as_bytes() == quoted);
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let folder = root.join("awards");
    let cases = fs::read_to_string(folder.join("cases.tsv"))?;
    assert_eq!(cases.lines().count(), 20);
    let issue = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        ..IssueData::default()
    };
    for line in cases.lines() {
        exercise(&folder, line, &issue)?;
    }
    Ok(())
}
