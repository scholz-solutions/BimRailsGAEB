use super::{Bid, Bidder, Decimal, Document, Entry, Path, Result, groups};
use gaebboss_core::decimal::item_total;
use std::{collections::HashMap, fmt::Write, fs};

fn calculate(tender: &Document, offer: &Document) -> Result<Document> {
    let mut draft = Bid::from_tender(
        tender,
        Bidder {
            name1: "Test".into(),
            street: "Weg 1".into(),
            pcode: "01234".into(),
            city: "Ort".into(),
            ..Bidder::default()
        },
    )?;
    let mut items = HashMap::new();
    for (item, quote) in tender.items().zip(offer.items()) {
        assert_eq!(item.oz, quote.oz);
        let up = quote.unit_price().ok_or("missing UP")?;
        let qty = item.quantity().ok_or("missing Qty")?;
        assert_eq!(item_total(qty, up), quote.total());
        draft.price(item.id(), up)?;
        items.insert(item.id().to_owned(), (qty, up));
    }
    for (item, quote) in tender.markup_items().zip(offer.markup_items()) {
        assert_eq!(item.oz, quote.oz);
        let mut base = Decimal::new(0, 2);
        // MarkupItem 3 (GAEB 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3).
        for part in &item.item.markup_sub_qty {
            let reference = part
                .ref_item
                .as_ref()
                .and_then(|r| r.id_ref)
                .ok_or("missing IDRef")?;
            let (qty, up) = items[tender.str(reference)];
            let amount = item_total(part.sub_qty.unwrap_or(qty), up).ok_or("invalid base")?;
            base = base.checked_add(amount).ok_or("sum")?;
        }
        draft.markup(item.id(), base, quote.percent().ok_or("rate")?)?;
    }
    Ok(draft.finish()?)
}

pub(super) fn run(root: &Path) -> Result<()> {
    let dir = root.join("markup");
    for case in fs::read_to_string(dir.join("cases.tsv"))?.lines() {
        let key = case.split_once('\t').ok_or("case")?.0;
        let path = dir.join(key);
        let source = Document::open(&path.with_extension("X83"))?;
        let offer = Document::open(&path.with_extension("X84"))?;
        let reference = calculate(&source, &offer)?;
        let mut out = reference.declared_total().ok_or("missing sum")?.to_string();
        for (_, value) in groups(&reference) {
            let amount = value.ok_or("subtotal")?;
            write!(out, "\t{amount}")?;
        }
        out.push('\n');
        for entry in reference.entries() {
            match entry {
                Entry::Item(i) => writeln!(
                    out,
                    "{}\tUP\t{}\t-\t{}",
                    i.id(),
                    i.unit_price().ok_or("price")?,
                    i.total().ok_or("IT")?
                )?,
                Entry::Markup(i) => writeln!(
                    out,
                    "{}\tMarkup\t{}\t{}\t{}",
                    i.id(),
                    i.percent().ok_or("rate")?,
                    i.base().ok_or("base")?,
                    i.total().ok_or("IT")?
                )?,
                _ => {}
            }
        }
        fs::write(path.with_extension("terms"), out)?;
    }
    Ok(())
}
