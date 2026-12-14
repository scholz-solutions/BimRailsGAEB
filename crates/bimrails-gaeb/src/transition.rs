/// Values supplied by the issuer of a new document.
#[derive(Debug, Default, Clone, Copy)]
pub struct IssueData<'a> {
    /// Creation date, YYYY-MM-DD.
    pub date: &'a str,
    /// Issuing program and version.
    pub program: &'a str,
    /// Award key, returned unchanged by the bidder (GAEB 3.2–3.4 §4.6.1).
    pub boq_id: Option<&'a str>,
}

pub(crate) struct Transition {
    pub sources: &'static [&'static str],
    pub target: &'static str,
    pub omit: &'static [&'static str],
}

pub(crate) fn find(source: &str, target: &str) -> Option<&'static Transition> {
    TRANSITIONS
        .iter()
        .find(|t| t.sources.contains(&source) && t.target == target)
}

// GAEB 3.1 §4.3, 3.2–3.4 §§3.3, 5.1 and BVBS Texterstellung 3.3 §2.1.
// The 3.1 schemas share one type across phases. Even there an invitation
// omits estimates, including PredQty (GAEB Musterdatei 2008-001 X81/X83).
const TRANSITIONS: &[Transition] = &[Transition {
    sources: &["81", "82"],
    target: "83",
    omit: &[
        "Totals",
        "UP",
        "UP110",
        "UPComp1",
        "UPComp2",
        "UPComp3",
        "UPComp4",
        "UPComp5",
        "UPComp6",
        "IT",
        "DiscountPcnt",
        "UPFrom",
        "UPAvg",
        "UPTo",
        "UPWgFrom",
        "UPWgAvg",
        "UPWgTo",
        "PriceInfo",
        "TimeQu",
        "Markup",
        "ITMarkup",
        "CashDiscount",
        "PredQty",
        "BillQty",
        "CTR",
        "BidComm",
        "NotOffered",
        "ProvisAccpt",
        "Accepted",
        "IndivAgrInfo",
        "AlterBidStatus",
        "NotAppl",
    ],
}];
