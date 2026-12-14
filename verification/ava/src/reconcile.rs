use super::{Document, Phase, Result, export, files, order};
use gaebboss_core::{
    boq::ItemRef,
    decimal::{Decimal, item_total},
};
use std::{collections::HashMap, fmt::Write, fs, path::Path};

fn variant(path: &Path, target: &Path) -> Result<()> {
    let mut doc = Document::open(path)?;
    let ids: Vec<_> = (0..doc.items().count())
        .map(|i| doc.intern(&format!("other_{i}")))
        .collect();
    let number = doc.intern("12");
    let boq = doc
        .gaeb
        .award
        .as_mut()
        .and_then(|a| a.boq.as_mut())
        .ok_or("bill")?;
    let section = &mut boq.boq_body.as_mut().ok_or("body")?.boq_ctgy[0];
    let list = section
        .boq_body
        .as_mut()
        .and_then(|b| b.itemlist.as_mut())
        .ok_or("list")?;
    for (item, id) in list.item.iter_mut().zip(ids) {
        item.id = Some(id);
    }
    let first = &mut list.item[0];
    let price = Decimal::parse("72.718")?;
    first.up = Some(price);
    let amount = item_total(first.qty.ok_or("quantity")?, price).ok_or("amount")?;
    let delta = amount
        .checked_sub(first.it.take().ok_or("original amount")?)
        .ok_or("difference")?;
    for totals in [
        boq.boq_info.as_mut().and_then(|i| i.totals.as_mut()),
        section.totals.as_mut(),
    ] {
        let total = totals.ok_or("missing totals")?;
        total.total = Some(
            total
                .total
                .and_then(|s| s.checked_add(delta))
                .ok_or("adjusted total")?,
        );
    }
    list.item[1].rno_part = Some(number);
    list.item[1..].rotate_left(1);
    export(&doc, target.to_owned(), Phase::X86)
}

fn value(amount: Option<Decimal>) -> String {
    amount.map_or_else(|| "-".into(), |v| v.to_string())
}

// Use XML parts. Oz::dotted() pads numbers to the mask's print width.
fn number(item: &ItemRef<'_>) -> Result<String> {
    let mut levels = Vec::new();
    for parent in &item.path {
        levels.push(item.doc.str(parent.rno_part.ok_or("category OZ")?));
    }
    let part = item.doc.str(item.item.rno_part.ok_or("position OZ")?);
    let index = item
        .item
        .rno_index
        .map(|v| item.doc.str(v))
        .unwrap_or_default();
    Ok(format!("{}\t{part}\t{index}", levels.join(".")))
}

fn row(out: &mut String, key: &str, left: Option<Decimal>, right: Option<Decimal>) -> Result<()> {
    let delta = match (left, right) {
        (Some(l), Some(r)) => Some(r.checked_sub(l).ok_or("difference")?),
        _ => None,
    };
    writeln!(
        out,
        "{key}\t{}\t{}\t{}",
        value(left),
        value(right),
        value(delta)
    )?;
    Ok(())
}

fn table(left: &Path, right: &Path) -> Result<String> {
    let a = Document::open(left)?;
    let b = Document::open(right)?;
    let mut unmatched = HashMap::new();
    for item in b.items() {
        let value = item.computed_total().ok_or("missing position total")?;
        assert!(unmatched.insert(number(&item)?, value).is_none());
    }
    let mut out = String::new();
    for item in a.items() {
        let value = item.computed_total().ok_or("missing position total")?;
        let key = number(&item)?;
        row(&mut out, &key, Some(value), unmatched.remove(&key))?;
    }
    for item in b.items() {
        let key = number(&item)?;
        if let Some(value) = unmatched.remove(&key) {
            row(&mut out, &key, None, Some(value))?;
        }
    }
    Ok(out)
}

pub(super) fn run(root: &Path, out: &Path) -> Result<()> {
    let costs = &files(root, "sortsys", "X52")?[0];
    let bill = &files(root, "sortsys", "X86")?[0];
    assert_eq!(
        order(&Document::open(costs)?)?,
        order(&Document::open(bill)?)?
    );
    let changed = out.join("reconcile.X86");
    variant(bill, &changed)?;
    for (name, left, right) in [
        ("00", costs, bill),
        ("01", costs, &changed),
        ("10", &changed, costs),
        ("11", &changed, &changed),
    ] {
        fs::write(
            out.join(format!("reconcile-{name}.tsv")),
            table(left, right)?,
        )?;
    }
    Ok(())
}
