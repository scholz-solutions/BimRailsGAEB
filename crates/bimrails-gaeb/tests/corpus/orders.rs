use bimrails_gaeb::Document;
use std::{error::Error, fs, path::Path};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let pairs = fs::read_to_string(root.join("orders.tsv"))?;
    assert_ne!(pairs, "");
    for line in pairs.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let &[source, reply, expected] = fields.as_slice() else {
            return Err("invalid order pair row".into());
        };
        let request = Document::read(&fs::read(source)?);
        let response = Document::read(&fs::read(reply)?);
        let result = request.check_order(&response);
        if expected == "error" {
            assert!(result.is_err(), "{line}");
            continue;
        }
        let issues = result?;
        let mut actual: Vec<_> = issues.iter().map(|d| d.code).collect();
        actual.sort_unstable();
        let mut codes: Vec<_> = expected.split(',').filter(|&code| code != "-").collect();
        codes.sort_unstable();
        assert_eq!(actual, codes, "{line}");
        assert!(
            issues.iter().all(|d| d.line > 0
                && d.column > 0
                && ["§", "tgRefItems", "tgOrderInfo"]
                    .iter()
                    .any(|source| d.message.contains(source))),
            "{line}"
        );
    }
    Ok(())
}
