use bimrails_gaeb::{
    AlternativeData, BidData, Decimal, Derivation, Diagnostic, Document, Indicator, IssueData,
    Schema,
};
use std::{
    collections::{HashMap, hash_map::Entry},
    error::Error,
    fs,
    path::Path,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const ITEM: &str = "position_1_0";

fn issue(
    source: &Document,
    phase: &str,
    kind: &str,
    bid: BidData,
) -> std::result::Result<Derivation, Diagnostic> {
    let issue = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        ..IssueData::default()
    };
    if phase == "84" {
        return source.prepare_bid(&issue, &bid);
    }
    let mut offer = AlternativeData {
        permitted: true,
        bid,
        ..AlternativeData::default()
    };
    if kind == "modified" {
        offer.statuses.insert(ITEM.into(), "Modified".into());
    }
    source.prepare_alternative(&issue, &offer)
}

fn supplied(mut bid: BidData, kind: &str) -> Result<BidData> {
    let mut gwp = Indicator {
        value: Decimal::parse("4.765"),
        source: Some("https://example.org/a?x=1&y=2".into()),
        comment: Some("CO₂ & Transport".into()),
        ..Indicator::default()
    };
    gwp.stages
        .insert("A4".into(), Decimal::parse("1.53").ok_or("A4")?);
    let mut ap = Indicator {
        value: Decimal::parse("0.000"),
        unit: (kind != "unit").then(|| "mol H+-Äq.".into()),
        conversion_factor: Decimal::parse("3"),
        ..Indicator::default()
    };
    ap.stages.insert(
        "A1-A3".into(),
        Decimal::parse("3.76000000000001").ok_or("A1-A3")?,
    );
    bid.sustainability
        .insert((ITEM.into(), "GWP-total".into()), gwp);
    bid.sustainability.insert((ITEM.into(), "AP".into()), ap);
    Ok(bid)
}

fn invalid(source: &Document, bid: &BidData) -> Result<()> {
    for name in ["value", "factor", "stage"] {
        let mut data = bid.clone();
        let mut indicator = Indicator::default();
        match name {
            "value" => indicator.value = Decimal::parse("-0.1"),
            "factor" => indicator.conversion_factor = Decimal::parse("0"),
            _ => {
                indicator
                    .stages
                    .insert("A5".into(), Decimal::parse("0").ok_or("A5")?);
            }
        }
        data.sustainability
            .insert((ITEM.into(), "GWP-total".into()), indicator);
        for phase in ["84", "85"] {
            assert!(
                issue(source, phase, name, data.clone())
                    .is_err_and(|e| e.code == "phase.sustainability")
            );
        }
    }
    Ok(())
}

fn pair(
    source: &Document,
    reply: &Document,
    bid: &BidData,
    phase: &str,
    kind: &str,
    site: &str,
) -> Result<()> {
    let issues = if phase == "84" {
        source.check_bid(reply)?
    } else {
        source.check_alternative(reply)?
    };
    if site != "-" {
        let [one] = issues.as_slice() else {
            return Err("expected one indicator mismatch".into());
        };
        assert_eq!(one.code, "bid.sustainability");
        assert_eq!(format!("{}:{}", one.line, one.column), site);
        return Ok(());
    }
    assert_eq!(issues, []);
    let count = match (kind, phase) {
        ("unit", "84") => 1,
        ("empty", "84") => 5,
        ("empty", _) => 4,
        _ => 0,
    };
    let data = if kind == "empty" {
        bid.clone()
    } else {
        supplied(bid.clone(), kind)?
    };
    let result = issue(source, phase, kind, data)?;
    assert_eq!(result.open.len(), count);
    assert!(result.open.iter().all(|d| d.code == "phase.sustainability"));
    assert_eq!(result.document.as_bytes(), reply.as_bytes());
    Ok(())
}

fn rules(out: &Path) -> Result<()> {
    let rows = fs::read_to_string(out.join("rules.tsv"))?;
    assert_eq!(rows.lines().count(), 21);
    let mut schemas = HashMap::new();
    for row in rows.lines() {
        let [xsd, path, _, _, _, _, expected]: [&str; 7] = row
            .split('\t')
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "sustainability rules")?;
        let schema = match schemas.entry(xsd) {
            Entry::Occupied(hit) => hit.into_mut(),
            Entry::Vacant(slot) => slot.insert(Schema::compile(xsd)?),
        };
        let doc = Document::read(&fs::read(path)?);
        assert_eq!(schema.validate(&doc), [], "{path}");
        let got: Vec<_> = doc
            .check_rules()?
            .into_iter()
            .map(|d| format!("{}@{}:{}", d.code, d.line, d.column))
            .collect();
        assert_eq!(got.join(","), expected.trim_matches('-'), "{path}");
    }
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<()> {
    let out = root.join("sustainability");
    rules(&out)?;
    let raw = fs::read(out.join("request.X83"))?;
    let request = Document::read(&raw);
    let bid =
        super::preparation::reference(&fs::read_to_string(root.join("preparation/data.tsv"))?)?;
    invalid(&request, &bid)?;
    let rows = fs::read_to_string(out.join("probe.tsv"))?;
    let mut schemas = HashMap::new();
    assert_eq!(rows.lines().count(), 12);
    for row in rows.lines() {
        let [xsd, path, _, phase, _, kind, site]: [&str; 7] = row
            .split('\t')
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "sustainability manifest")?;
        let schema = match schemas.entry(xsd) {
            Entry::Occupied(hit) => hit.into_mut(),
            Entry::Vacant(slot) => slot.insert(Schema::compile(xsd)?),
        };
        let doc = Document::read(&fs::read(path)?);
        assert_eq!(
            schema.validate(&doc).is_empty(),
            (phase, kind) != ("84", "unit"),
            "{path}"
        );
        if phase != "83" {
            pair(&request, &doc, &bid, phase, kind, site)?;
        }
    }
    assert_eq!(request.as_bytes(), raw);
    Ok(())
}
