//! Prepares and checks bidder values for the GAEB 3.4 sustainability indicators of a position.
//! GAEB 3.4 §11.1.2 permits omission. A supplied value must name a requested indicator and stage.
use super::{Award, Issue, Position};
use crate::rules::generated as r;
use crate::{BidData, Decimal};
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

#[derive(Clone, Debug)]
pub(crate) struct Entry {
    pub key: String,
    pub at: usize,
    pub unit: Option<String>,
    pub factor: Option<String>,
    pub stages: Vec<(String, usize)>,
}

pub(crate) struct Answer {
    pub key: String,
    pub data: Indicator,
    pub factor: Option<String>,
}

fn issue(at: usize, detail: &str) -> Issue {
    Issue::new(at, "phase.sustainability", detail, SOURCE)
}

impl Entry {
    fn answer(
        &self,
        mut data: Indicator,
        main: bool,
        open: &mut Vec<Issue>,
    ) -> Result<Answer, Issue> {
        if data
            .value
            .as_ref()
            .is_some_and(|v| v.value() < &bigdecimal::BigDecimal::from(0))
        {
            return Err(issue(self.at, "negative indicator value"));
        }
        if data
            .conversion_factor
            .as_ref()
            .is_some_and(|v| v.value() <= &bigdecimal::BigDecimal::from(0))
        {
            return Err(issue(self.at, "conversion factor must be positive"));
        }
        if data.unit.is_none() {
            data.unit.clone_from(&self.unit);
        }
        if main && data.unit.as_ref().is_none_or(|u| u.trim().is_empty()) {
            open.push(issue(self.at, &format!("missing unit for {}", self.key)));
        }
        if data.value.is_none() {
            open.push(issue(self.at, &format!("missing value for {}", self.key)));
        }
        self.check_stages(&data, open)?;
        let factor = data
            .conversion_factor
            .as_ref()
            .map(|v| v.lexical().to_owned())
            .or_else(|| self.factor.clone());
        Ok(Answer {
            key: self.key.clone(),
            data,
            factor,
        })
    }

    fn check_stages(&self, data: &Indicator, open: &mut Vec<Issue>) -> Result<(), Issue> {
        let mut keys = HashSet::new();
        for (stage, at) in &self.stages {
            if !keys.insert(stage) {
                return Err(issue(*at, "duplicate stage key"));
            }
            if !data.stages.contains_key(stage) {
                open.push(issue(
                    *at,
                    &format!("missing value for {}/{stage}", self.key),
                ));
            }
        }
        if data
            .stages
            .keys()
            .any(|key| key.chars().count() > 20 || !keys.is_empty() && !keys.contains(key))
        {
            return Err(issue(self.at, "invalid or unrequested stage key"));
        }
        Ok(())
    }
}

pub(super) fn prepare(
    award: &Award,
    data: &BidData,
    main: bool,
    open: &mut Vec<Issue>,
) -> Result<HashMap<usize, Vec<Answer>>, Issue> {
    let mut pending = data.sustainability.clone();
    let mut answers = HashMap::new();
    for row in award.positions.iter().filter(|p| !p.indicators.is_empty()) {
        let id = row.item.id.as_deref().unwrap_or_default();
        let mut keys = HashSet::new();
        let mut values = Vec::new();
        for request in &row.indicators {
            if !keys.insert(&request.key) {
                return Err(issue(request.at, "duplicate indicator key"));
            }
            let supplied = pending.remove(&(id.into(), request.key.clone()));
            let answered = supplied.is_some();
            let answer = request.answer(supplied.unwrap_or_default(), main, open)?;
            if answered {
                values.push(answer);
            }
        }
        answers.insert(row.item.offset, values);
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
    if bid.indicators.is_empty() {
        return;
    }
    let mut expected: HashMap<_, _> = request
        .indicators
        .iter()
        .map(|entry| (&entry.key, entry))
        .collect();
    let mismatch = |at, detail| Issue::found(at, &r::BID_SUSTAINABILITY, detail);
    for value in &bid.indicators {
        let Some(original) = expected.remove(&value.key) else {
            issues.push(mismatch(value.at, "unexpected or repeated indicator"));
            continue;
        };
        let stages: HashSet<_> = original.stages.iter().map(|(s, _)| s).collect();
        let mut seen = HashSet::new();
        for (stage, at) in &value.stages {
            if !seen.insert(stage) || !stages.is_empty() && !stages.contains(stage) {
                issues.push(mismatch(*at, "unexpected or repeated stage"));
            }
        }
    }
}
