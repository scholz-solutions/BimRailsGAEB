//! Checks an X86ZR framework award against its X83Z invitation and the awarded X84Z bid.
//! GAEB 3.2–3.4 §5.2.
use super::{
    Issue,
    time::{self, Bill},
};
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

const SOURCE: &str = "GAEB 3.2–3.4 §5.2, X86ZR tgAward, tgBoQBody";
pub(crate) type Terms = BTreeMap<(&'static str, usize), (crate::At, String)>;

pub(crate) struct Record {
    pub bill: Bill,
    pub header: Terms,
    pub contractor: Terms,
    pub entries: HashMap<String, Terms>,
}

fn code(key: &str) -> &'static str {
    match key {
        "UP" => "time.price",
        "Markup" => "time.markup",
        "BidUpDownPct" => "time.percent",
        "PredQty" | "PredIT" | "QU" => "time.quantity",
        "BidDate" | "MastAgrBeg" | "MastAgrEnd" => "time.date",
        "Remark" | "Description" | "LblTx" | "Descrip" | "MastAgrLbl" => "time.description",
        "OWN" | "CnstSite" | "AwardAgencyAdr" | "CostResponsible" | "MinContrAwd"
        | "MinContrVal" | "MastAgrNo" | "BidUpDown" => "time.award",
        "Name" | "LblBoQ" | "Cur" | "Cat" | "Ctlg" | "CtlgAssign" => "time.bill",
        _ => "time.contractor",
    }
}

fn compare(expected: &Terms, actual: &Terms, at: crate::At, issues: &mut Vec<Issue>) {
    for key in expected
        .keys()
        .chain(actual.keys().filter(|k| !expected.contains_key(*k)))
    {
        let value = actual.get(key);
        if expected.get(key).map(|p| &p.1) != value.map(|p| &p.1) {
            issues.push(Issue::new(
                value.map_or(at, |p| p.0),
                code(key.0),
                &format!("mismatched {}", key.0),
                SOURCE,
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
            errors.push(Issue::new(
                row.at,
                "time.position",
                "unexpected or duplicate ID",
                SOURCE,
            ));
            continue;
        };
        if row.key() != original.key() || last.is_some_and(|prev| prev > index) {
            errors.push(Issue::new(
                row.at,
                "time.position",
                "changed kind, OZ or order",
                SOURCE,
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
            errors.push(Issue::new(
                contract.bill.at,
                "time.position",
                &format!("missing X83Z ID {}", line.id),
                SOURCE,
            ));
        }
    }
    errors
}
