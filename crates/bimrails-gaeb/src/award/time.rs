//! Prepares and checks X84Z time contract bids against their X83Z invitation (GAEB 3.2–3.4 §5.2).
//! `Bill` and `Row` also describe the bills that `framework` and `call_off` compare.
use super::Issue;
use crate::{Bidder, Decimal};
use std::collections::{BTreeMap, HashMap, HashSet};

/// X84Z inputs for the selected X83Z invitation (GAEB 3.2–3.4 §5.2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct TimeBid {
    /// File creation time, HH:MM:SS with optional fractional seconds and zone.
    pub time: Option<String>,
    /// Name of the issuing application.
    pub program_name: Option<String>,
    /// Date of the bid, YYYY-MM-DD. This can differ from the date of the file.
    pub bid_date: Option<String>,
    /// Contractor's address.
    pub bidder: Option<Bidder>,
    /// Signed percentage by requested category, item or material ID. Zero is explicit.
    pub percentages: BTreeMap<String, Decimal>,
    /// Hourly unit price by X83Z hour item ID.
    pub prices: BTreeMap<String, Decimal>,
    /// Surcharge by X83Z contractor markup item ID.
    pub markups: BTreeMap<String, Decimal>,
}

const SOURCE: &str = "GAEB 3.2–3.4 §5.2, X83Z/X84Z tgBoQCtgy, tgItem, tgMastAgrItems";
const IDENTITY: &str = "GAEB 3.2–3.4 §5.2, X83Z/X84Z tgOWN, tgBoQ, GAEB Beispiel 01 2014-03";

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    Category,
    Item,
    Material,
    Hour,
    Markup,
    OwnerMarkup,
}

impl Kind {
    pub(crate) fn field(self) -> &'static str {
        match self {
            Self::Hour => "UP",
            Self::Markup | Self::OwnerMarkup => "Markup",
            _ => "BidUpDownPct",
        }
    }

    fn code(self, phase: bool) -> &'static str {
        match (self, phase) {
            (Self::Hour, true) => "phase.price",
            (Self::Markup, true) => "phase.markup",
            (_, true) => "phase.percent",
            (Self::Hour, false) => "time.price",
            (Self::Markup, false) => "time.markup",
            (_, false) => "time.percent",
        }
    }

    // X84Z tgBidUpDownPct and Markup use tgDecimal_9_6, HourItem/UP tgDecimal_13_3.
    fn valid(self, value: &Decimal) -> bool {
        let (digits, scale) = if self == Self::Hour { (13, 3) } else { (9, 6) };
        value.fits(digits, scale)
    }
}

pub(crate) struct Row {
    pub at: usize,
    pub id: String,
    pub kind: Kind,
    pub categories: Vec<String>,
    pub part: String,
    pub index: Option<String>,
    pub requested: bool,
    pub value: Option<(usize, Option<Decimal>)>,
}

impl Row {
    pub(crate) fn retained(&self) -> bool {
        self.kind == Kind::Category || self.requested
    }

    pub(super) fn key(&self) -> (Kind, &[String], &str, Option<&str>) {
        (
            self.kind,
            &self.categories,
            &self.part,
            self.index.as_deref(),
        )
    }
}

pub(crate) struct Bill {
    pub at: usize,
    pub id: String,
    pub award: (usize, String),
    pub breakdown: Vec<BTreeMap<String, (usize, String)>>,
    pub rows: Vec<Row>,
}

// §5.2 allows one pricing level per service area. GAEB's 2014-03 example 01
// answers both levels, with explicit zero on the categories above priced items.
type ActiveLevel = ((usize, Kind), usize);

#[derive(Default)]
struct Levels<'a>(HashMap<&'a str, Vec<ActiveLevel>>);

impl<'a> Levels<'a> {
    fn observe(&mut self, row: &'a Row, value: &Decimal, at: usize) {
        if matches!(row.kind, Kind::Category | Kind::Item) && value.value() != 0 {
            let group = row.categories.first().unwrap_or(&row.part);
            self.0
                .entry(group)
                .or_default()
                .push(((row.categories.len(), row.kind), at));
        }
    }
    fn conflicts(self, code: &'static str) -> Vec<Issue> {
        let mut errors = vec![];
        for entries in self.0.into_values() {
            if entries.array_windows::<2>().any(|[a, b]| a.0 != b.0) {
                errors.extend(entries.into_iter().map(|(_, at)| {
                    Issue::new(
                        at,
                        code,
                        "multiple active pricing levels in one service area",
                        SOURCE,
                    )
                }));
            }
        }
        errors.sort_by_key(|e| e.offset);
        errors
    }
}

