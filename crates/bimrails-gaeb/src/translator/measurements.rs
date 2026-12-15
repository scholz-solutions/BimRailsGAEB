mod edits;
use super::{
    Diagnostic, Document, Node,
    award::{child, level, position_number, required, text},
    error, parse,
};
use crate::{
    Decimal, Measurement,
    measurement::{self, Edition, Source},
    rules::numbering::Sequence,
};

fn item(node: Node<'_, '_>, ns: &str, order: Option<&Sequence<'_>>) -> Result<Source, Diagnostic> {
    let id = node
        .attribute("ID")
        .ok_or_else(|| error(node, "measurement.id", "missing Item ID"))?
        .to_owned();
    let number = position_number(node, ns)?;
    let mut rows = vec![];
    let mut stated = None;
    if let Some(detail) = child(node, "QtyDeterm") {
        if let Some(qty) = child(detail, "Qty") {
            stated = Some(
                super::scalar(qty)
                    .as_deref()
                    .and_then(Decimal::parse)
                    .ok_or_else(|| {
                        error(qty, "measurement.quantity", "invalid declared quantity")
                    })?,
            );
        }
        for line in detail
            .children()
            .filter(|n| n.has_tag_name((ns, "QDetermItem")))
        {
            let takeoff = child(line, "QTakeoff")
                .ok_or_else(|| error(line, "measurement.row", "missing QTakeoff"))?;
            let row = takeoff
                .attribute("Row")
                .ok_or_else(|| error(takeoff, "measurement.row", "missing QTakeoff/Row"))?;
            rows.push((takeoff.range().start, row.to_owned()));
        }
    }
    let key = order.and_then(|seq| {
        let path: Vec<_> = number.categories.iter().map(String::as_str).collect();
        seq.key(&path, &number.item, number.index.as_deref())
    });
    Ok(Source {
        key,
        id,
        number,
        stated,
        rows,
    })
}

impl Document {
    /// Evaluate REB 23.003 (1979 or 2009) takeoffs without resolving image paths.
    /// Returns every X31 item. In an award or invoice, returns only items with embedded takeoffs.
    ///
    /// # Errors
    /// Rejects unsupported methods, invalid rows, undefined calculations and circular references.
    pub fn measurements(&self) -> Result<Vec<Measurement>, Diagnostic> {
        let profile = self.identified()?;
        let xml = parse(self)?;
        let root = xml.root_element();
        let ns = profile.namespace;
        let group = required(root, profile.family)?;
        // GAEB 3.2–3.4 §§7.1, 7.2.1, 7.5.2. In an LV the shared method
        // belongs to BoQInfo, whereas each takeoff belongs to its item.
        let standalone = profile.phase == "31";
        let (scope, header) = match profile.family {
            "QtyDeterm" if standalone => (group, group),
            "Award" | "Invoice" => {
                let boq = required(group, "BoQ")?;
                (boq, required(boq, "BoQInfo")?)
            }
            _ => {
                return Err(self.at(
                    0,
                    "measurement.phase",
                    "expected X31 or an LV with takeoffs".into(),
                ));
            }
        };
        let info = child(header, "QtyDetermInfo").unwrap_or(header);
        let edition = match text(info, "MethodDescription").as_deref() {
            Some("REB23003-1979") => Edition::Reb1979,
            Some("REB23003-2009") => Edition::Reb2009,
            _ => {
                return Err(error(
                    info,
                    "measurement.method",
                    "expected REB23003-1979 or REB23003-2009 (GAEB §7.1)",
                ));
            }
        };
        let levels: Vec<_> = if edition == Edition::Reb1979 {
            child(scope, "BoQ")
                .unwrap_or(header)
                .children()
                .filter(|n| n.has_tag_name((ns, "BoQBkdn")))
                .filter_map(level)
                .collect()
        } else {
            Vec::new()
        };
        let order = Sequence::new(&levels);
        let input = super::items(scope, ns)
            .filter(|node| standalone || child(*node, "QtyDeterm").is_some())
            .map(|node| item(node, ns, order.as_ref()))
            .collect::<Result<Vec<_>, _>>()?;
        measurement::calculate(input, edition).map_err(|e| {
            self.at(
                e.0,
                "measurement.row",
                format!("{} (GAEB §7.2.2, REB-VB 23.003 §§2.1–2.5)", e.1),
            )
        })
    }
}
