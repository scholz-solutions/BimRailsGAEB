//! XML boundary for REB 23.003 takeoffs in X31 and in bills with embedded takeoffs.
//! The row arithmetic lives in `crate::measurement`.

mod edits;
mod pair;
use super::{
    Diagnostic, Document, Node, error,
    fields::{child, position_number, required, text},
    numbering::level,
    parse,
};
use crate::{
    Decimal, Measurement, Profile,
    measurement::{self, Edition, Entry, QtyDeterm},
    rules::{
        numbering::Sequence,
        takeoff::{self, Observation},
    },
};

fn edition(method: Node<'_, '_>) -> Option<Edition> {
    match super::scalar(method)?.as_str() {
        "REB23003-1979" => Some(Edition::Reb1979),
        "REB23003-2009" => Some(Edition::Reb2009),
        _ => None,
    }
}

pub(super) fn observe(root: Node<'_, '_>, profile: Profile) -> Vec<(usize, Observation)> {
    let mut facts = vec![];
    let ns = profile.namespace;
    let Some(group) = child(root, profile.family.as_str()) else {
        return facts;
    };
    let Some(boq) = child(group, "BoQ") else {
        return facts;
    };
    let mut seen = std::collections::HashSet::new();
    let mut rows = super::items(boq, ns)
        .filter_map(|item| child(item, "QtyDeterm"))
        .filter(|qty| {
            qty.ancestors()
                .filter(Node::is_element)
                .all(|n| n.tag_name().namespace() == Some(ns))
        })
        .flat_map(|qty| qty.children())
        .filter(|n| n.has_tag_name((ns, "QDetermItem")))
        .peekable();
    let header = child(boq, "BoQInfo").unwrap_or(group);
    let method = child(header, "QtyDetermInfo").and_then(|n| child(n, "MethodDescription"));
    if rows.peek().is_some() && method.is_none() {
        facts.push((header.range().start, Observation::MissingMethod));
    }
    let reb_2009 = method.and_then(edition) == Some(Edition::Reb2009);
    for line in rows {
        let Some(takeoff) = child(line, "QTakeoff") else {
            continue;
        };
        let Some(row) = takeoff.attribute("Row") else {
            continue;
        };
        if let Some(issue) = takeoff::address(row, &mut seen) {
            facts.push((takeoff.range().start, issue));
        }
        if reb_2009 {
            let chars: Vec<_> = row.chars().take(81).collect();
            for issue in measurement::field_issues(&chars) {
                facts.push((takeoff.range().start, Observation::Field(issue)));
            }
        }
        // BVBS Muster Lange Erlaeuterung und Kriterien.x31 declares xmlns:BVBS="BVBS".
        for detail in line
            .children()
            .filter(|n| n.has_tag_name(("BVBS", "Explanation")))
        {
            if let Some(value) = super::scalar(detail) {
                facts.push((detail.range().start, takeoff::explanation(row, &value)));
            }
        }
    }
    attachments(root, boq, profile, &mut facts);
    facts
}

// GAEB 3.2–3.4 §7.3: the total of a position (QtyDeterm/Qty) is formed by
// the sum of its takeoff rows. Rows that REB-VB 23.003 cannot evaluate are
// reported by Translated::measurements, so no total is compared then.
pub(super) fn totals(root: Node<'_, '_>, profile: Profile) -> Vec<(usize, Observation)> {
    if !matches!(
        profile.family,
        crate::Family::Award | crate::Family::Invoice
    ) {
        return vec![];
    }
    let Ok(model) = pair::read(root, profile, true) else {
        return vec![];
    };
    let Some(edition) = model.edition else {
        return vec![];
    };
    let Ok(results) = measurement::calculate(&model.entries, edition) else {
        return vec![];
    };
    model
        .entries
        .iter()
        .zip(results)
        .filter(|(entry, _)| !entry.rows.is_empty())
        .filter_map(|(entry, result)| {
            let differs = &result.total?.0 != entry.stated.as_ref()?.value();
            Some((entry.quantity?, Observation::Total { differs }))
        })
        .collect()
}

