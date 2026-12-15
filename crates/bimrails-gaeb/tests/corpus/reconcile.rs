use bimrails_gaeb::{Document, Schema};
use std::{error::Error, fs, path::Path};

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let pairs = fs::read_to_string(root.join("reconcile.tsv"))?;
    for line in fs::read_to_string(root.join("reconcile/probe.tsv"))?.lines() {
        let [xsd, source, ..] = line.split('\t').collect::<Vec<_>>()[..] else {
            return Err("invalid reconciliation case".into());
        };
        let doc = Document::read(&fs::read(source)?);
        assert!(
            Schema::compile(xsd)?.validate(&doc).is_empty() && doc.check_rules()?.is_empty(),
            "{source}"
        );
    }
    assert_eq!(pairs.lines().count(), 430);
    let mut rejected = 0;
    for pair in pairs.lines() {
        let fields: Vec<_> = pair.split('\t').collect();
        let &[source, target, table] = fields.as_slice() else {
            return Err("invalid reconciliation pair".into());
        };
        let left = Document::read(&fs::read(source)?);
        let right = Document::read(&fs::read(target)?);
        let result = left.reconcile_items(&right);
        if ["bill.reference", "bill.ambiguous"].contains(&table) {
            let error = result.err().ok_or("accepted invalid bill reference")?;
            assert_eq!(error.code, table, "{pair}");
            assert!(error.line > 0 && error.column > 0);
            rejected += 1;
            continue;
        }
        let rows = result?;
        let expected = fs::read_to_string(table)?;
        assert_ne!(rows.len(), 0);
        assert_eq!(rows.len(), expected.lines().count());
        for (row, line) in rows.iter().zip(expected.lines()) {
            let fields: Vec<_> = line.split('\t').collect();
            let &[path, part, index, a, b, difference] = fields.as_slice() else {
                return Err("invalid reconciliation row".into());
            };
            assert_eq!(row.number.categories.join("."), path);
            assert_eq!(row.number.item, part);
            assert_eq!(
                row.number.index.as_deref(),
                (!index.is_empty()).then_some(index)
            );
            for (actual, value) in [
                (&row.left, a),
                (&row.right, b),
                (&row.difference, difference),
            ] {
                let amount = if value == "-" {
                    None
                } else {
                    Some(value.parse()?)
                };
                assert_eq!(actual, &amount, "{line}");
            }
        }
    }
    assert_eq!(rejected, 64);
    Ok(())
}
