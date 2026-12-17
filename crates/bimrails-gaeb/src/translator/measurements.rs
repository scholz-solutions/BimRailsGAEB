//! Reads REB 23.003 takeoffs in X31 and in bills with embedded takeoffs from
//! the central model. The row arithmetic lives in `crate::measurement`.

use crate::Phase;
mod edits;
mod pair;
use super::{
    Diagnostic, Document, Source,
    boq::{Entry as Position, position_number},
    invoice::family,
};
use crate::{
    At, Measurement, Profile,
    generated::central::{self, Element},
    measurement::{self, Edition, Entry, QtyDeterm},
    model::{Origin, Trail, walk},
    rules::{
        numbering::Sequence,
        takeoff::{self, Observation},
    },
    xml::{Content, Xml},
};

pub(super) fn edition(method: &str) -> Option<Edition> {
    match method {
        "REB23003-1979" => Some(Edition::Reb1979),
        "REB23003-2009" => Some(Edition::Reb2009),
        _ => None,
    }
}

// BVBS Muster Lange Erlaeuterung und Kriterien.x31 declares xmlns:BVBS="BVBS".
// The XSD does not have the element, so the row keeps it as written.
pub(super) fn explanations(line: &central::QDetermItem) -> Vec<String> {
    let Some(kept) = &line.kept else {
        return Vec::new();
    };
    kept.xml
        .content
        .iter()
        .filter_map(|c| match c {
            Content::Element(x)
                if x.name.namespace.as_deref() == Some("BVBS") && x.name.local == "Explanation" =>
            {
                Some(text(x))
            }
            _ => None,
        })
        .collect()
}

fn text(xml: &Xml) -> String {
    xml.content
        .iter()
        .map(|c| match c {
            Content::Text(t) => t.clone(),
            Content::Element(x) => text(x),
            Content::Instruction(..) => String::new(),
        })
        .collect()
}

// The bill of a document: the BoQ of its family element.
pub(super) fn bill(root: &central::Root, profile: Profile) -> Option<(Element<'_>, &central::BoQ)> {
    let group = family(root, profile.family.as_str())?;
    let bill = match group {
        Element::Award(x) => x.boq.as_deref(),
        Element::Invoice(x) => x.boq.as_deref(),
        Element::QtyDetermination(x) => x.boq.as_deref(),
        _ => None,
    }?;
    Some((group, bill))
}

// The items of a bill with their trails, in document order.
pub(super) fn items<'a>(
    bill: &'a central::BoQ,
) -> Vec<(Vec<(&'static str, Element<'a>)>, &'a central::Item)> {
    let mut out = Vec::new();
    walk("BoQ", Element::BoQ(bill), &mut |trail: &Trail<'a>| {
        if let Some(Position::Item(item)) = Position::of(trail) {
            out.push((trail.to_vec(), item));
        }
    });
    out
}

pub(super) fn method<'a>(
    group: Element<'a>,
    bill: &'a central::BoQ,
) -> (Origin, Option<&'a String>) {
    let info = match group {
        Element::QtyDetermination(x) => x.qty_determ_info.as_deref(),
        _ => bill
            .boq_info
            .as_ref()
            .and_then(|i| i.qty_determ_info.as_deref()),
    };
    let scope = match group {
        Element::QtyDetermination(x) => x.at,
        _ => bill.boq_info.as_ref().map_or(group.at(), |i| i.at),
    };
    match info {
        Some(i) => (i.at, i.method_description.as_ref()),
        None => (scope, None),
    }
}

pub(super) fn observe(root: &central::Root, profile: Profile) -> Vec<(At, Observation)> {
    let mut facts = vec![];
    let Some((group, boq)) = bill(root, profile) else {
        return facts;
    };
    let mut seen = std::collections::HashSet::new();
    let rows: Vec<_> = items(boq)
        .into_iter()
        .filter_map(|(_, item)| item.qty_determ.as_deref())
        .flat_map(|q| &q.q_determ_item)
        .collect();
    let header = boq.boq_info.as_ref().map_or(group.at(), |i| i.at);
    let (_, method) = method(group, boq);
    if !rows.is_empty() && method.is_none() {
        facts.push((At::of(header), Observation::MissingMethod));
    }
    let reb_2009 = method.and_then(|m| edition(m)) == Some(Edition::Reb2009);
    for line in rows {
        let Some(takeoff) = &line.q_takeoff else {
            continue;
        };
        let Some(row) = &takeoff.row else {
            continue;
        };
        if let Some(issue) = takeoff::address(row, &mut seen) {
            facts.push((At::of(takeoff.at), issue));
        }
        if reb_2009 {
            let chars: Vec<_> = row.chars().take(81).collect();
            for issue in measurement::field_issues(&chars) {
                facts.push((At::of(takeoff.at), Observation::Field(issue)));
            }
        }
        for value in explanations(line) {
            facts.push((At::of(line.at), takeoff::explanation(row, &value)));
        }
    }
    attachments(boq, &mut facts);
    facts
}

