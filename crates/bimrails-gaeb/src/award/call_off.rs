//! Selects services for an X86ZE individual order and checks it against its framework award.
//! GAEB 3.2–3.4 §§5.1–5.3. An ordered service refers to its framework service through `WICNo`,
//! so a framework OZ must name exactly one service.
use super::{
    Issue,
    time::{self, Bill, Kind, Row},
};
use crate::rules::generated as r;
use crate::{Bidder, Decimal};
use std::collections::{HashMap, HashSet};

/// Individual order against an X86 or X86ZR framework (GAEB 3.2–3.4 §§5.1–5.3).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct CallOff {
    /// File creation time.
    pub time: Option<String>,
    /// Name of the issuing application.
    pub program_name: Option<String>,
    /// Framework award number, only needed when the X86 omitted OWN/AwardNo.
    pub award_number: Option<String>,
    /// Individual order number.
    pub contract_number: Option<String>,
    /// Individual order date, YYYY-MM-DD.
    pub contract_date: Option<String>,
    /// Date of the new bill, YYYY-MM-DD.
    pub bill_date: Option<String>,
    /// Optional construction start date.
    pub start: Option<String>,
    /// Optional construction end date.
    pub end: Option<String>,
    /// Site addresses in output order.
    pub sites: Vec<Bidder>,
    /// Services selected in the desired order.
    pub lines: Vec<CallOffLine>,
}

/// One ordered service. Repeating a service requires a distinct output ID.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct CallOffLine {
    /// Framework service ID.
    pub source_id: String,
    /// X86ZE service ID. Defaults to the source ID.
    pub id: Option<String>,
    /// Ordered quantity or hours, including explicit zero.
    pub quantity: Option<Decimal>,
    /// Ordered material amount, independent of the framework estimate.
    pub material: Option<Decimal>,
    /// X86ZE IDs to which a surcharge applies.
    pub references: Vec<String>,
}

const SOURCE: &str = "GAEB 3.2–3.4 §§5.1–5.3, X86ZE tgDescription, tgItem, tgMastAgrItems";

pub(crate) struct Selection<'a> {
    pub kind: Kind,
    pub id: &'a str,
    pub original: String,
    pub line: &'a CallOffLine,
}

fn number(row: &Row) -> String {
    let mut parts = row.categories.clone();
    parts.push(format!(
        "{}{}",
        row.part,
        row.index.as_deref().unwrap_or_default()
    ));
    parts.join(".")
}

// X86ZR and X86ZE tgBoQBkdn/Num require numeric parts. Leading
// zeroes remain on the wire but do not distinguish services.
// GAEB 3.2–3.4 §4.2.1: an OZ names one service. WICNo cannot tell
// apart services of a framework that share one.
fn ambiguous(source: &Bill) -> HashSet<String> {
    let mut seen = HashSet::new();
    source
        .rows
        .iter()
        .filter(|r| r.kind != Kind::Category)
        .map(|r| numeric(&number(r)))
        .filter(|n| !seen.insert(n.clone()))
        .collect()
}

fn numeric(code: &str) -> String {
    code.split('.')
        .map(|s| {
            let part = s.trim_start_matches('0');
            if part.is_empty() && !s.is_empty() {
                "0"
            } else {
                part
            }
        })
        .collect::<Vec<_>>()
        .join(".")
}

impl Kind {
    fn markup(self) -> bool {
        matches!(self, Self::Markup | Self::OwnerMarkup)
    }
    fn accepts(self, value: &Decimal) -> bool {
        match self {
            Self::Item | Self::Hour => value.fits(11, 3),
            Self::Material => value.fits(13, 2),
            _ => false,
        }
    }
}

impl CallOffLine {
    fn input(&self, row: &Row, open: &mut Vec<Issue>) -> Result<(), Issue> {
        let kind = row.kind;
        let problem =
            |code, detail| Issue::new(row.at, code, &format!("{}: {detail}", row.id), SOURCE);
        if self.quantity.is_some() && !matches!(kind, Kind::Item | Kind::Hour)
            || self.material.is_some() && kind != Kind::Material
            || !self.references.is_empty() && !kind.markup()
        {
            return Err(problem(
                "phase.input",
                "input does not apply to this service",
            ));
        }
        let (code, value) = match kind {
            Kind::Material => ("phase.material", &self.material),
            Kind::Item | Kind::Hour => ("phase.quantity", &self.quantity),
            _ => {
                if self.references.is_empty() {
                    open.push(problem("phase.reference", "missing surcharge reference"));
                }
                return Ok(());
            }
        };
        match value {
            Some(v) if !kind.accepts(v) => return Err(problem(code, "invalid decimal precision")),
            None => open.push(problem(code, "missing amount")),
            _ => {}
        }
        Ok(())
    }
}

