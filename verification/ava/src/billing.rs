use super::{Decimal, Document, Path, Result};
use gaebboss_core::decimal::{item_total, total_after_discount};
use std::{fmt::Write, fs};

pub(super) fn run(root: &Path) -> Result<()> {
    let contract = Document::open(&root.join("files/sortsys/sortsys.x86"))?;
    for mode in ["split", "approved"] {
        let mut sections = [Decimal::ZERO; 2];
        let mut original = [Decimal::ZERO; 2];
        let mut rows = String::new();
        for (i, item) in contract.items().enumerate() {
            if mode == "approved" && i < 2 {
                continue;
            }
            let section = usize::from(mode == "split" && i >= 5);
            let qty = match (mode, i) {
                ("split", 0) => Decimal::parse("5.000")?,
                ("split", 5) => Decimal::parse("0.000")?,
                ("split", 10) => Decimal::parse("1.250")?,
                _ => item.quantity().ok_or("missing Qty")?,
            };
            let amount =
                item_total(qty, item.unit_price().ok_or("missing UP")?).ok_or("invalid IT")?;
            writeln!(rows, "{}\t{qty}\t{amount}", item.id())?;
            sections[section] = sections[section].checked_add(amount).ok_or("sum")?;
            original[section] = original[section]
                .checked_add(item.computed_total().ok_or("missing IT")?)
                .ok_or("sum")?;
        }
        let net = sections[0].checked_add(sections[1]).ok_or("net")?;
        let tax = net
            .percent_of(Decimal::new(19, 0))
            .ok_or("rate")?
            .rescale(2);
        let gross = net.checked_add(tax).ok_or("gross")?;
        let totals = [
            net,
            gross,
            sections[0],
            sections[1],
            original[0],
            original[1],
        ]
        .map(|d| d.to_string())
        .join("\t");
        fs::write(
            root.join(format!("billing/{mode}.tsv")),
            format!("{totals}\n{rows}"),
        )?;
    }
    Ok(())
}

pub(super) fn amounts() -> Result<()> {
    for line in std::io::stdin().lines() {
        let row = line?;
        let [kind, base, rate, pct]: [&str; 4] = row
            .split('\t')
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "invoice operands")?;
        let base = Decimal::parse(base)?;
        let rate = Decimal::parse(rate)?;
        let total = match kind {
            "Item" => item_total(base, rate).ok_or("invoice item")?,
            "MarkupItem" => base.percent_of(rate).ok_or("invoice markup")?.rescale(2),
            _ => return Err("unexpected line type".into()),
        };
        println!(
            "{}",
            total_after_discount(total, Decimal::parse(pct)?).ok_or("invoice discount")?
        );
    }
    Ok(())
}
