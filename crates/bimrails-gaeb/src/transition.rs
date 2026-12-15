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
    pub strategy: Strategy,
}

pub(crate) enum Strategy {
    Supplier(crate::order::reply::Exchange),
    Invitation { omit: &'static [&'static str] },
    Estimate,
    Bid,
    Contract,
    Confirmation,
    Purchase,
}

impl Strategy {
    pub fn retains(&self, parent: &str, tag: &str) -> bool {
        match self {
            Self::Supplier(_)
            | Self::Estimate
            | Self::Contract
            | Self::Confirmation
            | Self::Purchase => true,
            Self::Invitation { omit } => !omit.contains(&tag),
            // GAEB 3.1 Regeln für DA84 pp. 1–4 and 3.2–3.4 X84. The
            // issuer's contractor, quantities, descriptions and totals never transfer.
            Self::Bid => match parent {
                "GAEB" => matches!(tag, "GAEBInfo" | "PrjInfo" | "Award"),
                "PrjInfo" => matches!(tag, "NamePrj" | "PrjID" | "LblPrj"),
                "Award" => matches!(tag, "DP" | "AwardInfo" | "BoQ"),
                "AwardInfo" => matches!(tag, "BoQID" | "Cur" | "CurLbl"),
                "BoQ" => matches!(tag, "BoQInfo" | "BoQBody"),
                "BoQInfo" => matches!(tag, "Name" | "BoQBkdn"),
                "BoQBkdn" => true,
                "BoQBody" => matches!(tag, "BoQCtgy" | "Itemlist"),
                "BoQCtgy" => tag == "BoQBody",
                "Itemlist" => matches!(tag, "Item" | "MarkupItem"),
                _ => false,
            },
        }
    }
}

pub(crate) fn supplier(source: &str) -> Option<(&'static str, crate::order::reply::Exchange)> {
    TRANSITIONS.iter().find_map(|route| match route.strategy {
        Strategy::Supplier(exchange) if route.sources.contains(&source) => {
            Some((route.target, exchange))
        }
        _ => None,
    })
}

pub(crate) fn find(source: &str, target: &str) -> Option<&'static Transition> {
    TRANSITIONS
        .iter()
        .find(|t| t.sources.contains(&source) && t.target == target)
}

// GAEB 3.1 §4.3, 3.2–3.4 §§3.3, 5.1 and BVBS Texterstellung 3.3 §2.1.
// The 3.1 schemas share one type across phases. Even there an invitation
// omits estimates, including PredQty (GAEB Musterdatei 2008-001 X81/X83).
const TRANSITIONS: &[Transition] = &[
    Transition {
        sources: &["81"],
        target: "82",
        strategy: Strategy::Estimate,
    },
    Transition {
        sources: &["83"],
        target: "86",
        strategy: Strategy::Contract,
    },
    Transition {
        sources: &["86"],
        target: "87",
        strategy: Strategy::Confirmation,
    },
    // GAEB 3.1 §§4.3, 7.1 and 3.2–3.4 §§3.3, 9.1.
    Transition {
        sources: &["94"],
        target: "96",
        strategy: Strategy::Purchase,
    },
    // GAEB 3.1 §7.1, 3.2–3.4 §9.1 and tgOrderInfo.
    Transition {
        sources: &["93"],
        target: "94",
        strategy: Strategy::Supplier(crate::order::reply::Exchange {
            reference: "InquiryNo",
            number: "OfferNo",
            quote: true,
        }),
    },
    Transition {
        sources: &["96"],
        target: "97",
        strategy: Strategy::Supplier(crate::order::reply::Exchange {
            reference: "PartNo",
            number: "OrderConfNo",
            quote: false,
        }),
    },
    Transition {
        sources: &["81", "82"],
        target: "83",
        strategy: Strategy::Invitation {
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
        },
    },
    Transition {
        sources: &["83"],
        target: "84",
        strategy: Strategy::Bid,
    },
];
