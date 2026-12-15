use super::{Decimal, Result};
use gaebboss_core::decimal::{item_total, total_after_discount};

pub(super) fn run() -> Result<()> {
    for line in std::io::stdin().lines() {
        let row = line?;
        let [kind, base, rate, pct]: [&str; 4] = row
            .split('\t')
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "price operands")?;
        let base = Decimal::parse(base)?;
        let rate = Decimal::parse(rate)?;
        let total = match kind {
            "Item" => item_total(base, rate).ok_or("invoice item")?,
            "MarkupItem" => base.percent_of(rate).ok_or("invoice markup")?.rescale(2),
            "DiscountPcnt" => base,
            "DiscountAmt" => base.checked_sub(rate).ok_or("discount amount")?,
            _ => return Err("unexpected line type".into()),
        };
        println!(
            "{}",
            total_after_discount(total, Decimal::parse(pct)?).ok_or("percentage discount")?
        );
    }
    Ok(())
}
