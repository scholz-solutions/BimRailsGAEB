//! Supported transitions between GAEB exchange phases and issuer data for derived documents.
//! Follows GAEB 3.1 §4.3 and 3.2–3.4 §3.3; `transfer` decides
//! which source elements each transition keeps.

use crate::Phase;
mod transfer;

pub(crate) use transfer::{Condition, Key, Tender};

type Names = &'static [&'static str];
type Phases = &'static [Phase];

/// A Gregorian creation date in the GAEB YYYY-MM-DD format.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct IssueDate<'a>(&'a str);

impl<'a> IssueDate<'a> {
    /// Parse a date without changing its spelling.
    #[must_use]
    pub fn parse(value: &'a str) -> Option<Self> {
        let [y1, y2, y3, y4, b'-', m1, m2, b'-', d1, d2] = *value.as_bytes() else {
            return None;
        };
        if ![y1, y2, y3, y4, m1, m2, d1, d2]
            .iter()
            .all(u8::is_ascii_digit)
        {
            return None;
        }
        let year = value.get(..4)?.parse::<u16>().ok()?;
        let month = value.get(5..7)?.parse::<u8>().ok()?;
        let day = value.get(8..)?.parse::<u8>().ok()?;
        let leap =
            year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
        let last = match month {
            2 if leap => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            1..=12 => 31,
            _ => return None,
        };
        (year > 0 && (1..=last).contains(&day)).then_some(Self(value))
    }

    /// The original date for GAEBInfo/Date.
    #[must_use]
    pub const fn as_str(self) -> &'a str {
        self.0
    }
}

/// Values supplied by the issuer of a new document.
#[derive(Debug, Default, Clone, Copy)]
#[non_exhaustive]
pub struct IssueData<'a> {
    /// Creation date, YYYY-MM-DD.
    pub date: Option<IssueDate<'a>>,
    /// Issuing program and version.
    pub program: &'a str,
    /// Award key, returned unchanged by the bidder (GAEB 3.2–3.4 §4.6.1).
    pub boq_id: Option<&'a str>,
}

impl<'a> IssueData<'a> {
    /// An empty date leaves the creation date open for the issuing party.
    ///
    /// # Errors
    /// A nonempty creation date must be a valid calendar date.
    pub fn try_new(
        date: &'a str,
        program: &'a str,
        boq_id: Option<&'a str>,
    ) -> Result<Self, crate::Error> {
        let date = if date.is_empty() {
            None
        } else {
            Some(IssueDate::parse(date).ok_or_else(|| {
                crate::Diagnostic::unlocated("phase.date", "invalid creation date")
            })?)
        };
        Ok(Self {
            date,
            program,
            boq_id,
        })
    }
}

pub(crate) struct Transition {
    sources: Phases,
    pub target: Phase,
    pub strategy: Strategy,
    pub transfer: transfer::Transfer,
}

#[derive(Clone, Copy)]
pub(crate) struct Selection {
    phases: Phases,
    pub missing: &'static str,
}

pub(crate) enum Strategy {
    Supplier(crate::order::reply::Exchange),
    Invitation { supplement: bool },
    Calculation,
    Estimate,
    Bid,
    Alternative,
    TimeBid,
    TimeAward(Selection),
    CallOff,
    ContractBid,
    Contract(Selection),
    Confirmation,
    Takeoff,
    Invoice,
    Inquiry,
    Purchase,
}

impl Transition {
    pub(crate) fn accepts(&self, source: Phase) -> bool {
        self.sources.contains(&source)
    }

    pub(crate) fn rejection(&self, source: Phase) -> String {
        if let Strategy::Contract(selection) | Strategy::TimeAward(selection) = self.strategy
            && selection.phases.contains(&source)
        {
            return format!(
                "cannot derive X{} from X{source} alone: supply X{} and a selected offer (GAEB 3.1 §4.3, 3.2–3.4 §§3.3, 5.2)",
                self.target,
                alternatives(self.sources)
            );
        }
        format!(
            "cannot derive X{} from X{source}: expected X{} (GAEB 3.1 §4.3, 3.2–3.4 §3.3)",
            self.target,
            alternatives(self.sources)
        )
    }
}

fn alternatives(phases: Phases) -> String {
    let names: Vec<&str> = phases.iter().map(|p| p.as_str()).collect();
    names.join(" or X")
}

const fn route(
    sources: Phases,
    target: Phase,
    strategy: Strategy,
    transfer: transfer::Transfer,
) -> Transition {
    Transition {
        sources,
        target,
        strategy,
        transfer,
    }
}

// GAEB 3.1 §4.3, 3.2–3.4 §3.3 and BVBS Texterstellung 3.3 §2.1.
pub(crate) const ESTIMATE: &Transition = &route(
    &[Phase::X81],
    Phase::X82,
    Strategy::Estimate,
    transfer::LOCKED,
);
const INVITATION: &Transition = &route(
    &[Phase::X81, Phase::X82],
    Phase::X83,
    Strategy::Invitation { supplement: false },
    transfer::INVITATION,
);
pub(crate) const BID: &Transition = &route(&[Phase::X83], Phase::X84, Strategy::Bid, transfer::BID);
pub(crate) const ALTERNATIVE: &Transition = &route(
    &[Phase::X83],
    Phase::X85,
    Strategy::Alternative,
    transfer::ALTERNATIVE,
);
const OFFERS: [Phase; 2] = [BID.target, ALTERNATIVE.target];
pub(crate) const CONTRACT: &Transition = &route(
    &[Phase::X83],
    Phase::X86,
    Strategy::Contract(Selection {
        phases: &OFFERS,
        missing: "missing selected X84 or full X85",
    }),
    transfer::CONTRACT,
);
const CONFIRMATION: &Transition = &route(
    &[Phase::X86],
    Phase::X87,
    Strategy::Confirmation,
    transfer::CONFIRMATION,
);
// GAEB 3.1 §2.8.1.2, 3.2 §4.6.2, 3.3/3.4 §4.6.3.
pub(crate) const SUPPLEMENT: &Transition = &route(
    &[Phase::X86],
    Phase::X83,
    Strategy::Invitation { supplement: true },
    transfer::REISSUE,
);