// GAEB 3.2–3.4 §7.3: the total of a position (QtyDeterm/Qty) is formed by
// the sum of its takeoff rows. Rows that REB-VB 23.003 cannot evaluate are
// reported by Translated::measurements, so no total is compared then.
pub(super) fn totals(
    root: &central::Root,
    profile: Profile,
    src: Source<'_>,
) -> Vec<(At, Observation)> {
    if !matches!(
        profile.family,
        crate::Family::Award | crate::Family::Invoice
    ) {
        return vec![];
    }
    let Ok(model) = pair::read(root, profile, true, src) else {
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

// GAEB 3.3/2023 and 3.4 §7.5.4: the names of attached files are unique and
// their data is Base64.
fn attachments(boq: &central::BoQ, facts: &mut Vec<(At, Observation)>) {
    let Some(catalog) = &boq.ctlg_attachment else {
        return;
    };
    let mut names = std::collections::HashSet::new();
    for file in &catalog.attachment {
        if let Some(name) = &file.name
            && !names.insert(name.clone())
        {
            facts.push((At::child(file.at, "Name"), Observation::AttachmentName));
        }
        if let Some(data) = &file.data
            && !takeoff::base64(data.bytes())
        {
            facts.push((At::child(file.at, "Data"), Observation::AttachmentData));
        }
    }
}

pub(super) fn entry(
    trail: &Trail<'_>,
    item: &central::Item,
    order: Option<&Sequence<'_>>,
    src: Source<'_>,
) -> Result<Entry, Diagnostic> {
    let id = item
        .id
        .clone()
        .ok_or_else(|| src.error(At::of(item.at), "measurement.id", "missing Item ID"))?;
    let number = position_number(trail, Position::Item(item), src)?;
    let mut rows = vec![];
    let mut assignments = vec![];
    let detail = item.qty_determ.as_deref();
    let stated = detail.and_then(|d| d.qty.clone());
    if let Some(detail) = detail {
        for line in &detail.q_determ_item {
            let takeoff = line
                .q_takeoff
                .as_deref()
                .ok_or_else(|| src.error(At::of(line.at), "measurement.row", "missing QTakeoff"))?;
            let row = takeoff.row.as_deref().ok_or_else(|| {
                src.error(
                    At::of(takeoff.at),
                    "measurement.row",
                    "missing QTakeoff/Row",
                )
            })?;
            rows.push((takeoff.at.start(), row.to_owned()));
            for field in &line.ctlg_assign {
                assignments.push((field.at.start(), pair::assignment(row, field)));
            }
            for value in explanations(line) {
                assignments.push((line.at.start(), pair::explained(row, &value)));
            }
        }
    }
    let key = order.and_then(|seq| {
        let path: Vec<_> = number.categories.iter().map(String::as_str).collect();
        seq.key(&path, &number.item, number.index.as_deref())
    });
    Ok(Entry {
        at: item.at.start(),
        detail: detail.map(|n| n.at.start()),
        quantity: detail
            .filter(|d| d.qty.is_some())
            .map(|d| At::child(d.at, "Qty")),
        assignments,
        key,
        id,
        number,
        stated,
        rows,
    })
}

pub(super) fn project(
    root: &central::Root,
    profile: Profile,
    src: Source<'_>,
) -> Result<QtyDeterm, Diagnostic> {
    pair::read(root, profile, false, src)
}

impl<T: crate::Measured> crate::Translated<'_, T> {
    /// Evaluate REB 23.003 (1979 or 2009) takeoffs without resolving image paths.
    /// Returns every X31 item. In an award or invoice, returns only items with embedded takeoffs.
    ///
    /// # Errors
    /// Rejects unsupported methods, invalid rows, undefined calculations and circular references.
    pub fn measurements(&self) -> Result<Vec<Measurement>, crate::Error> {
        let profile = self.source.identified()?;
        let root = || {
            self.source
                .central()
                .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))
        };
        let embedded;
        let model = match profile.family {
            crate::Family::QtyDeterm if profile.phase == Phase::X31 => {
                embedded = pair::read(root()?, profile, false, self.source.source())?;
                &embedded
            }
            crate::Family::Award | crate::Family::Invoice => {
                embedded = pair::read(root()?, profile, true, self.source.source())?;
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

impl<'a> crate::Translated<'a, central::QtyDetermination> {
    /// Declared quantities in bill order, before evaluation of the takeoff records.
    #[must_use]
    pub fn lines(&self) -> Vec<crate::Line<'a>> {
        let src = self.source.source();
        let Some(bill) = self.data.boq.as_deref() else {
            return Vec::new();
        };
        items(bill)
            .into_iter()
            .map(|(trail, item)| crate::Line {
                id: item.id.as_deref(),
                number: position_number(&trail, Position::Item(item), src).ok(),
                quantity: item.qty_determ.as_deref().and_then(|d| d.qty.as_ref()),
                unit_price: None,
                total: None,
                source: crate::Span(At::of(item.at)),
            })
            .collect()
    }
}
