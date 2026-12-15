use bimrails_gaeb::{Document, Schema};
use std::{
    collections::{HashMap, hash_map::Entry},
    error::Error,
    fs,
    path::Path,
};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let dir = root.join("bid_headers");
    let probes = fs::read_to_string(dir.join("probe.tsv"))?;
    let mut schemas = HashMap::new();
    assert_eq!(probes.lines().count(), 87);
    for line in probes.lines() {
        let [xsd, path, _, _, _, _]: [&str; 6] = line
            .split('\t')
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "invalid header probe")?;
        let schema = match schemas.entry(xsd) {
            Entry::Occupied(hit) => hit.into_mut(),
            Entry::Vacant(slot) => slot.insert(Schema::compile(xsd)?),
        };
        let doc = Document::read(&fs::read(path)?);
        assert_eq!(schema.validate(&doc), [], "{path}");
    }
    let cases = fs::read_to_string(dir.join("cases.tsv"))?;
    assert_eq!(cases.lines().count(), 46);
    for line in cases.lines() {
        let [source, reply, phase, expected]: [&str; 4] = line
            .split('\t')
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "invalid header pair")?;
        let request = Document::read(&fs::read(source)?);
        let bid = Document::read(&fs::read(reply)?);
        let issues = match phase {
            "84" => request.check_bid(&bid)?,
            "85" => request.check_alternative(&bid)?,
            _ => return Err("unexpected bid phase".into()),
        };
        let actual = issues
            .iter()
            .map(|d| format!("{}@{}:{}", d.code, d.line, d.column));
        assert!(
            actual.eq((expected != "-").then_some(expected)),
            "{reply}: {issues:?}"
        );
        if phase == "84"
            && let Some(issue) = issues.first()
        {
            assert_eq!(
                request.compare_bids(&[&bid]).err().map(|d| d.code),
                Some(issue.code)
            );
            assert_eq!(
                request.bid_totals(&bid).err().map(|d| d.code),
                Some(issue.code)
            );
        }
    }
    Ok(())
}
