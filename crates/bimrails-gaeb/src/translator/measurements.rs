//! Reads REB 23.003 takeoffs in X31 and in bills with embedded takeoffs from
//! the central model. The row arithmetic lives in `crate::measurement`.

use crate::Phase;
use crate::bill::entry::{Entry as Position, position_number};
mod edits;
mod pair;
use super::{Diagnostic, Document, Source};
use crate::{
    At, Measurement, Profile,
    generated::central::{self, Element},
    measurement::{self, Edition, Entry, QtyDeterm},
    model::{Trail, walk},
    rules::numbering::Sequence,
};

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

// The takeoffs embedded in a bill or an invoice, for the rule on their
// totals. Rows that REB-VB 23.003 cannot read are reported by
// Translated::measurements, so there is nothing to check then.
pub(super) fn embedded(
    root: &central::Root,
    profile: Profile,
    src: Source<'_>,
) -> Option<QtyDeterm> {
    matches!(
        profile.family,
        crate::Family::Award | crate::Family::Invoice
    )
    .then(|| pair::read(root, profile, true, src).ok())
    .flatten()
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
            for value in line.explanations() {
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
