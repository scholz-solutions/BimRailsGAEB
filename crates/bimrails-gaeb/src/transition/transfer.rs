//! Per-transition rules for the source elements a derived document keeps, copies or omits.
//! Every retained element still has to belong to the target XSD profile.

use super::Names;

#[derive(Clone, Copy)]
enum Fields {
    All,
    Only(Names),
    Except(Names),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Key {
    Default,
    Preserve,
    Require,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tender {
    None,
    ClearAnswers,
    ReturnAnswers,
}

#[derive(Clone, Copy)]
pub(crate) enum Condition {
    Always,
    Never,
    FixedQuantity,
    RequestedQuantity,
    ExceptBidder,
    Priced,
    HasBidder,
    Bidder,
}

#[derive(Clone, Copy)]
pub(crate) struct Transfer {
    conditional: &'static [(Names, Condition)],
    copies: &'static [(&'static str, Names)],
    fields: &'static [(&'static str, Fields)],
    fallback: Fields,
    families: &'static [(&'static str, &'static str)],
    pub key: Key,
    pub tender: Tender,
    pub supplied: Names,
    pub complete_surcharge: bool,
}

impl Transfer {
    pub(crate) fn copies(&self, parent: &str) -> Names {
        self.copies
            .iter()
            .find_map(|&(name, fields)| (name == parent).then_some(fields))
            .unwrap_or_default()
    }

    pub(crate) fn condition(&self, parent: &str, tag: &str) -> Condition {
        let selection = self
            .fields
            .iter()
            .find(|(name, _)| *name == parent)
            .map_or(self.fallback, |(_, fields)| *fields);
        let allowed = match selection {
            Fields::All => true,
            Fields::Only(names) => names.contains(&tag),
            Fields::Except(names) => !names.contains(&tag),
        };
        if !allowed {
            return Condition::Never;
        }
        self.conditional
            .iter()
            .find_map(|&(tags, rule)| tags.contains(&tag).then_some(rule))
            .unwrap_or(Condition::Always)
    }

    pub(crate) fn family(&self, name: &str) -> Option<&'static str> {
        self.families
            .iter()
            .find_map(|&(source, target)| (name == source).then_some(target))
    }
}

// All retained fields still have to belong to the target XSD profile.
pub(super) const SHARED: Transfer = Transfer {
    fields: &[],
    fallback: Fields::All,
    families: &[],
    key: Key::Default,
    tender: Tender::None,
    supplied: &[],
    conditional: &[],
    copies: &[],
    complete_surcharge: false,
};

pub(super) const LOCKED: Transfer = Transfer {
    key: Key::Preserve,
    ..SHARED
};

// GAEB 3.1 §4.3, 3.2–3.4 §3.3 and Musterdatei 2008-001 X81/X83.
// In 3.1 one schema serves both phases, so XSD projection alone keeps estimates.
const FIXED: (Names, Condition) = (&["Qty"], Condition::FixedQuantity);
pub(super) const INVITATION: Transfer = Transfer {
    fallback: Fields::Except(INVITATION_OMISSIONS),
    key: Key::Require,
    conditional: &[FIXED],
    ..SHARED
};

pub(super) const REISSUE: Transfer = Transfer {
    tender: Tender::ClearAnswers,
    conditional: &[
        FIXED,
        (&["ContrNo", "ContrDate", "NotApplBoQ"], Condition::Never),
        (&["ComplBodyDec", "ComplBodyInt"], Condition::ExceptBidder),
    ],
    ..INVITATION
};

// GAEB Regeln DA84 pp. 1–4 and X84 tgAward, tgBoQ and tgBoQBody.
const HEADER: (&str, Fields) = ("GAEB", Fields::Only(&["GAEBInfo", "PrjInfo", "Award"]));
const PROJECT: (&str, Fields) = ("PrjInfo", Fields::Only(&["NamePrj", "PrjID", "LblPrj"]));
const AWARD: (&str, Fields) = ("Award", Fields::Only(&["DP", "AwardInfo", "BoQ"]));
const BILL: (&str, Fields) = ("BoQ", Fields::Only(&["BoQInfo", "BoQBody"]));
const BODY: (&str, Fields) = (
    "BoQBody",
    Fields::Only(&["BoQCtgy", "Itemlist", "PerfDescr", "Remark"]),
);
const LIST: (&str, Fields) = (
    "Itemlist",
    Fields::Only(&["Item", "MarkupItem", "PerfDescr", "Remark"]),
);
const TEXT: Fields = Fields::Only(&["Description", "PerfNo"]);

pub(super) const BID: Transfer = Transfer {
    fallback: Fields::Only(&[]),
    fields: &[
        HEADER,
        PROJECT,
        AWARD,
        BILL,
        BODY,
        LIST,
        ("AwardInfo", Fields::Only(&["BoQID", "Cur", "CurLbl"])),
        ("BoQInfo", Fields::Only(&["Name", "BoQBkdn"])),
        ("BoQBkdn", Fields::All),
        ("BoQCtgy", Fields::Only(&["BoQBody"])),
        ("Remark", TEXT),
        ("PerfDescr", TEXT),
    ],
    ..SHARED
};

