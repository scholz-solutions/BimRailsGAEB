//! Checks an X86ZR framework award against its X83Z invitation and the awarded X84Z bid.
//! GAEB 3.2–3.4 §5.2.
use super::{
    Issue,
    time::{self, Bill},
};
use crate::rules::generated as r;
use std::collections::{BTreeMap, HashMap};

/// Award of an X83Z invitation to one X84Z bidder (GAEB 3.2–3.4 §5.2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct TimeAward {
    /// File creation time.
    pub time: Option<String>,
    /// Name of the issuing application.
    pub program_name: Option<String>,
    /// Date of the framework agreement, YYYY-MM-DD.
    pub agreement_date: Option<String>,
}

pub(crate) type Terms = BTreeMap<(&'static str, usize), (crate::At, String)>;

pub(crate) struct Record {
    pub bill: Bill,
    pub header: Terms,
    pub contractor: Terms,
    pub entries: HashMap<String, Terms>,
}

fn rule(key: &str) -> &'static crate::BusinessRule {
    match key {
        "UP" => &r::TIME_PRICE_FRAMEWORK,
        "Markup" => &r::TIME_MARKUP_FRAMEWORK,
        "BidUpDownPct" => &r::TIME_PERCENT_FRAMEWORK,
        "PredQty" | "PredIT" | "QU" => &r::TIME_QUANTITY_FRAMEWORK,
        "BidDate" | "MastAgrBeg" | "MastAgrEnd" => &r::TIME_DATE_FRAMEWORK,
        "Remark" | "Description" | "LblTx" | "Descrip" | "MastAgrLbl" => {
            &r::TIME_DESCRIPTION_FRAMEWORK
        }
        "OWN" | "CnstSite" | "AwardAgencyAdr" | "CostResponsible" | "MinContrAwd"
        | "MinContrVal" | "MastAgrNo" | "BidUpDown" => &r::TIME_AWARD_FRAMEWORK,
        "Name" | "LblBoQ" | "Cur" | "Cat" | "Ctlg" | "CtlgAssign" => &r::TIME_BILL_FRAMEWORK,
        _ => &r::TIME_CONTRACTOR_FRAMEWORK,
    }
}

fn compare(expected: &Terms, actual: &Terms, at: crate::At, issues: &mut Vec<Issue>) {
    for key in expected
        .keys()
        .chain(actual.keys().filter(|k| !expected.contains_key(*k)))
    {
        let value = actual.get(key);
        if expected.get(key).map(|p| &p.1) != value.map(|p| &p.1) {
            issues.push(Issue::found(
                value.map_or(at, |p| p.0),
                rule(key.0),
                &format!("mismatched {}", key.0),
            ));
        }
    }
}

pub(crate) fn check(mut source: Record, mut bid: Record, contract: &Record) -> Vec<Issue> {
    let mut errors = vec![];
    time::references(&source.bill, &contract.bill, &mut errors);
    source.header.append(&mut bid.header);
    compare(
        &source.header,
        &contract.header,
        contract.bill.at,
        &mut errors,
    );
    compare(
        &bid.contractor,
        &contract.contractor,
        contract.bill.at,
        &mut errors,
    );
    let mut pending: HashMap<_, _> = source
        .bill
        .rows
        .iter()
        .enumerate()
        .map(|(index, row)| (&row.id, (index, row)))
        .collect();
    let mut last = None;
    for row in &contract.bill.rows {
        let Some((index, original)) = pending.remove(&row.id) else {
            errors.push(Issue::found(
                row.at,
                &r::TIME_POSITION_FRAMEWORK,
                "unexpected or duplicate ID",
            ));
            continue;
        };
        if row.key() != original.key() || last.is_some_and(|prev| prev > index) {
            errors.push(Issue::found(
                row.at,
                &r::TIME_POSITION_FRAMEWORK,
                "changed kind, OZ or order",
            ));
        }
        last = Some(index);
        let mut terms = source.entries.remove(&row.id).unwrap_or_default();
        if let Some(mut prices) = bid.entries.remove(&row.id) {
            terms.append(&mut prices);
        }
        if let Some(actual) = contract.entries.get(&row.id) {
            compare(&terms, actual, row.at, &mut errors);
        }
    }
    for line in &source.bill.rows {
        if pending.contains_key(&line.id) {
            errors.push(Issue::found(
                contract.bill.at,
                &r::TIME_POSITION_FRAMEWORK,
                &format!("missing X83Z ID {}", line.id),
            ));
        }
    }
    errors
}
