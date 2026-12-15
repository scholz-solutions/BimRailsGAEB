mod amounts;
mod billing;
mod markup;
mod reconcile;
use gaebboss_core::{
    Document,
    bid::{Bid, Bidder},
    boq::{Entry, ItemKind},
    decimal::Decimal,
    version::Phase,
    write::WriteOptions,
};
use std::{
    env,
    error::Error,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn files(root: &Path, source: &str, phase: &str) -> Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(root.join("files").join(source))? {
        let entry = entry?;
        let path = entry.path();
        if path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case(phase))
            && !entry.file_name().to_string_lossy().starts_with("._")
        {
            paths.push(path);
        }
    }
    assert_eq!(
        paths.len(),
        if matches!(source, "34" | "42") { 4 } else { 1 }
    );
    paths.sort();
    Ok(paths)
}

fn export(doc: &Document, path: PathBuf, phase: Phase) -> Result<()> {
    let bytes = doc.write(&WriteOptions {
        phase,
        version: doc.version(),
        indent: None,
        prog_system: None,
        strict: false,
    })?;
    Ok(fs::write(path, bytes)?)
}

fn price(tender: &Document, offer: &Document, column: u8) -> Result<Document> {
    let mut draft = Bid::from_tender(
        tender,
        Bidder {
            name1: "Test".into(),
            street: "Weg 1".into(),
            pcode: "12345".into(),
            city: "Berlin".into(),
            ..Bidder::default()
        },
    )?;
    let mut prices = offer.items();
    for (n, item) in tender.items().enumerate() {
        let quote = prices.next().ok_or("missing item")?;
        assert_eq!(item.oz, quote.oz);
        assert!(item.total().is_none() && item.unit_price().is_none());
        let up = match (column, n) {
            (1, 0) => Decimal::parse("5000.025")?,
            // With column 0 these two rounded contributions average ±half a cent.
            (2, 0) => Decimal::parse("-5000.005")?,
            (2, 1) => Decimal::parse("500.005")?,
            (2, 2) => {
                draft.not_offered(item.id())?;
                continue;
            }
            (2, 3) => Decimal::parse("0.000")?,
            _ => quote.unit_price().ok_or("missing unit price")?,
        };
        draft.price(item.id(), up)?;
    }
    assert!(prices.next().is_none());
    let mut markups = offer.markup_items();
    for item in tender.markup_items() {
        let quote = markups.next().ok_or("missing markup")?;
        assert_eq!(item.oz, quote.oz);
        assert!(item.total().is_none());
        draft.markup(
            item.id(),
            quote.base().ok_or("missing base")?,
            quote.percent().ok_or("missing markup rate")?,
        )?;
    }
    assert!(markups.next().is_none());
    Ok(draft.finish()?)
}

fn groups(doc: &Document) -> impl Iterator<Item = (String, Option<Decimal>)> {
    doc.categories()
        .map(|c| (c.oz.dotted(), c.ctgy.totals.as_ref().and_then(|t| t.total)))
}

fn table(doc: &Document) -> Result<String> {
    let mut out = String::new();
    for entry in doc.entries() {
        let (oz, total) = match &entry {
            Entry::Item(i) if !i.counts_towards_total() => {
                assert!(i.total().is_none());
                (&i.oz, if i.not_offered() { "-" } else { "0" }.to_owned())
            }
            Entry::Item(i) => (&i.oz, i.total().ok_or("missing item total")?.to_string()),
            Entry::Markup(i) => (&i.oz, i.total().ok_or("missing markup total")?.to_string()),
            _ => continue,
        };
        writeln!(
            out,
            "item\t{}\t{}\t{}\t{total}",
            oz.parts().join("."),
            oz.item_part(),
            oz.index().unwrap_or_default()
        )?;
    }
    writeln!(out, "sum\t\t{}", doc.declared_total().ok_or("missing sum")?)?;
    for (oz, value) in groups(doc) {
        writeln!(out, "sum\t{oz}\t{}", value.ok_or("missing category sum")?)?;
    }
    Ok(out)
}

