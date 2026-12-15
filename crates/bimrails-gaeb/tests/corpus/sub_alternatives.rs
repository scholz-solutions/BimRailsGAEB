use bimrails_gaeb::{AlternativeData, Document, IssueData, Schema};
use std::{collections::HashMap, error::Error, fs, path::Path};

const REFERENCE: &str = "Hauptangebot Bären & Söhne <02>";

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let issue = IssueData {
        date: "2026-11-17",
        program: "AVA Prüfung & Partner 1.2",
        boq_id: None,
    };
    let folder = root.join("sub_offers");
    let cases = fs::read_to_string(folder.join("cases.tsv"))?;
    let probes = fs::read_to_string(root.join("sub_alternatives/probe.tsv"))?;
    let mut schemas = HashMap::new();
    for row in probes.lines() {
        let fields: Vec<_> = row.split('\t').collect();
        let &[xsd, path, version, "85", "Award", _] = fields.as_slice() else {
            return Err("invalid subitem X85 row".into());
        };
        let (key, mode) = Path::new(path)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .and_then(|stem| stem.split_once('-'))
            .ok_or("invalid X85 path")?;
        let source = fs::read(folder.join(key).join("request.X83"))?;
        let request = Document::read(&source);
        let data = inputs(root, &cases, key, version, mode)?;
        let result = request.prepare_alternative(&issue, &data)?;
        assert_eq!(result.open, [], "{path}");
        assert!(request.as_bytes() == source);
        let reply = result.document;
        assert!(reply.as_bytes() == fs::read(path)?, "{path}");
        if let std::collections::hash_map::Entry::Vacant(slot) = schemas.entry(xsd) {
            slot.insert(Schema::compile(xsd)?);
        }
        assert_eq!(schemas[xsd].validate(&reply), [], "{path}");
        assert_eq!(request.check_alternative(&reply)?, [], "{path}");
        if mode == "difference" {
            assert_eq!(request.check_difference_bid(&reply, REFERENCE)?, []);
        }
    }
    Ok(())
}

fn inputs(
    root: &Path,
    cases: &str,
    key: &str,
    version: &str,
    mode: &str,
) -> Result<AlternativeData, Box<dyn Error>> {
    let row = cases
        .lines()
        .find(|line| line.split('\t').next() == Some(key))
        .ok_or("missing subitem X83")?;
    let fields: Vec<_> = row.split('\t').collect();
    let &[_, v, label, _, item] = fields.as_slice() else {
        return Err("invalid subitem X83 row".into());
    };
    assert_eq!(version, v);
    let series = label.get(4..6).ok_or("invalid BVBS reference")?;
    let table = fs::read_to_string(root.join(format!("bvbs-offer/{series}.tsv")))?;
    let mut data = AlternativeData {
        permitted: true,
        bid: super::bvbs_offer::input(&table)?,
        ..AlternativeData::default()
    };
    data.bid.subitems = super::sub_offers::values(item, v != "3.1", "full")?;
    if mode != "Identical" {
        data.statuses.insert(item.into(), "Modified".into());
    }
    if mode == "difference" {
        data.reference_name = Some(REFERENCE.into());
        data.bid.prices.retain(|id, _| id == item);
        data.bid.markups.clear();
        data.bid.complements.clear();
        data.bid.vat = None;
    }
    Ok(data)
}
