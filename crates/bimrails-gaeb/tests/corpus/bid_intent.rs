use super::preparation::reference;
use bimrails_gaeb::{BidData, Decimal, Document, IssueData, Schema, bid_subtotal};
use std::{
    collections::{HashMap, hash_map::Entry},
    error::Error,
    fs,
    path::Path,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const ITEM: &str = "position_1_0";
const ISSUE: IssueData<'_> = IssueData {
    date: "2026-11-17",
    program: "AVA Prüfung & Partner 1.2",
    boq_id: None,
};

fn rejected(request: &Document, data: &BidData, code: &str) {
    let error = request.prepare_bid(&ISSUE, data).err();
    assert_eq!(error.map(|d| d.code), Some(code), "{data:?}");
}

fn conflicts(request: &Document, root: &Path, xsd: &str) -> Result<()> {
    let declined = |id: &str| BidData {
        not_offered: [id.to_owned()].into(),
        ..BidData::default()
    };
    if request.profile().ok_or("missing profile")?.version == "3.1" {
        rejected(request, &declined(ITEM), "phase.input");
        return Ok(());
    }
    rejected(request, &declined("unknown"), "phase.id");
    let zero = Decimal::parse("0.000").ok_or("invalid zero")?;
    for field in ["prices", "components", "quantities", "discounts", "markups"] {
        let mut data = declined(ITEM);
        match field {
            "prices" => {
                data.prices.insert(ITEM.into(), zero.clone());
            }
            "components" => {
                data.components
                    .insert(ITEM.into(), vec![Some(zero.clone())]);
            }
            "quantities" => {
                data.quantities.insert(ITEM.into(), zero.clone());
            }
            "discounts" => {
                data.discounts.insert(ITEM.into(), zero.clone());
            }
            _ => {
                data.markups.insert(ITEM.into(), zero.clone());
            }
        }
        rejected(request, &data, "phase.input");
    }
    let key = Path::new(xsd)
        .parent()
        .and_then(Path::file_name)
        .ok_or("missing schema archive")?;
    let marked = root
        .join("markup")
        .join(format!("{}-marked.X83", key.to_string_lossy()));
    let raw = fs::read_to_string(marked)?;
    let tree = roxmltree::Document::parse(&raw)?;
    let id = tree
        .descendants()
        .find(|n| n.has_tag_name("MarkupItem"))
        .and_then(|n| n.attribute("ID"))
        .ok_or("missing MarkupItem")?;
    rejected(
        &Document::read(raw.as_bytes()),
        &declined(id),
        "phase.input",
    );
    Ok(())
}

fn compare(request: &Document, bid: &Document, declined: bool) -> Result<()> {
    let table = request.compare_bids(&[bid])?;
    assert_eq!(table.len(), 11);
    let row = &table[0];
    assert_eq!(row.number.item, "1");
    let first = &row.offers[0];
    assert_eq!(first.not_offered, declined);
    assert_eq!(
        first.unit_price.as_ref().map(Decimal::lexical),
        (!declined).then_some("0.000")
    );
    assert_eq!(first.contribution, (!declined).then_some("0.00".parse()?));
    for categories in [&[][..], row.number.categories.as_slice()] {
        assert_eq!(
            bid_subtotal(&table, 0, categories),
            Some("35488.51".parse()?)
        );
    }
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<()> {
    let table = fs::read_to_string(root.join("preparation/data.tsv"))?;
    let cases = fs::read_to_string(root.join("bid_intent/cases.tsv"))?;
    assert_eq!(cases.lines().count(), 20);
    let mut schemas = HashMap::new();
    for line in cases.lines() {
        let [xsd, path, reply, mode, site]: [&str; 5] = line
            .split('\t')
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "invalid X84 intent case")?;
        let schema = match schemas.entry(xsd) {
            Entry::Occupied(hit) => hit.into_mut(),
            Entry::Vacant(slot) => slot.insert(Schema::compile(xsd)?),
        };
        let original = fs::read(path)?;
        let request = Document::read(&original);
        let raw = fs::read(reply)?;
        let bid = Document::read(&raw);
        assert_eq!(schema.validate(&bid), [], "{reply}");
        for (prefix, issues) in [
            ("item", bid.check_rules()?),
            ("bid", request.check_bid(&bid)?),
        ] {
            let expected = (site != "-").then(|| format!("{prefix}.{site}"));
            let actual = issues
                .iter()
                .map(|d| format!("{}@{}:{}", d.code, d.line, d.column));
            assert!(actual.eq(expected), "{reply}: {issues:?}");
        }
        if mode == "missing" {
            conflicts(&request, root, xsd)?;
        } else if matches!(mode, "zero" | "declined") {
            compare(&request, &bid, mode == "declined")?;
            let mut data = reference(&table)?;
            if mode == "zero" {
                data.prices
                    .insert(ITEM.into(), Decimal::parse("0.000").ok_or("invalid zero")?);
            } else {
                data.prices.remove(ITEM);
                data.not_offered.insert(ITEM.into());
            }
            let result = request.prepare_bid(&ISSUE, &data)?;
            assert_eq!(result.open, [], "{reply}");
            assert!(result.document.as_bytes() == raw, "{reply}");
        }
        assert!(request.as_bytes() == original);
    }
    Ok(())
}