// GAEB 3.1 §2.8.2.12, 3.2 §4.6.14, 3.3–3.4 §4.6.15.
pub(super) const ALTERNATIVE: Transfer = Transfer {
    fields: &[
        HEADER,
        PROJECT,
        AWARD,
        ("AwardInfo", Fields::Only(&["Cur", "CurLbl"])),
    ],
    fallback: Fields::Except(&["Totals", "AlterBidStatus"]),
    ..SHARED
};

// BVBS AVA §§3.3–3.4, 5.6. Reconstruct the X84 from a contract, not an invitation.
const PRICE: Fields = Fields::Only(&[
    "SubDNo",
    "NotOffered",
    "Qty",
    "UP",
    "DiscountPcnt",
    "IT",
    "VAT",
    "TimeQu",
    "Description",
    "SubDescr",
    "Product",
    "UPComp1",
    "UPComp2",
    "UPComp3",
    "UPComp4",
    "UPComp5",
    "UPComp6",
]);
pub(super) const EXPORTED_BID: Transfer = Transfer {
    tender: Tender::ReturnAnswers,
    conditional: &[
        (&["Qty"], Condition::RequestedQuantity),
        (&["IT", "ITMarkup"], Condition::Priced),
        (
            &["Remark", "PerfDescr", "Description"],
            Condition::HasBidder,
        ),
        (&["TextComplement"], Condition::Bidder),
    ],
    key: Key::Require,
    fields: &[
        HEADER,
        PROJECT,
        BILL,
        BODY,
        LIST,
        ("Award", Fields::Only(&["DP", "AwardInfo", "BoQ", "CTR"])),
        (
            "AwardInfo",
            Fields::Only(&["BoQID", "Cur", "CurLbl", "CashDiscount"]),
        ),
        ("BoQInfo", Fields::Only(&["Name", "BoQBkdn", "Totals"])),
        ("BoQCtgy", Fields::Only(&["BoQBody", "Totals"])),
        ("Remark", TEXT),
        ("PerfDescr", TEXT),
        ("Item", PRICE),
        ("SubDescr", PRICE),
        (
            "MarkupItem",
            Fields::Only(&["ITMarkup", "Markup", "DiscountPcnt", "IT", "Description"]),
        ),
        ("Description", Fields::Only(&["CompleteText"])),
        ("CompleteText", Fields::Only(&["DetailTxt"])),
        ("DetailTxt", Fields::Only(&["TextComplement"])),
        ("TextComplement", Fields::Only(ANSWER)),
    ],
    ..SHARED
};

pub(super) const INQUIRY: Transfer = Transfer {
    fields: &[(
        "PrjInfo",
        Fields::Only(&["NamePrj", "PrjID", "LblPrj", "Cur", "CurLbl"]),
    )],
    ..SHARED
};

// GAEB 3.2–3.4 §7.3, X31 tgBoQQD.
pub(super) const MEASUREMENTS: Transfer = Transfer {
    copies: &[("BoQInfo", &["BoQBkdn", "Ctlg", "CtlgAssign"])],
    families: &[("Award", "QtyDeterm"), ("Invoice", "QtyDeterm")],
    ..SHARED
};

pub(super) const INVOICE: Transfer = Transfer {
    families: &[("Award", "Invoice")],
    ..SHARED
};
const INVITATION_OMISSIONS: &[&str] = &[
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
];

// X87 tgMarkupItem requires IT immediately before Description.
pub(super) const CONFIRMATION: Transfer = Transfer {
    complete_surcharge: true,
    ..LOCKED
};

// GAEB 3.2–3.4 §§5.1–5.3. The issuer provides these fields separately.
pub(super) const TIME_BID: Transfer = Transfer {
    supplied: &["BidDate", "UP", "Markup", "BidUpDownPct", "CTR"],
    ..SHARED
};

pub(super) const TIME_AWARD: Transfer = Transfer {
    copies: &[("Award", &["CTR"]), ("AwardInfo", &["BidDate"])],
    supplied: &["MastAgrDate"],
    ..SHARED
};

pub(super) const CALL_OFF: Transfer = Transfer {
    copies: &[("BoQInfo", &["Name", "LblBoQ"])],
    supplied: &["CnstSite"],
    ..SHARED
};

// GAEB 3.1 §4.3 D84/D86, 3.2–3.4 §3.3 X84/X86 and tgTextComplement.
const ANSWER: Names = &["ComplBody", "ComplBodyDec", "ComplBodyInt"];
const TERMS: Names = &[
    "UP",
    "UP110",
    "UPComp1",
    "UPComp2",
    "UPComp3",
    "UPComp4",
    "UPComp5",
    "UPComp6",
    "DiscountPcnt",
    "Markup",
    "TimeQu",
    "VAT",
    "BidComm",
    "Product",
    "Sustainability",
];

pub(super) const CONTRACT: Transfer = Transfer {
    copies: &[
        ("Award", &["CTR", "WgChange"]),
        ("AwardInfo", &["BidDate", "CashDiscount"]),
        ("Item", TERMS),
        ("SubDescr", TERMS),
        ("MarkupItem", TERMS),
        ("TextComplement", ANSWER),
    ],
    ..LOCKED
};
