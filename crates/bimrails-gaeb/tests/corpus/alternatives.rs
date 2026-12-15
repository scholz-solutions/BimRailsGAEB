use bimrails_gaeb::{AlternativeData, Diagnostic, Document, IssueData, Schema};
use std::{
    collections::{BTreeSet, HashMap},
    error::Error,
    fs,
    path::Path,
};

fn prepare(template: &str, mode: &str, table: &str, expected: &[u8]) -> Result<(), Box<dyn Error>> {
    let raw = fs::read(template)?;
    let source = Document::read(&raw);
    let issue = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        ..IssueData::default()
    };
    let mut bid = super::preparation::reference(table)?;
    let statuses = if mode == "mixed" {
        let last = bid.prices.remove("position_1_10").ok_or("missing price")?;
        bid.prices.insert("replacement".into(), last);
        [
            ("position_1_0", "Modified"),
            ("position_1_1", "Identical"),
            ("position_1_10", "N/A"),
            ("replacement", "New"),
        ]
        .into_iter()
        .map(|(id, status)| (id.into(), status.into()))
        .collect()
    } else {
        bid.prices
            .keys()
            .map(|key| (key.clone(), "Modified".into()))
            .collect()
    };
    if mode == "draft" {
        bid.prices.remove("position_1_0");
    }
    let mut data = AlternativeData {
        bid,
        statuses,
        reference_name: None,
        permitted: mode == "full",
    };
    let result = source.prepare_alternative(&issue, &data)?;
    let mut codes: Vec<_> = result.open.iter().map(|d| d.code).collect();
    codes.sort_unstable();
    if mode == "draft" {
        assert_eq!(codes, ["phase.permission", "phase.price"]);
    } else {
        assert!(codes.is_empty(), "{codes:?}");
    }
    assert!(result.open.iter().all(|i| i.line > 0 && i.column > 0));
    assert!(result.document.as_bytes() == expected, "{template} {mode}");
    assert!(
        result.document.as_bytes()
            == source
                .prepare_alternative(&issue, &data)?
                .document
                .as_bytes()
    );
    if mode == "full" {
        if source
            .profile()
            .is_some_and(|p| matches!(p.version, "3.3" | "3.4"))
        {
            data.reference_name = Some(REFERENCE.into());
            let err = source
                .prepare_alternative(&issue, &data)
                .err()
                .ok_or("accepted difference bid")?;
            assert_eq!(err.code, "phase.transition");
            data.reference_name = None;
        }
        for (key, value, code) in [
            ("invalid", "New", "phase.id"),
            ("position_1_0", "Other", "phase.status"),
        ] {
            data.statuses = [(key.into(), value.into())].into();
            let error = source
                .prepare_alternative(&issue, &data)
                .err()
                .ok_or("accepted invalid input")?;
            assert_eq!(error.code, code);
        }
    }
    assert!(source.as_bytes() == raw);
    Ok(())
}

fn construction(
    root: &Path,
    base: &str,
    mode: &str,
    reply: &Document,
) -> Result<(), Box<dyn Error>> {
    let table = fs::read_to_string(root.join("bvbs-offer/52.tsv"))?;
    let bid = super::bvbs_offer::input(&table)?;
    let statuses = bid
        .complements
        .keys()
        .map(|(key, _)| (key.clone(), mode.into()))
        .collect();
    let data = AlternativeData {
        bid,
        statuses,
        reference_name: None,
        permitted: true,
    };
    let issue = IssueData {
        date: "2026-11-17",
        program: &format!("bimrails-gaeb {}", bimrails_gaeb::version()),
        ..IssueData::default()
    };
    let raw = fs::read(base)?;
    let request = Document::read(&raw);
    let result = request.prepare_alternative(&issue, &data)?;
    assert_eq!(result.open, []);
    assert!(request.as_bytes() == raw);
    assert!(reply.as_bytes() == result.document.as_bytes());
    super::bvbs_offer::amounts(&table, reply)
}

