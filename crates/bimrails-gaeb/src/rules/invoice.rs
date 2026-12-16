use super::{Rule, V32, V33, V34};
use crate::{
    Decimal,
    pricing::{self, Adjustment},
};
use bigdecimal::BigDecimal;

#[derive(Debug)]
pub(crate) enum Observation {
    Status(bool),
    Amount(bool),
    Total,
    Discount,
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

pub(crate) struct Subtotal {
    pub net: BigDecimal,
    pub total_error: bool,
    pub discount_error: bool,
}

impl Subtotal {
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "Adding invoice parts preserves the largest decimal scale"
    )]
    pub(crate) fn reconcile(
        mut parts: impl Iterator<Item = Option<BigDecimal>>,
        declared: Option<&Decimal>,
        adjustment: Option<&Adjustment>,
        discounted: Option<&Decimal>,
    ) -> Option<Self> {
        // A section without billed amounts sums to zero (§2.1.2).
        let sum = parts.try_fold(BigDecimal::from(0), |sum, value| Some(sum + value?))?;
        let total_error = declared.is_some_and(|v| v.value() != &sum);
        // GAEB 3.2 §4.6.16, 3.3/3.4 §4.6.17 Nr. 5: only rounded amounts carry upwards.
        let net = adjustment.map_or_else(|| sum.clone(), |change| change.apply(&sum));
        let discount_error = matches!(
            adjustment,
            Some(Adjustment::Percent(_) | Adjustment::Amount(_))
        ) && discounted.is_none_or(|v| v.value() != &net);
        Some(Self {
            net,
            total_error,
            discount_error,
        })
    }
}

impl Observation {
    pub(crate) fn amount(
        markup: bool,
        quantity: &Decimal,
        rate: &Decimal,
        discount: Option<&Decimal>,
        declared: &Decimal,
    ) -> Self {
        let expected = if markup {
            pricing::surcharge(quantity.value(), rate, discount)
        } else {
            pricing::line_amounts(quantity, rate, discount)
                .after_discount
                .0
        };
        Self::Amount(declared.value() != &expected)
    }
}

const PHASES: &[&str] = &["89", "89B"];
const CHANGE: &str = "GAEB 3.2 §8.4.9, 3.3/3.4 §§8.1.3.8, 8.2.2.8";

pub(crate) const BILL: Rule<Observation> = Rule {
    code: "invoice.bill",
    source: "GAEB 3.3/3.4 §8.2.2.2",
    message: "a bill of quantities in the contract requires one in X89B",
    versions: &[V33, V34],
    phases: &["89B"],
    violated: |o| matches!(o, Observation::Bill(true, false)),
};

const MARKUP: &str =
    "GAEB 3.2 §§8.4.10, 11.2.4, 3.3/3.4 §§8.1.3.9, 8.2.2.9 and X89/B tgMarkupItem/ITMarkup";

const TOTALS: &str = "GAEB 3.2 §§2.1.2, 4.6.16, 3.3/3.4 §§2.1.2, 4.6.17 and X89/X89B tgTotals";

pub(crate) static RULES: &[Rule<Observation>] = &[
    Rule {
        code: "invoice.total",
        source: TOTALS,
        message: "Total differs from the sum of billed item amounts or net section totals",
        versions: &[V32, V33, V34],
        phases: PHASES,
        violated: |o| matches!(o, Observation::Total),
    },
    Rule {
        code: "invoice.discount",
        source: TOTALS,
        message: "TotAfterDisc differs from the billed subtotal after the discount",
        versions: &[V32, V33, V34],
        phases: PHASES,
        violated: |o| matches!(o, Observation::Discount),
    },
    Rule {
        code: "invoice.markup-base",
        source: MARKUP,
        message: "ITMarkup differs from the billed amounts of the referenced items",
        versions: &[V32, V33, V34],
        phases: PHASES,
        violated: |o| matches!(o, Observation::MarkupBase),
    },
    Rule {
        code: "invoice.markup-missing",
        source: MARKUP,
        message: "missing proportional surcharge for billed contract items",
        versions: &[V32, V33, V34],
        phases: PHASES,
        violated: |o| matches!(o, Observation::MarkupMissing),
    },
    Rule {
        code: "invoice.approval",
        source: CHANGE,
        message: "billed supplements require COStatus Approved",
        versions: &[V32, V33, V34],
        phases: PHASES,
        violated: |o| matches!(o, Observation::Status(true)),
    },
    Rule {
        code: "invoice.amount",
        source: "GAEB 3.2 §4.6.16, 3.3/3.4 §4.6.17 and X89/X89B tgItem, tgMarkupItem IT",
        message: "billed total differs from the rounded amount after discount",
        versions: &[V32, V33, V34],
        phases: PHASES,
        violated: |o| matches!(o, Observation::Amount(true)),
    },
    Rule {
        code: "invoice.contract-amount",
        source: "GAEB 3.2 §4.6.16, 3.3/3.4 §4.6.17 and X89/X89B tgItem UP, DiscountPcnt, IT",
        message: "billed amount differs from BillQty at the contract price after discount",
        versions: &[V32, V33, V34],
        phases: PHASES,
        violated: |o| matches!(o, Observation::ContractAmount),
    },
    Rule {
        code: "invoice.contract-unit",
        source: "GAEB 3.2 §4.6.16, 3.3/3.4 §4.6.17 and X89/X89B tgItem QU, UP",
        message: "cannot apply the contract unit price to a different billing unit",
        versions: &[V32, V33, V34],
        phases: PHASES,
        violated: |o| matches!(o, Observation::ContractUnit),
    },
    Rule {
        code: "invoice.lump-quantity",
        source: super::LUMP_SUM,
        message: "billed quantity exceeds one for a contract lump sum",
        versions: &[V32, V33, V34],
        phases: PHASES,
        violated: |o| matches!(o, Observation::LumpQuantity),
    },
    BILL,
    Rule {
        code: "invoice.position",
        source: "GAEB 3.2 §§8.4.3, 8.4.7, 3.3/3.4 §§8.1.3.2, 8.1.3.6, 8.2.2.2, 8.2.2.6",
        message: "position number and kind must identify a unique contract line",
        versions: &[V32, V33, V34],
        phases: PHASES,
        violated: |o| matches!(o, Observation::Unknown),
    },
    Rule {
        code: "invoice.cancelled",
        source: "GAEB 3.2 §8.4.8, 3.3/3.4 §§8.1.3.7, 8.2.2.7",
        message: "cancelled contract line cannot be invoiced",
        versions: &[V32, V33, V34],
        phases: PHASES,
        violated: |o| matches!(o, Observation::Cancelled),
    },
    Rule {
        code: "invoice.change",
        source: CHANGE,
        message: "supplement must match an approved change in the contract",
        versions: &[V32, V33, V34],
        phases: PHASES,
        violated: |o| matches!(o, Observation::Change),
    },
];
