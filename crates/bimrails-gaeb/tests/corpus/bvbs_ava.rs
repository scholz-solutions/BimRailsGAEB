use bigdecimal::BigDecimal;
use bimrails_gaeb::{Decimal, Document, ItemAmount, Schema};
use std::{error::Error, fs, path::Path};

fn price(value: &str) -> Result<Decimal, &'static str> {
    Decimal::parse(value).ok_or("invalid BVBS amount")
}

fn amount<'a>(rows: &'a [ItemAmount], id: &str) -> Result<&'a BigDecimal, &'static str> {
    rows.iter()
        .find(|row| row.id == id)
        .and_then(|row| row.total.as_ref())
        .ok_or("missing BVBS amount in 1.10.20")
}

// BVBS AVA 4.6/5.7, Ausdruck 46 pp. 21, 24. Section 1.10.20 carries a 5% surcharge.
pub(super) fn section_surcharge(
    rows: &[ItemAmount],
    subtotal: &BigDecimal,
) -> Result<(), &'static str> {
    assert_eq!(subtotal, price("11520.00")?.value());
    let net = amount(rows, "CBNDKOKA")?;
    assert_eq!(&(net - subtotal), price("576.00")?.value());
    Ok(())
}

pub(super) fn check(root: &Path) -> Result<(), Box<dyn Error>> {
    let out = root.join("bvbs-ava");
    let cases = fs::read_to_string(out.join("probe.tsv"))?;
    assert_eq!(cases.lines().count(), 12);
    for line in cases.lines() {
        let parts: Vec<_> = line.split('\t').collect();
        let &[xsd, target, version, "86", source, mode] = parts.as_slice() else {
            return Err("invalid BVBS AVA case".into());
        };
        let raw = fs::read(target)?;
        let doc = Document::read(&raw);
        let profile = doc.profile().ok_or("missing profile")?;
        assert_eq!((profile.version, profile.phase), (version, "86"));
        assert_eq!(doc.diagnostics(), []);
        let errors = Schema::compile(xsd)?.validate(&doc);
        if mode == "duplicate" {
            assert_ne!(errors, []);
            assert!(
                doc.contract_amounts()
                    .is_err_and(|e| e.code == "gaeb.duplicate")
            );
            continue;
        }
        assert_eq!(errors, []);
        if mode == "export" {
            let original = fs::read(source)?;
            assert!(Document::read(&original).to_bytes().as_ref() == raw);
            assert_eq!(doc.check_rules()?, []);
        }
        prices(&doc, Path::new(target), mode)?;
    }
    Ok(())
}

fn prices(doc: &Document, target: &Path, mode: &str) -> Result<(), Box<dyn Error>> {
    let expected = fs::read_to_string(target.with_extension("tsv"))?;
    let amounts = doc.contract_amounts()?;
    assert_eq!(amounts.len(), expected.lines().count());
    for (row, value) in amounts.iter().zip(expected.lines()) {
        let (id, amount) = value.split_once('\t').ok_or("invalid BVBS value")?;
        assert_eq!(row.id, id);
        assert_eq!(row.total.as_ref(), Some(price(amount)?.value()), "{id}");
    }
    let totals = doc.bill_totals()?;
    let [total] = totals.as_slice() else {
        return Err("expected one bill".into());
    };
    let (net, gross) = match mode {
        "export" => {
            let subtotal = ["CBNDLFJI", "CBNDLLEA", "CBNDLPPI", "CBNDMEEI"]
                .into_iter()
                .map(|id| amount(&amounts, id))
                .sum::<Result<BigDecimal, _>>()?;
            section_surcharge(&amounts, &subtotal)?;
            ("1421003968.15", "1690994722.10")
        }
        "selected" => ("1420990550.25", "1690978754.80"),
        _ => return Err("invalid BVBS mode".into()),
    };
    assert_eq!(total.net.as_ref(), Some(price(net)?.value()));
    assert_eq!(total.gross.as_ref(), Some(price(gross)?.value()));
    Ok(())
}