const REFERENCE: &str = "Hauptangebot Bären & Söhne <02>";

fn difference(
    template: &str,
    mode: &str,
    table: &str,
    expected: &[u8],
) -> Result<(), Box<dyn Error>> {
    let raw = fs::read(template)?;
    let source = Document::read(&raw);
    let issue = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        ..IssueData::default()
    };
    let mut bid = super::preparation::reference(table)?;
    let last = bid.prices.remove("position_1_10").ok_or("missing price")?;
    bid.prices.retain(|id, _| id == "position_1_0");
    bid.prices.insert("replacement".into(), last);
    let name = if mode == "difference" { REFERENCE } else { "" };
    let data = AlternativeData {
        bid,
        statuses: [
            ("position_1_10".into(), "N/A".into()),
            ("replacement".into(), "New".into()),
        ]
        .into(),
        reference_name: Some(name.into()),
        permitted: false,
    };
    let result = source.prepare_alternative(&issue, &data)?;
    let open = (mode == "reference").then_some("phase.reference");
    assert!(result.open.iter().map(|d| d.code).eq(open));
    assert!(result.document.as_bytes() == expected);
    assert!(source.as_bytes() == raw);
    Ok(())
}

fn findings(issues: &[Diagnostic], mode: &str, point: &str) {
    if matches!(
        mode,
        "full" | "mixed" | "implicit" | "Identical" | "Modified" | "difference"
    ) {
        assert!(issues.is_empty(), "{issues:?}");
        return;
    }
    let code = format!("alternative.{mode}");
    let found: BTreeSet<_> = issues
        .iter()
        .filter(|d| d.code == code)
        .map(|d| format!("{}:{}", d.line, d.column))
        .collect();
    assert_eq!(
        found,
        point.split_whitespace().map(str::to_owned).collect(),
        "{issues:?}"
    );
}

fn check_pair(base: &str, mode: &str, point: &str, reply: &Document) -> Result<(), Box<dyn Error>> {
    let original = fs::read(base)?;
    let request = Document::read(&original);
    findings(&request.check_alternative(reply)?, mode, point);
    if mode == "difference" {
        assert_eq!(request.check_difference_bid(reply, REFERENCE)?, []);
        findings(
            &request.check_difference_bid(reply, "anderes Angebot")?,
            "reference",
            point,
        );
    }
    assert!(request.as_bytes() == original);
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let cases = fs::read_to_string(root.join("alternatives/cases.tsv"))?;
    let table = fs::read_to_string(root.join("preparation/data.tsv"))?;
    let mut schemas = HashMap::new();
    assert_eq!(cases.lines().count(), 72);
    for line in cases.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let &[xsd, path, version, base, template, mode, point] = fields.as_slice() else {
            return Err("invalid X85 row".into());
        };
        if let std::collections::hash_map::Entry::Vacant(slot) = schemas.entry(xsd) {
            slot.insert(Schema::compile(xsd)?);
        }
        let raw = fs::read(path)?;
        let reply = Document::read(&raw);
        let profile = reply.profile().ok_or("missing profile")?;
        assert_eq!(
            (profile.version, profile.phase),
            (
                version,
                path.rsplit_once('.')
                    .and_then(|(_, suffix)| suffix.get(1..))
                    .ok_or("missing phase")?
            )
        );
        assert_eq!(
            schemas[xsd].validate(&reply).is_empty(),
            mode != "status",
            "{path}"
        );
        if matches!(mode, "difference" | "reference") {
            difference(template, mode, &table, &raw)?;
        }
        if matches!(mode, "Identical" | "Modified") {
            construction(root, base, mode, &reply)?;
        }
        if matches!(mode, "mixed" | "full" | "draft") {
            prepare(template, mode, &table, &raw)?;
        }
        if !matches!(mode, "input" | "draft") {
            check_pair(base, mode, point, &reply)?;
            assert!(reply.as_bytes() == raw);
        }
    }
    Ok(())
}
