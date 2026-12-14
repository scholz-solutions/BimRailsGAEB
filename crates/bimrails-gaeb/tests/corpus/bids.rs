use bimrails_gaeb::{BidRow, Document, bid_subtotal};
use std::{error::Error, fs, path::Path};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let pairs = fs::read_to_string(root.join("pairs.tsv"))?;
    assert_ne!(pairs, "");
    for (index, line) in pairs.lines().enumerate() {
        let fields: Vec<_> = line.split('\t').collect();
        let &[source, reply, second, expected] = fields.as_slice() else {
            return Err("invalid pair row".into());
        };
        let request = Document::read(&fs::read(source)?);
        let response = Document::read(&fs::read(reply)?);
        let issues = request.check_bid(&response)?;
        let codes = issues.iter().map(|d| d.code).collect::<Vec<_>>().join(",");
        assert_eq!(
            codes,
            if expected == "-" { "" } else { expected },
            "{reply}"
        );
        assert!(
            issues
                .iter()
                .all(|d| d.line > 0 && d.column > 0 && d.message.contains('§'))
        );
        if issues.is_empty() {
            let other = Document::read(&fs::read(second)?);
            let rows = request.compare_bids(&[&response, &other])?;
            for column in 0..2 {
                table(
                    &rows,
                    &fs::read_to_string(root.join(format!("bid-{index}-{column}.tsv")))?,
                    column,
                )?;
            }
        } else {
            assert!(request.compare_bids(&[&response]).is_err());
        }
    }
    Ok(())
}

pub(super) fn table(rows: &[BidRow], expected: &str, column: usize) -> Result<(), Box<dyn Error>> {
    let mut items = rows.iter();
    for line in expected.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        match *fields.as_slice() {
            ["item", path, part, index, amount] => {
                let row = items.next().ok_or("missing item")?;
                assert_eq!(row.number.categories.join("."), path);
                assert_eq!(row.number.item, part);
                assert_eq!(row.number.index.as_deref().unwrap_or_default(), index);
                assert_eq!(row.offers.len(), 2);
                assert_eq!(row.offers[column].contribution, Some(amount.parse()?));
            }
            ["sum", path, amount] => {
                let categories: Vec<_> = path
                    .split('.')
                    .filter(|p| !p.is_empty())
                    .map(str::to_owned)
                    .collect();
                assert_eq!(
                    bid_subtotal(rows, column, &categories),
                    Some(amount.parse()?)
                );
            }
            _ => return Err("invalid price reference".into()),
        }
    }
    assert!(items.next().is_none());
    Ok(())
}