impl CallOff {
    pub(crate) fn select(
        &self,
        source: &Bill,
        open: &mut Vec<Issue>,
    ) -> Result<Vec<Selection<'_>>, Issue> {
        let by_id: HashMap<_, _> = source.rows.iter().map(|r| (r.id.as_str(), r)).collect();
        let shared = ambiguous(source);
        let problem = |code, detail| Issue::new(source.at, code, detail, SOURCE);
        let mut selected = vec![];
        let mut ids = HashMap::new();
        if self.lines.is_empty() {
            open.push(problem("phase.selection", "no selected services"));
        }
        for line in &self.lines {
            let Some(&row) = by_id
                .get(line.source_id.as_str())
                .filter(|row| row.kind != Kind::Category)
            else {
                return Err(problem(
                    "phase.id",
                    "unknown or unawarded framework service ID",
                ));
            };
            let id = line.id.as_deref().unwrap_or(&line.source_id);
            if id == source.id
                || id != line.source_id && by_id.contains_key(id)
                || ids.insert(id, row.kind).is_some()
            {
                return Err(problem("phase.id", "colliding X86ZE ID"));
            }
            let original = number(row);
            if shared.contains(&numeric(&original)) {
                return Err(problem(
                    "phase.reference",
                    "framework OZ names several services (GAEB 3.2–3.4 §4.2.1)",
                ));
            }
            if original.len() > 40
                || original
                    .split('.')
                    .any(|p| p.is_empty() || !p.bytes().all(|v| v.is_ascii_digit()))
            {
                return Err(problem(
                    "phase.reference",
                    "framework OZ cannot be expressed as WICNo",
                ));
            }
            line.input(row, open)?;
            selected.push(Selection {
                kind: row.kind,
                id,
                original,
                line,
            });
        }
        for reference in self.lines.iter().flat_map(|line| &line.references) {
            if ids.get(reference.as_str()).is_none_or(|k| k.markup()) {
                return Err(problem(
                    "phase.reference",
                    "unknown service or surcharge as RefItem",
                ));
            }
        }
        Ok(selected)
    }
}

pub(crate) struct Entry {
    pub original: (crate::At, String),
    pub value: Option<(crate::At, Option<Decimal>)>,
    pub references: Vec<(crate::At, String)>,
}

impl Entry {
    fn check(&self, row: &Row, targets: &HashSet<&str>, issues: &mut Vec<Issue>) {
        if row.kind.markup() {
            if self.references.is_empty() {
                issues.push(Issue::found(
                    row.at,
                    &r::TIME_REFERENCE_CALL,
                    "missing RefItem",
                ));
            }
        } else if !self
            .value
            .as_ref()
            .and_then(|v| v.1.as_ref())
            .is_some_and(|v| row.kind.accepts(v))
        {
            issues.push(Issue::found(
                self.value.as_ref().map_or(row.at, |v| v.0),
                &r::TIME_QUANTITY_CALL,
                "missing or invalid Qty/PredIT",
            ));
        }
        for (at, id) in &self.references {
            if !row.kind.markup() || !targets.contains(id.as_str()) {
                issues.push(Issue::found(
                    *at,
                    &r::TIME_REFERENCE_CALL,
                    "invalid RefItem",
                ));
            }
        }
    }
}

// GAEB 3.2–3.4 §5.3: WICNo names the framework service of the same type.
fn framework_match(
    services: &HashMap<String, &Row>,
    shared: &HashSet<String>,
    ids: &HashSet<&str>,
    row: &Row,
    entry: &Entry,
) -> Option<Issue> {
    let (at, wic) = &entry.original;
    let key = numeric(wic);
    let unmatched = |detail| Some(Issue::found(*at, &r::TIME_REFERENCE_CALL, detail));
    if shared.contains(&key) {
        return unmatched("framework OZ names several services (GAEB 3.2–3.4 §4.2.1)");
    }
    match services.get(&key) {
        Some(line) if line.kind != row.kind => Some(Issue::found(
            row.at,
            &r::TIME_POSITION_CALL,
            "changed service type",
        )),
        Some(line) if line.id == row.id || !ids.contains(row.id.as_str()) => None,
        _ => unmatched("unmatched framework OZ"),
    }
}

pub(crate) fn check(source: &Bill, reply: &Bill, entries: &[Entry]) -> Vec<Issue> {
    let mut issues = vec![];
    // Unlike X86ZE, the X86 tgOWN permits omission of AwardNo.
    if reply.award.1.trim().is_empty()
        || !source.award.1.trim().is_empty() && source.award.1 != reply.award.1
    {
        issues.push(Issue::found(
            reply.award.0,
            &r::TIME_AWARD_CALL,
            "missing or changed AwardNo",
        ));
    }
    time::bill_reference(source, reply, &mut issues);
    let services: HashMap<_, _> = source
        .rows
        .iter()
        .filter(|r| r.kind != Kind::Category)
        .map(|r| (numeric(&number(r)), r))
        .collect();
    let shared = ambiguous(source);
    let ids: HashSet<_> = source.rows.iter().map(|r| r.id.as_str()).collect();
    let targets: HashSet<_> = reply
        .rows
        .iter()
        .filter(|r| r.kind != Kind::Category && !r.kind.markup())
        .map(|r| r.id.as_str())
        .collect();
    let mut used_ids = HashSet::new();
    let mut used_numbers = HashSet::new();
    if entries.is_empty() {
        issues.push(Issue::found(
            reply.at,
            &r::TIME_POSITION_CALL,
            "no services ordered",
        ));
    }
    for (row, entry) in reply
        .rows
        .iter()
        .filter(|r| r.kind != Kind::Category)
        .zip(entries)
    {
        if row.id.is_empty()
            || !used_ids.insert(&row.id)
            || !used_numbers.insert(numeric(&number(row)))
        {
            issues.push(Issue::found(
                row.at,
                &r::TIME_POSITION_CALL,
                "duplicate OZ or missing/duplicate ID",
            ));
        }
        issues.extend(framework_match(&services, &shared, &ids, row, entry));
        entry.check(row, &targets, &mut issues);
    }
    issues
}
