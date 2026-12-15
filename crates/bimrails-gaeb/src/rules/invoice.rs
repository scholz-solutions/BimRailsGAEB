use super::{Rule, SINCE_32};
use crate::{Decimal, pricing};

#[derive(Debug)]
pub(crate) enum Observation {
    Status(bool),
    Amount(bool),
    ContractAmount,
    ContractUnit,
    LumpQuantity,
    MarkupBase,
    MarkupMissing,
    Bill(bool, bool),
    Unknown,
    Cancelled,
    Change,
}

impl Observation {
    pub fn amount(
        markup: bool,
        quantity: &Decimal,
        rate: &Decimal,
        discount: Option<&Decimal>,
        declared: &Decimal,
    ) -> Self {
        let expected = if markup {
            pricing::surcharge(quantity.value(), rate, discount)
        } else {
            pricing::line_amounts(quantity, rate, discount).after_discount
        };
        Self::Amount(declared.value() != &expected)
    }

    pub fn status(change: Option<u16>, approved: bool) -> Self {
        Self::Status(crate::invoice::supplement(change).is_some() && !approved)
    }
}

const PHASES: &[&str] = &["89", "89B"];
const CHANGE: &str = "GAEB 3.2 §8.4.9, 3.3/3.4 §§8.1.3.8, 8.2.2.8";

pub(crate) const BILL: Rule<Observation> = Rule {
    code: "invoice.bill",
    source: "GAEB 3.3/3.4 §8.2.2.2",
    message: "a bill of quantities in the contract requires one in X89B",
    versions: &["3.3", "3.4"],
    phases: &["89B"],
    violated: |o| matches!(o, Observation::Bill(true, false)),
};

const MARKUP: &str =
    "GAEB 3.2 §§8.4.10, 11.2.4, 3.3/3.4 §§8.1.3.9, 8.2.2.9 and X89/B tgMarkupItem/ITMarkup";

pub(crate) static RULES: &[Rule<Observation>] = &[
    Rule {
        code: "invoice.markup-base",
        source: MARKUP,
        message: "ITMarkup differs from the billed amounts of the referenced items",
        versions: SINCE_32,
        phases: PHASES,
        violated: |o| matches!(o, Observation::MarkupBase),
    },
    Rule {
        code: "invoice.markup-missing",
        source: MARKUP,
        message: "missing proportional surcharge for billed contract items",
        versions: SINCE_32,
        phases: PHASES,
        violated: |o| matches!(o, Observation::MarkupMissing),
    },
    Rule {
        code: "invoice.approval",
        source: CHANGE,
        message: "billed supplements require COStatus Approved",
        versions: SINCE_32,
        phases: PHASES,
        violated: |o| matches!(o, Observation::Status(true)),
    },
    Rule {
        code: "invoice.amount",
        source: "GAEB 3.2 §4.6.16, 3.3/3.4 §4.6.17 and X89/X89B tgItem, tgMarkupItem IT",
        message: "billed total differs from the rounded amount after discount",
        versions: SINCE_32,
        phases: PHASES,
        violated: |o| matches!(o, Observation::Amount(true)),
    },
    Rule {
        code: "invoice.contract-amount",
        source: "GAEB 3.2 §4.6.16, 3.3/3.4 §4.6.17 and X89/X89B tgItem UP, DiscountPcnt, IT",
        message: "billed amount differs from BillQty at the contract price after discount",
        versions: SINCE_32,
        phases: PHASES,
        violated: |o| matches!(o, Observation::ContractAmount),
    },
    Rule {
        code: "invoice.contract-unit",
        source: "GAEB 3.2 §4.6.16, 3.3/3.4 §4.6.17 and X89/X89B tgItem QU, UP",
        message: "cannot apply the contract unit price to a different billing unit",
        versions: SINCE_32,
        phases: PHASES,
        violated: |o| matches!(o, Observation::ContractUnit),
    },
    Rule {
        code: "invoice.lump-quantity",
        source: super::LUMP_SUM,
        message: "billed quantity exceeds one for a contract lump sum",
        versions: SINCE_32,
        phases: PHASES,
        violated: |o| matches!(o, Observation::LumpQuantity),
    },
    BILL,
    Rule {
        code: "invoice.position",
        source: "GAEB 3.2 §§8.4.3, 8.4.7, 3.3/3.4 §§8.1.3.2, 8.1.3.6, 8.2.2.2, 8.2.2.6",
        message: "position number and kind must identify a unique contract line",
        versions: SINCE_32,
        phases: PHASES,
        violated: |o| matches!(o, Observation::Unknown),
    },
    Rule {
        code: "invoice.cancelled",
        source: "GAEB 3.2 §8.4.8, 3.3/3.4 §§8.1.3.7, 8.2.2.7",
        message: "cancelled contract line cannot be invoiced",
        versions: SINCE_32,
        phases: PHASES,
        violated: |o| matches!(o, Observation::Cancelled),
    },
    Rule {
        code: "invoice.change",
        source: CHANGE,
        message: "supplement must match an approved change in the contract",
        versions: SINCE_32,
        phases: PHASES,
        violated: |o| matches!(o, Observation::Change),
    },
];