// GAEB 3.2–3.4 §§5.1–5.3.
pub(crate) const TIME_BID: &Transition = &route(
    &[Phase::X83Z],
    Phase::X84Z,
    Strategy::TimeBid,
    transfer::TIME_BID,
);
const TIME_OFFERS: [Phase; 1] = [TIME_BID.target];
pub(crate) const TIME_AWARD: &Transition = &route(
    &[Phase::X83Z],
    Phase::X86ZR,
    Strategy::TimeAward(Selection {
        phases: &TIME_OFFERS,
        missing: "missing X84Z selection",
    }),
    transfer::TIME_AWARD,
);
pub(crate) const CALL_OFF: &Transition = &route(
    &[Phase::X86, Phase::X86ZR],
    Phase::X86ZE,
    Strategy::CallOff,
    transfer::CALL_OFF,
);

// GAEB 3.2–3.4 §§7.1–7.3.
pub(crate) const TAKEOFF: &Transition = &route(
    &[
        Phase::X80,
        Phase::X81,
        Phase::X82,
        Phase::X83,
        Phase::X84,
        Phase::X85,
        Phase::X86,
        Phase::X87,
        Phase::X89,
        Phase::X89B,
    ],
    Phase::X31,
    Strategy::Takeoff,
    transfer::MEASUREMENTS,
);
// GAEB 3.2 §8.4, 3.3/3.4 §§8.1.3 and 8.2.2.
const INVOICE: &Transition = &route(
    &[Phase::X86],
    Phase::X89,
    Strategy::Invoice,
    transfer::INVOICE,
);
const INVOICE_B: &Transition = &route(
    &[Phase::X86],
    Phase::X89B,
    Strategy::Invoice,
    transfer::INVOICE,
);

// GAEB 3.1 §§4.3, 7.1, 3.2–3.4 §§3.3, 9.1 and tgOrderInfo.
pub(crate) const INQUIRY: &Transition = &route(
    &[Phase::X83],
    Phase::X93,
    Strategy::Inquiry,
    transfer::INQUIRY,
);
pub(crate) const PURCHASE: &Transition = &route(
    &[Phase::X94, Phase::X96],
    Phase::X96,
    Strategy::Purchase,
    transfer::SHARED,
);
const QUOTATION: &Transition = &route(
    &[Phase::X93],
    Phase::X94,
    Strategy::Supplier(crate::order::reply::Exchange::Quotation),
    transfer::SHARED,
);
const ORDER_CONFIRMATION: &Transition = &route(
    &[Phase::X96],
    Phase::X97,
    Strategy::Supplier(crate::order::reply::Exchange::Confirmation),
    transfer::SHARED,
);

// GAEB 3.2 §10.2, 3.3/3.4 §10.3.2: only into an existing bill.
pub(crate) const CALCULATION: &Transition = &route(
    &[Phase::X52],
    Phase::X80,
    Strategy::Calculation,
    transfer::SHARED,
);

const WORKFLOW: &[&Transition] = &[
    ESTIMATE,
    INVITATION,
    BID,
    ALTERNATIVE,
    CONTRACT,
    CONFIRMATION,
    SUPPLEMENT,
    TIME_BID,
    TIME_AWARD,
    CALL_OFF,
    TAKEOFF,
    INVOICE,
    INVOICE_B,
    INQUIRY,
    PURCHASE,
    QUOTATION,
    ORDER_CONFIRMATION,
    CALCULATION,
];

// BVBS AVA 3.3 §§3.3–3.4 export the contract only as a pair.
const EXPORT: (&Transition, &Transition) = (
    &route(
        &[Phase::X86],
        Phase::X83,
        Strategy::Invitation { supplement: false },
        transfer::REISSUE,
    ),
    &route(
        &[Phase::X86],
        Phase::X84,
        Strategy::ContractBid,
        transfer::EXPORTED_BID,
    ),
);

pub(crate) fn tender(source: Phase) -> Option<(&'static Transition, &'static Transition)> {
    (EXPORT.0.accepts(source) && EXPORT.1.accepts(source)).then_some(EXPORT)
}

pub(crate) fn supplier(source: Phase) -> Option<(Phase, crate::order::reply::Exchange)> {
    WORKFLOW.iter().find_map(|route| match route.strategy {
        Strategy::Supplier(exchange) if route.accepts(source) => Some((route.target, exchange)),
        _ => None,
    })
}

pub(crate) fn find(source: Phase, target: Phase) -> Option<&'static Transition> {
    WORKFLOW
        .iter()
        .copied()
        .find(|t| t.accepts(source) && t.target == target)
}

pub(crate) fn rejection(source: Phase, target: Phase) -> String {
    if target == EXPORT.1.target && EXPORT.1.accepts(source) {
        return format!(
            "cannot derive X{target} from X{source} alone: only a paired export is defined (BVBS AVA 3.3 §§3.3–3.4)"
        );
    }
    let mut candidates = WORKFLOW.iter().filter(|t| t.target == target);
    if let Some(route) = candidates.next()
        && candidates.next().is_none()
    {
        return route.rejection(source);
    }
    format!("no supported transition from X{source} to X{target} (GAEB 3.1 §4.3, 3.2–3.4 §3.3)")
}