fn bids(root: &Path, out: &Path, n: u8) -> Result<()> {
    let tender = Document::open(&files(root, &n.to_string(), "X83")?[0])?;
    let offer = Document::open(&files(root, &(n + 1).to_string(), "X84")?[0])?;
    assert_eq!(tender.phase(), Some(Phase::X83));
    assert_eq!(offer.phase(), Some(Phase::X84));
    assert!(tender.declared_total().is_none() && groups(&tender).all(|(_, v)| v.is_none()));
    let first = price(&tender, &offer, 0)?;
    assert_eq!(first.declared_total(), offer.declared_total());
    assert!(groups(&first).eq(groups(&offer)));
    fs::write(out.join(format!("{n}-0.tsv")), table(&first)?)?;
    if n != 91 {
        export(&first, out.join(format!("{n}-0.X84")), Phase::X84)?;
        for column in 1..=2 {
            let other = price(&tender, &offer, column)?;
            fs::write(out.join(format!("{n}-{column}.tsv")), table(&other)?)?;
            export(&other, out.join(format!("{n}-{column}.X84")), Phase::X84)?;
        }
    }
    Ok(())
}

fn order(doc: &Document) -> Result<(String, Decimal)> {
    let totals = doc.computed_totals();
    if let Some(declared) = totals.declared {
        assert_eq!(totals.boq, Some(declared));
    }
    let mut out = String::new();
    for item in doc.items() {
        let value = match item.kind() {
            ItemKind::NotApplicable => {
                assert!(item.computed_total().is_none() && !item.counts_towards_total());
                Decimal::new(0, 2)
            }
            _ => item.computed_total().ok_or("missing line amount")?,
        };
        assert_eq!(item.total(), Some(value), "{}", item.id());
        writeln!(out, "{}\t{value}", item.id())?;
    }
    Ok((out, totals.boq.ok_or("missing net total")?))
}

fn main() -> Result<()> {
    let root = PathBuf::from(env::args_os().nth(1).ok_or("missing corpus path")?);
    if env::args_os().nth(2).is_some_and(|mode| mode == "amounts") {
        return amounts::run();
    }
    if env::args_os().nth(2).is_some_and(|mode| mode == "billing") {
        return billing::run(&root);
    }
    if env::args_os().nth(2).is_some_and(|mode| mode == "markup") {
        return markup::run(&root);
    }
    let out = root.join("ava");
    fs::create_dir_all(&out)?;
    let one = Decimal::new(1, 0);
    fs::write(
        out.join("confirmation.tsv"),
        format!("{one}\t{one}\t{}", one.percent_of(one).ok_or("markup")?),
    )?;
    reconcile::run(&root, &out)?;
    for n in [91, 71, 52] {
        bids(&root, &out, n)?;
    }
    let mut net = String::new();
    for source in [
        "34",
        "42",
        "49",
        "58",
        "68",
        "77",
        "88",
        "dangl-avacloud",
        "sortsys",
    ] {
        for path in files(&root, source, "X86")? {
            let doc = Document::open(&path)?;
            assert_eq!(doc.phase(), Some(Phase::X86));
            let name = if matches!(source, "34" | "42") {
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .ok_or("missing filename")?;
                let (_, id) = stem.rsplit_once('-').ok_or("missing file number")?;
                format!("{source}-{id}")
            } else {
                source.to_owned()
            };
            let (items, sum) = order(&doc)?;
            fs::write(out.join(format!("{name}.tsv")), items)?;
            writeln!(net, "{name}.tsv\t{sum}")?;
            if matches!(source, "58" | "77" | "dangl-avacloud") {
                export(&doc, out.join(format!("{name}.X83")), Phase::X83)?;
            }
        }
    }
    fs::write(out.join("net.tsv"), net)?;
    Ok(())
}