fn attachments(
    root: Node<'_, '_>,
    boq: Node<'_, '_>,
    profile: crate::Profile,
    facts: &mut Vec<(usize, Observation)>,
) {
    let Some(catalog) = child(boq, "CtlgAttachment") else {
        return;
    };
    let Some(date) = child(root, "GAEBInfo").and_then(|n| text(n, "VersDate")) else {
        return;
    };
    let supported = profile
        .version
        .edition(profile.phase.as_str(), Some(&date))
        .and_then(|e| e.root.child(profile.family.as_str()))
        .and_then(|s| s.child("BoQ"))
        .and_then(|s| s.child("CtlgAttachment"));
    if supported.is_none() {
        return;
    }
    let mut names = std::collections::HashSet::new();
    for file in catalog
        .children()
        .filter(|n| n.has_tag_name((profile.namespace, "Attachment")))
    {
        if let Some(name) = child(file, "Name")
            && let Some(key) = super::scalar(name)
            && !names.insert(key)
        {
            facts.push((name.range().start, Observation::AttachmentName));
        }
        if let Some(data) = child(file, "Data")
            && !data.children().any(|n| n.is_element())
        {
            let bytes = data
                .children()
                .filter(Node::is_text)
                .filter_map(|n| n.text())
                .flat_map(str::bytes);
            if !takeoff::base64(bytes) {
                facts.push((data.range().start, Observation::AttachmentData));
            }
        }
    }
}

fn entry(node: Node<'_, '_>, ns: &str, order: Option<&Sequence<'_>>) -> Result<Entry, Diagnostic> {
    let id = node
        .attribute("ID")
        .ok_or_else(|| error(node, "measurement.id", "missing Item ID"))?
        .to_owned();
    let number = position_number(node, ns)?;
    let mut rows = vec![];
    let mut assignments = vec![];
    let detail = child(node, "QtyDeterm");
    let quantity = detail.and_then(|n| child(n, "Qty"));
    let mut stated = None;
    if let Some(detail) = detail {
        if let Some(qty) = quantity {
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
            for field in line.children().filter(|n| {
                n.has_tag_name((ns, "CtlgAssign")) || n.has_tag_name(("BVBS", "Explanation"))
            }) {
                assignments.push((field.range().start, pair::assignment(row, field, ns)));
            }
        }
    }
    let key = order.and_then(|seq| {
        let path: Vec<_> = number.categories.iter().map(String::as_str).collect();
        seq.key(&path, &number.item, number.index.as_deref())
    });
    Ok(Entry {
        at: node.range().start,
        detail: detail.map(|n| n.range().start),
        quantity: quantity.map(|n| n.range().start),
        assignments,
        key,
        id,
        number,
        stated,
        rows,
    })
}

pub(super) fn project(root: Node<'_, '_>, profile: Profile) -> Result<QtyDeterm, Diagnostic> {
    pair::read(root, profile, false)
}

impl<T: crate::Measured> crate::Translated<'_, T> {
    /// Evaluate REB 23.003 (1979 or 2009) takeoffs without resolving image paths.
    /// Returns every X31 item. In an award or invoice, returns only items with embedded takeoffs.
    ///
    /// # Errors
    /// Rejects unsupported methods, invalid rows, undefined calculations and circular references.
    pub fn measurements(&self) -> Result<Vec<Measurement>, crate::Error> {
        let profile = self.source.identified()?;
        let embedded;
        let model = match profile.family {
            crate::Family::QtyDeterm if profile.phase == "31" => {
                crate::Translated::<crate::QtyDeterm>::try_from(self.source)?.data
            }
            crate::Family::Award | crate::Family::Invoice => {
                let xml = parse(self.source)?;
                embedded = pair::read(xml.root_element(), profile, true)?;
                &embedded
            }
            _ => {
                return Err(Diagnostic::unlocated(
                    "measurement.phase",
                    "expected X31 or an LV with takeoffs",
                )
                .into());
            }
        };
        let edition = model.edition.ok_or_else(|| {
            self.source.at(
                model.info_at,
                "measurement.method",
                "expected REB23003-1979 or REB23003-2009 (GAEB §7.1)".into(),
            )
        })?;
        measurement::calculate(&model.entries, edition).map_err(|e| {
            self.source
                .at(
                    e.0,
                    "measurement.row",
                    format!("{} (GAEB §7.2.2, REB-VB 23.003 §§2.1–2.5)", e.1),
                )
                .into()
        })
    }
}
