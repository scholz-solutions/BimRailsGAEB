use bimrails_gaeb::{
    AlternativeData, AwardData, BidData, Derivation, Diagnostic, Document, IssueData, Schema,
};
use std::{error::Error, fs, path::Path};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const ISSUE: IssueData<'_> = IssueData {
    date: "2026-11-17",
    program: "AVA Prüfung & Partner 1.2",
    boq_id: None,
};

fn prepare(
    request: &Document,
    bid: &BidData,
    item: &str,
    mode: &str,
) -> std::result::Result<Derivation, Diagnostic> {
    let mut data = bid.clone();
    for (label, text) in [("60", "50"), ("61", "71")] {
        data.complements
            .insert((item.into(), label.into()), text.into());
    }
    let label = if mode == "numeric" { "+0060" } else { "60" };
    for (n, id, text) in [
        (1, "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa", "61"),
        (2, "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb", "62"),
    ] {
        if mode == "alias" {
            data.complements
                .insert((id.into(), "60".into()), text.into());
        } else if mode != "missing" || n != 2 {
            data.sub_complements
                .insert((item.into(), n, label.into()), text.into());
        }
    }
    if mode == "overlap" {
        data.sub_complements
            .insert((item.into(), 2, "+060".into()), "90".into());
    }
    if mode == "duplicate" {
        data.sub_complements
            .insert((item.into(), 1, "61".into()), "71".into());
    }
    if mode == "unknown" {
        data.sub_complements
            .insert((item.into(), 3, "60".into()), "61".into());
    }
    if matches!(mode, "Identical" | "Modified") {
        let alt = AlternativeData {
            bid: data,
            permitted: true,
            statuses: [(item.into(), mode.into())].into(),
            ..AlternativeData::default()
        };
        return request.prepare_alternative(&ISSUE, &alt);
    }
    request.prepare_bid(&ISSUE, &data)
}

fn diagnostics(issues: &[Diagnostic], expected: &str, case: &str) {
    let mut actual: Vec<_> = issues
        .iter()
        .map(|d| format!("{}@{}:{}", d.code, d.line, d.column))
        .collect();
    actual.sort_unstable();
    assert_eq!(actual.join(","), expected.trim_matches('-'), "{case}");
}

fn case(
    folder: &Path,
    request: &Document,
    data: &BidData,
    item: &str,
    award: &AwardData,
    line: &str,
) -> Result<()> {
    let fields: Vec<_> = line.split('\t').collect();
    let &[mode, b, c, pending, expected] = fields.as_slice() else {
        return Err("invalid subitem text probe".into());
    };
    let bid = Document::read(&fs::read(folder.join(b))?);
    if !matches!(mode, "check" | "placeholder") {
        let result = prepare(request, data, item, mode)?;
        diagnostics(&result.open, pending, line);
        assert!(result.document.as_bytes() == bid.as_bytes(), "{line}");
    }
    let mut issues = if Path::new(b)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("X85"))
    {
        request.check_alternative(&bid)?
    } else {
        request.check_bid(&bid)?
    };
    if c != "-" {
        assert_eq!(issues, [], "{line}");
        let order = Document::read(&fs::read(folder.join(c))?);
        if mode != "check" {
            let done = request.award_bid(&ISSUE, &bid, award)?;
            assert_eq!(done.open, []);
            assert!(done.document.as_bytes() == order.as_bytes(), "{line}");
        }
        issues = request.check_award(&bid, &order)?;
    }
    diagnostics(&issues, expected, line);
    Ok(())
}

fn edition(root: &Path, line: &str) -> Result<()> {
    let fields: Vec<_> = line.split('\t').collect();
    let &[key, v, label, owner, item] = fields.as_slice() else {
        return Err("invalid subitem text edition".into());
    };
    let folder = root.join("sub_texts").join(key);
    let series = label.get(4..6).ok_or("invalid BVBS reference")?;
    let table = fs::read_to_string(root.join(format!("bvbs-offer/{series}.tsv")))?;
    let mut data = super::bvbs_offer::input(&table)?;
    data.subitems = super::sub_offers::values(item, v != "3.1", "full")?;
    let terms = fs::read_to_string(root.join(format!("awards/{label}.tsv")))?;
    let award = super::awards::choices(&terms, owner == "True")?;
    let original = fs::read(folder.join("request.X83"))?;
    let request = Document::read(&original);
    for mode in ["unknown", "duplicate", "overlap"] {
        let error = prepare(&request, &data, item, mode)
            .err()
            .ok_or("invalid bidder text key accepted")?;
        assert_eq!(error.code, "phase.complement");
    }
    let cases = fs::read_to_string(folder.join("cases.tsv"))?;
    assert_eq!(cases.lines().count(), if v == "3.1" { 14 } else { 15 });
    for line in cases.lines() {
        case(&folder, &request, &data, item, &award, line)?;
    }
    for mode in ["numeric", "alias"] {
        if v == "3.1" && mode == "alias" {
            continue;
        }
        let trial = prepare(&request, &data, item, mode)?;
        assert_eq!(trial.open, []);
        assert!(trial.document.as_bytes() == fs::read(folder.join("full.X84"))?);
    }
    assert!(request.as_bytes() == original);
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<()> {
    let probes = fs::read_to_string(root.join("sub_texts/probe.tsv"))?;
    let mut previous = "";
    let mut schema = None;
    for row in probes.lines() {
        let mut columns = row.split('\t');
        let x = columns.next().ok_or("missing subitem schema")?;
        let path = columns.next().ok_or("missing subitem file")?;
        if x != previous {
            schema = Some(Schema::compile(x)?);
            previous = x;
        }
        let doc = Document::read(&fs::read(path)?);
        assert_eq!(
            schema.as_ref().ok_or("missing schema")?.validate(&doc),
            [],
            "{path}"
        );
    }
    let cases = fs::read_to_string(root.join("sub_offers/cases.tsv"))?;
    assert_eq!(cases.lines().count(), 5);
    for line in cases.lines() {
        edition(root, line)?;
    }
    Ok(())
}
