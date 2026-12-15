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
    Calculation,
    Estimate,
    Bid,
    Alternative,
    TimeBid,
    TimeAward,
    CallOff,
    ContractBid,
    Contract,
    Confirmation,
    Takeoff,
    Invoice,
    Inquiry,
    Purchase,
}

impl Strategy {
    pub fn retains(&self, parent: &str, tag: &str) -> bool {
        match self {
            Self::Supplier(_)
            | Self::Calculation
            | Self::Estimate
            | Self::Contract
            | Self::Takeoff
            | Self::Invoice
            | Self::Confirmation
            | Self::TimeAward
            | Self::CallOff
            | Self::TimeBid
            | Self::Purchase => true,
            Self::Inquiry => {
                parent != "PrjInfo"
                    || ["NamePrj", "PrjID", "LblPrj", "Cur", "CurLbl"].contains(&tag)
            }
            Self::Invitation { omit } => !omit.contains(&tag),
            Self::Alternative => match parent {
                "GAEB" | "PrjInfo" | "Award" => Self::Bid.retains(parent, tag),
                "AwardInfo" => matches!(tag, "Cur" | "CurLbl"),
                _ => !matches!(tag, "Totals" | "AlterBidStatus"),
            },
            Self::ContractBid => contract_bid(parent, tag),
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

// BVBS AVA 3.3 §§3.3–3.4: export a contract as a pair, outside the award workflow.
pub(crate) fn tender(source: &str) -> Option<(&'static Transition, &'static Transition)> {
    const BID: Transition = Transition {
        sources: &["86"],
        target: "84",
        strategy: Strategy::ContractBid,
    };
    if !BID.sources.contains(&source) {
        return None;
    }
    let invitation = TRANSITIONS
        .iter()
        .find(|t| matches!(t.strategy, Strategy::Invitation { .. }))?;
    Some((invitation, &BID))
}

// GAEB 3.1 Regeln für DA84 pp. 1–4 and 3.2–3.4 X84.
fn contract_bid(parent: &str, tag: &str) -> bool {
    match parent {
        "GAEB" | "PrjInfo" | "BoQ" => Strategy::Bid.retains(parent, tag),
        "Award" => tag == "CTR" || Strategy::Bid.retains(parent, tag),
        "AwardInfo" => tag == "CashDiscount" || Strategy::Bid.retains(parent, tag),
        "BoQInfo" | "BoQCtgy" => tag == "Totals" || Strategy::Bid.retains(parent, tag),
        "BoQBody" | "Itemlist" => {
            matches!(tag, "Remark" | "PerfDescr") || Strategy::Bid.retains(parent, tag)
        }
        "Remark" | "PerfDescr" => matches!(tag, "Description" | "PerfNo"),
        "Item" | "SubDescr" => {
            matches!(
                tag,
                "SubDNo"
                    | "NotOffered"
                    | "Qty"
                    | "UP"
                    | "DiscountPcnt"
                    | "IT"
                    | "VAT"
                    | "TimeQu"
                    | "Description"
                    | "SubDescr"
                    | "Product"
            ) || tag.starts_with("UPComp")
        }
        "MarkupItem" => matches!(
            tag,
            "ITMarkup" | "Markup" | "DiscountPcnt" | "IT" | "Description"
        ),
        "Description" => tag == "CompleteText",
        "CompleteText" => tag == "DetailTxt",
        "DetailTxt" => tag == "TextComplement",
        "TextComplement" => matches!(tag, "ComplBody" | "ComplBodyDec" | "ComplBodyInt"),
        _ => true,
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
    // GAEB 3.2 §10.2, 3.3/3.4 §10.3.2: only into an existing bill.
    Transition {
        sources: &["52"],
        target: "80",
        strategy: Strategy::Calculation,
    },
    // GAEB 3.2–3.4 §§5.2–5.3.
    Transition {
        sources: &["83Z"],
        target: "86ZR",
        strategy: Strategy::TimeAward,
    },
    // GAEB 3.2–3.4 §§5.1–5.3: unit-price and percentage frameworks.
    Transition {
        sources: &["86", "86ZR"],
        target: "86ZE",
        strategy: Strategy::CallOff,
    },
    // GAEB 3.2–3.4 §5.2, Auf- und Abgebotsverfahren.
    Transition {
        sources: &["83Z"],
        target: "84Z",
        strategy: Strategy::TimeBid,
    },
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
    // GAEB 3.2–3.4 §§7.1–7.3. X31 is the reduced representation of embedded measurements.
    Transition {
        sources: &["80", "81", "82", "83", "84", "85", "86", "87", "89", "89B"],
        target: "31",
        strategy: Strategy::Takeoff,
    },
    // GAEB 3.2 §8.4, 3.3/3.4 §§8.1.3 and 8.2.2.
    Transition {
        sources: &["86"],
        target: "89",
        strategy: Strategy::Invoice,
    },
    Transition {
        sources: &["86"],
        target: "89B",
        strategy: Strategy::Invoice,
    },
    // GAEB 3.1 §§4.3, 7 and 3.2–3.4 §§3.3, 9: selected materials and project identity.
    Transition {
        sources: &["83"],
        target: "93",
        strategy: Strategy::Inquiry,
    },
    // GAEB 3.1 §§4.3, 7.1 and 3.2–3.4 §§3.3, 9.1.
    Transition {
        sources: &["94", "96"],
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
        target: "85",
        strategy: Strategy::Alternative,
    },
    Transition {
        sources: &["83"],
        target: "84",
        strategy: Strategy::Bid,
    },
];
