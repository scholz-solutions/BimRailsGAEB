//! Prepares and checks bidder values for the GAEB 3.4 sustainability indicators of a position.
//! GAEB 3.4 §11.1.2 permits omission. A supplied value must name a requested indicator and stage.
use super::{Award, Issue, Position};
use crate::rules::generated as r;
use crate::{BidData, Decimal, bill::entry::Entry, generated::central::SustainabilityIndicator};
use std::collections::{BTreeMap, HashMap, HashSet};

const SOURCE: &str = "GAEB 3.4 §§11.1.2, 11.3.1–2 and X84 tgSustainabilityIndicator";

/// Values supplied for one sustainability indicator (GAEB 3.4 §11.1.2).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Indicator {
    /// Unrounded value. Zero and omission are distinct.
    pub value: Option<Decimal>,
    /// Unit, defaulting to the requested unit.
    pub unit: Option<String>,
    /// Positive conversion factor, defaulting to the invitation's factor.
    pub conversion_factor: Option<Decimal>,
    /// Unrounded values keyed by life cycle stage.
    pub stages: BTreeMap<String, Decimal>,
    /// Origin of the value. Never fetched.
    pub source: Option<String>,
    /// Bidder's comment on the indicator.
    pub comment: Option<String>,
}

pub(crate) struct Answer {
    pub key: String,
    pub data: Indicator,
    pub factor: Option<String>,
}

fn issue(at: usize, detail: &str) -> Issue {
    Issue::new(at, "phase.sustainability", detail, SOURCE)
}

/// The indicators an item requests or answers.
pub(super) fn indicators(entry: Entry<'_>) -> impl Iterator<Item = &SustainabilityIndicator> {
    entry
        .item()
        .into_iter()
        .flat_map(|item| &item.sustainability)
        .flat_map(|s| &s.indicator)
}

fn key(indicator: &SustainabilityIndicator) -> &str {
    indicator.key.as_deref().unwrap_or_default()
}

fn stages(indicator: &SustainabilityIndicator) -> impl Iterator<Item = (&str, usize)> {
    indicator
        .stage
        .iter()
        .map(|s| (s.key.as_deref().unwrap_or_default(), s.at.start()))
}

fn answer(
    request: &SustainabilityIndicator,
    mut data: Indicator,
    main: bool,
    open: &mut Vec<Issue>,
) -> Result<Answer, Issue> {
    let at = request.at.start();
    {
        if data
            .value
            .as_ref()
            .is_some_and(|v| v.value() < &bigdecimal::BigDecimal::from(0))
        {
            return Err(issue(at, "negative indicator value"));
        }
        if data
            .conversion_factor
            .as_ref()
            .is_some_and(|v| v.value() <= &bigdecimal::BigDecimal::from(0))
        {
            return Err(issue(at, "conversion factor must be positive"));
        }
        if data.unit.is_none() {
            data.unit.clone_from(&request.uo_m);
        }
        if main && data.unit.as_ref().is_none_or(|u| u.trim().is_empty()) {
            open.push(issue(at, &format!("missing unit for {}", key(request))));
        }
        if data.value.is_none() {
            open.push(issue(at, &format!("missing value for {}", key(request))));
        }
        check_stages(request, &data, open)?;
        let factor = data
            .conversion_factor
            .as_ref()
            .map(|v| v.lexical().to_owned())
            .or_else(|| request.conversion_factor.clone());
        Ok(Answer {
            key: key(request).to_owned(),
            data,
            factor,
        })
    }
}

fn check_stages(
    request: &SustainabilityIndicator,
    data: &Indicator,
    open: &mut Vec<Issue>,
) -> Result<(), Issue> {
    let mut keys = HashSet::new();
    for (stage, at) in stages(request) {
        if !keys.insert(stage) {
            return Err(issue(at, "duplicate stage key"));
        }
        if !data.stages.contains_key(stage) {
            open.push(issue(
                at,
                &format!("missing value for {}/{stage}", key(request)),
            ));
        }
    }
    if data
        .stages
        .keys()
        .any(|key| key.chars().count() > 20 || !keys.is_empty() && !keys.contains(key.as_str()))
    {
        return Err(issue(
            request.at.start(),
            "invalid or unrequested stage key",
        ));
    }
    Ok(())
}

pub(super) fn prepare(
    award: &Award,
    data: &BidData,
    main: bool,
    open: &mut Vec<Issue>,
) -> Result<HashMap<usize, Vec<Answer>>, Issue> {
    let mut pending = data.sustainability.clone();
    let mut answers = HashMap::new();
    for row in &award.positions {
        if indicators(row.entry).next().is_none() {
            continue;
        }
        let id = row.entry.id().unwrap_or_default();
        let mut keys = HashSet::new();
        let mut values = Vec::new();
        for request in indicators(row.entry) {
            if !keys.insert(key(request)) {
                return Err(issue(request.at.start(), "duplicate indicator key"));
            }
            let supplied = pending.remove(&(id.into(), key(request).to_owned()));
            let answered = supplied.is_some();
            let answer = answer(request, supplied.unwrap_or_default(), main, open)?;
            if answered {
                values.push(answer);
            }
        }
        answers.insert(row.offset(), values);
    }
    if let Some(((id, key), _)) = pending.first_key_value() {
        return Err(issue(
            award.offset,
            &format!("unrequested indicator {id}/{key}"),
        ));
    }
    Ok(answers)
}

// §11.1.2 permits omission. A supplied answer must identify the indicator and stage.
pub(super) fn check(request: &Position, bid: &Position, issues: &mut Vec<Issue>) {
    let mut expected: HashMap<_, _> = indicators(request.entry)
        .map(|indicator| (key(indicator), indicator))
        .collect();
    let mismatch = |at, detail| Issue::found(at, &r::BID_SUSTAINABILITY, detail);
    for value in indicators(bid.entry) {
        let Some(original) = expected.remove(key(value)) else {
            issues.push(mismatch(
                value.at.start(),
                "unexpected or repeated indicator",
            ));
            continue;
        };
        let requested: HashSet<_> = stages(original).map(|(s, _)| s).collect();
        let mut seen = HashSet::new();
        for (stage, at) in stages(value) {
            if !seen.insert(stage) || !requested.is_empty() && !requested.contains(stage) {
                issues.push(mismatch(at, "unexpected or repeated stage"));
            }
        }
    }
}
