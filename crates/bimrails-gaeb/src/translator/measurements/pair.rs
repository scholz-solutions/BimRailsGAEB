use super::{Decimal, Diagnostic, Document, Node, child, item, parse, required};
use crate::{
    measurement::pair::{self, Entry, Fields, Record},
    transition,
    translator::{items, scalar},
};
use std::collections::BTreeMap;

fn assignment(row: &str, field: Node<'_, '_>, ns: &str) -> String {
    let mut key = row.to_owned();
    for part in field.descendants().filter(Node::is_element) {
        key.push('\0');
        key.push_str(part.tag_name().name());
        key.push('\0');
        let text = scalar(part).unwrap_or_default();
        // GAEB 3.3/2021 §7.4.3, 3.3/2023 and 3.4 §7.5.3, tgCtlgAssignQuantity.
        // The same decimal can denote a percentage or an absolute quantity.
        if part.has_tag_name((ns, "Quantity")) {
            if let Some(kind) = part.attribute("Type") {
                key.push_str(kind);
                key.push('\0');
            }
            if let Some(number) = Decimal::parse(&text) {
                key.push_str(&number.value().normalized().to_string());
                continue;
            }
        }
        key.push_str(&text);
    }
    key
}

fn entry(node: Node<'_, '_>, ns: &str) -> Result<Entry, Diagnostic> {
    let detail = child(node, "QtyDeterm");
    let quantity = detail
        .and_then(|n| child(n, "Qty"))
        .map(|n| n.range().start);
    let mut assignments = vec![];
    for line in detail
        .into_iter()
        .flat_map(|d| d.children())
        .filter(|n| n.has_tag_name((ns, "QDetermItem")))
    {
        let address = child(line, "QTakeoff")
            .and_then(|n| n.attribute("Row"))
            .unwrap_or_default();
        for field in line.children().filter(|n| {
            n.has_tag_name((ns, "CtlgAssign")) || n.has_tag_name(("BVBS", "Explanation"))
        }) {
            assignments.push((field.range().start, assignment(address, field, ns)));
        }
    }
    Ok(Entry {
        at: node.range().start,
        detail: detail.map(|n| n.range().start),
        quantity,
        item: item(node, ns, None)?,
        assignments,
    })
}

fn breakdown(node: Node<'_, '_>) -> Fields {
    ["Type", "Length", "Num", "Alignment"]
        .into_iter()
        .filter_map(|name| {
            let field = child(node, name)?;
            let mut value = scalar(field)?;
            if name == "Length"
                && let Ok(n) = value.trim().parse::<u8>()
            {
                value = n.to_string();
            }
            Some((name, (field.range().start, value)))
        })
        .collect()
}

fn record(doc: &Document) -> Result<Record, Diagnostic> {
    let profile = doc.identified()?;
    let ns = profile.namespace;
    let xml = parse(doc)?;
    let root = xml.root_element();
    let group = required(root, profile.family)?;
    let bill = required(group, "BoQ")?;
    let standalone = profile.phase == "31";
    let header = if standalone {
        bill
    } else {
        required(bill, "BoQInfo")?
    };
    let project = child(if standalone { group } else { root }, "PrjInfo");
    let reference = if standalone {
        Some(bill)
    } else {
        child(group, "AwardInfo")
    };
    let mut references = BTreeMap::new();
    for (node, key, name) in [
        (project, "NamePrj", "RefPrjName"),
        (project, "PrjID", "RefPrjID"),
        (Some(header), "Name", "RefBoQName"),
        (reference, "BoQID", "RefBoQID"),
        (child(group, "OWN"), "AwardNo", "AwardNo"),
    ] {
        if let Some(value) = node.and_then(|n| child(n, if standalone { name } else { key })) {
            references.insert(
                name,
                (value.range().start, scalar(value).unwrap_or_default()),
            );
        }
    }
    let method = child(if standalone { group } else { header }, "QtyDetermInfo")
        .and_then(|info| child(info, "MethodDescription"))
        .map(|n| (n.range().start, scalar(n).unwrap_or_default()));
    Ok(Record {
        at: bill.range().start,
        references,
        method,
        levels: header
            .children()
            .filter(|n| n.has_tag_name((ns, "BoQBkdn")))
            .map(|n| (n.range().start, breakdown(n)))
            .collect(),
        entries: items(bill, ns)
            .map(|n| entry(n, ns))
            .collect::<Result<_, _>>()?,
    })
}

impl Document {
    /// Check X31 against the source LV and any embedded takeoff data by complete OZ.
    ///
    /// # Errors
    /// Requires readable bills of the same version and an X31 response.
    pub fn check_measurements(&self, reply: &Self) -> Result<Vec<Diagnostic>, Diagnostic> {
        let source = self.identified()?;
        let target = reply.identified()?;
        if source.version != target.version
            || target.phase != "31"
            || transition::find(source.phase, target.phase).is_none()
        {
            return Err(reply.at(
                0,
                "gaeb.phase",
                "expected an LV and X31 of the same version".into(),
            ));
        }
        Ok(pair::check(&record(self)?, &record(reply)?)
            .into_iter()
            .map(|i| reply.at(i.offset, i.code, i.message))
            .collect())
    }
}
