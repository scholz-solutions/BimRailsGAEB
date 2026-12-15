use bimrails_gaeb::{BidData, Bidder, Decimal, Document, IssueData, Schema};
use std::{error::Error, fs, path::Path};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn reference(table: &str, kind: &str) -> Result<BidData> {
    let mut rows = table.lines();
    let address: Vec<_> = rows.next().ok_or("missing address")?.split('\t').collect();
    let &[name, street, postal_code, city] = address.as_slice() else {
        return Err("invalid bidder address".into());
    };
    let mut data = BidData {
        bidder: Some(Bidder {
            name: name.into(),
            street: street.into(),
            postal_code: postal_code.into(),
            city: city.into(),
        }),
        ..BidData::default()
    };
    for row in rows {
        let columns: Vec<_> = row.split('\t').collect();
        let &[key, up, qty, _, ref parts @ ..] = columns.as_slice() else {
            return Err("invalid item".into());
        };
        data.prices
            .insert(key.into(), Decimal::parse(up).ok_or("invalid UP")?);
        if !qty.is_empty() {
            data.quantities
                .insert(key.into(), Decimal::parse(qty).ok_or("invalid Qty")?);
        }
        if kind != "missing" {
            data.components.insert(
                key.into(),
                parts.iter().map(|s| Decimal::parse(s)).collect(),
            );
        }
    }
    assert_eq!(data.prices.len(), 5);
    Ok(data)
}

fn check_header(path: &Path, schema: &Schema, tag: &str) -> Result<()> {
    let raw = fs::read_to_string(path)?;
    let doc = Document::read(raw.as_bytes());
    assert_eq!(schema.validate(&doc).is_empty(), tag == "count");
    let errors = doc.check_rules()?;
    let [error] = errors.as_slice() else {
        return Err(format!("expected BoQInfo violation at {}", path.display()).into());
    };
    assert_eq!(error.code, "boq.components");
    let line = raw
        .lines()
        .position(|line| line.contains("<BoQInfo"))
        .ok_or("missing BoQInfo")?;
    assert_eq!(error.line, line + 1);
    assert!(error.column > 0);
    Ok(())
}

fn numbers(bid: &Document, table: &str) {
    let rows: Vec<_> = table
        .lines()
        .skip(1)
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .collect();
    for (column, name) in [
        "", "UP", "Qty", "", "UPComp1", "UPComp2", "UPComp3", "UPComp4", "UPComp5", "UPComp6",
    ]
    .iter()
    .enumerate()
    .filter(|(_, name)| !name.is_empty())
    {
        let expected = rows
            .iter()
            .filter_map(|row| row.get(column).copied())
            .filter(|s| !s.is_empty());
        let actual = bid
            .decimals()
            .iter()
            .filter(|v| v.name == *name)
            .map(|v| v.number.lexical());
        assert!(actual.eq(expected), "{name}");
    }
}

fn prepare(
    request: &Document,
    schema: &Schema,
    stem: &Path,
    kind: &str,
    valid: bool,
) -> Result<()> {
    let issue = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        ..IssueData::default()
    };
    let table = fs::read_to_string(stem.with_extension("tsv"))?;
    let input = reference(&table, kind)?;
    let result = request.prepare_bid(&issue, &input);
    let version = request.profile().ok_or("missing profile")?.version;
    if kind == "extra" || kind == "mismatch" && version != "3.1" {
        assert_eq!(
            result.err().ok_or("unexpected acceptance")?.code,
            "phase.components"
        );
        return Ok(());
    }
    let result = result?;
    let bid = result.document;
    assert_eq!(bid.diagnostics(), []);
    let (count, phase, pair) = match kind {
        "quantity" => (1, "phase.quantity", "bid.quantity-missing"),
        "missing" => (5, "phase.components", "bid.components"),
        "empty" => (1, "phase.components", "bid.components"),
        _ => (0, "", ""),
    };
    assert!(
        result
            .open
            .iter()
            .map(|d| d.code)
            .eq(std::iter::repeat_n(phase, count))
    );
    assert!(
        request
            .check_bid(&bid)?
            .iter()
            .map(|d| d.code)
            .eq(std::iter::repeat_n(pair, count))
    );
    numbers(&bid, &table);
    assert!(bid.as_bytes() == fs::read(stem.with_extension("X84"))?);
    assert_eq!(schema.validate(&bid).is_empty(), valid);
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<()> {
    let out = root.join("components");
    let cases = fs::read_to_string(out.join("cases.tsv"))?;
    assert_eq!(cases.lines().count(), 7);
    for line in cases.lines() {
        let columns: Vec<_> = line.split('\t').collect();
        let &[
            source,
            target,
            path,
            control,
            version,
            quantity,
            empty,
            missing,
        ] = columns.as_slice()
        else {
            return Err("invalid component case".into());
        };
        let raw = fs::read(path)?;
        let request = Document::read(&raw);
        let profile = request.profile().ok_or("missing X83 profile")?;
        assert_eq!((profile.version, profile.phase), (version, "83"));
        let from = Schema::compile(source)?;
        assert_eq!(from.validate(&request), []);
        assert_eq!(request.check_rules()?, []);
        let stem = Path::new(path)
            .file_stem()
            .ok_or("missing filename")?
            .to_string_lossy();
        for tag in ["count", "absent"] {
            check_header(&out.join(format!("{stem}-{tag}.X83")), &from, tag)?;
        }
        let schema = Schema::compile(target)?;
        let answer = Document::read(&fs::read(control)?);
        assert_eq!(schema.validate(&answer), []);
        assert_eq!(request.check_bid(&answer)?, []);
        for (kind, valid) in [
            ("full", "True"),
            ("zero", "True"),
            ("quantity", quantity),
            ("missing", missing),
            ("empty", empty),
            ("mismatch", "True"),
            ("extra", "False"),
        ] {
            let base = out.join(format!("{stem}-{kind}"));
            prepare(&request, &schema, &base, kind, valid == "True")?;
        }
        assert!(request.as_bytes() == raw);
    }
    Ok(())
}