impl TimeBid {
    pub(crate) fn amount(&self, row: &Row) -> Option<&Decimal> {
        match row.kind {
            Kind::Hour => self.prices.get(&row.id),
            Kind::Markup => self.markups.get(&row.id),
            _ => self.percentages.get(&row.id),
        }
    }

    pub(crate) fn prepare(&self, bill: &Bill) -> Result<Vec<Issue>, Issue> {
        let mut open = vec![];
        let mut ids = HashSet::new();
        let mut levels = Levels::default();
        let mut used = 0usize;
        for row in &bill.rows {
            if row.id.is_empty() || !ids.insert(&row.id) {
                return Err(Issue::new(
                    row.at,
                    "phase.id",
                    "missing or duplicate X83Z ID",
                    SOURCE,
                ));
            }
            if !row.requested {
                continue;
            }
            let code = row.kind.code(true);
            if let Some(value) = self.amount(row) {
                if !row.kind.valid(value) {
                    return Err(Issue::new(
                        row.at,
                        code,
                        "value exceeds decimal facets",
                        SOURCE,
                    ));
                }
                used = used.saturating_add(1);
                levels.observe(row, value, row.at);
            } else {
                open.push(Issue::new(
                    row.at,
                    code,
                    &format!("missing {} for {}", row.kind.field(), row.id),
                    SOURCE,
                ));
            }
        }
        if used
            != self
                .prices
                .len()
                .saturating_add(self.percentages.len())
                .saturating_add(self.markups.len())
        {
            return Err(Issue::new(
                bill.at,
                "phase.id",
                "unknown ID or unrequested field",
                SOURCE,
            ));
        }
        if let Some(error) = levels.conflicts("phase.level").into_iter().next() {
            return Err(error);
        }
        Ok(open)
    }
}

pub(super) fn bill_reference(source: &Bill, reply: &Bill, errors: &mut Vec<Issue>) {
    if source.id != reply.id {
        errors.push(Issue::new(
            reply.at,
            "time.bill",
            "changed BoQ ID",
            "GAEB 3.2–3.4 §§5.1–5.3, tgBoQ, GAEB Beispiel 01 2014-03",
        ));
    }
}

pub(super) fn references(source: &Bill, reply: &Bill, errors: &mut Vec<Issue>) {
    if source.award.1 != reply.award.1 {
        errors.push(Issue::new(
            reply.award.0,
            "time.award",
            "changed AwardNo",
            IDENTITY,
        ));
    }
    bill_reference(source, reply, errors);
    if source.breakdown.len() != reply.breakdown.len() {
        errors.push(Issue::new(
            reply.at,
            "time.breakdown",
            "changed number of BoQBkdn levels",
            IDENTITY,
        ));
    }
    for (a, b) in source.breakdown.iter().zip(&reply.breakdown) {
        for key in ["Type", "LblBoQBkdn", "Length", "Num"] {
            if a.get(key).map(|p| &p.1) != b.get(key).map(|p| &p.1) {
                let at = b.get(key).map_or(reply.at, |p| p.0);
                errors.push(Issue::new(
                    at,
                    "time.breakdown",
                    &format!("changed BoQBkdn/{key}"),
                    IDENTITY,
                ));
            }
        }
    }
}

pub(crate) fn check(source: &Bill, reply: &Bill) -> Vec<Issue> {
    let mut errors = vec![];
    references(source, reply, &mut errors);
    let mut pending: HashMap<_, _> = source
        .rows
        .iter()
        .filter(|row| row.retained())
        .enumerate()
        .map(|(i, row)| (row.id.as_str(), (i, row)))
        .collect();
    let mut levels = Levels::default();
    let mut previous = None;
    for row in &reply.rows {
        let Some((index, original)) = pending.remove(row.id.as_str()) else {
            errors.push(Issue::new(
                row.at,
                "time.position",
                "unexpected or duplicate ID",
                IDENTITY,
            ));
            continue;
        };
        if row.key() != original.key() || previous.is_some_and(|last| last > index) {
            errors.push(Issue::new(
                row.at,
                "time.position",
                "changed kind, OZ or order",
                IDENTITY,
            ));
        }
        previous = Some(index);
        match &row.value {
            Some((at, Some(value))) if original.requested && original.kind.valid(value) => {
                levels.observe(original, value, *at);
            }
            None if !original.requested => {}
            other => errors.push(Issue::new(
                other.as_ref().map_or(row.at, |p| p.0),
                original.kind.code(false),
                &format!("missing, unrequested or invalid {}", original.kind.field()),
                SOURCE,
            )),
        }
    }
    for row in &source.rows {
        if pending.contains_key(row.id.as_str()) {
            errors.push(Issue::new(
                reply.at,
                "time.position",
                &format!("missing X83Z ID {}", row.id),
                IDENTITY,
            ));
        }
    }
    errors.extend(levels.conflicts("time.level"));
    errors
}
