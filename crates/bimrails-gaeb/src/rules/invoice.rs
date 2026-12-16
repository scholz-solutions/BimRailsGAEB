//! Rules on item amounts, totals, surcharges and positions of X89 and X89B invoices.
use super::{Rule, generated};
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
    Image,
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

pub(crate) const IMAGE: Rule<Observation> = Rule {
    meta: &generated::INVOICE_IMAGE,
    violated: |o| matches!(o, Observation::Image),
};

pub(crate) const BILL: Rule<Observation> = Rule {
    meta: &generated::INVOICE_BILL,
    violated: |o| matches!(o, Observation::Bill(true, false)),
};

pub(crate) static RULES: &[Rule<Observation>] = &[
    Rule {
        meta: &generated::INVOICE_TOTAL,
        violated: |o| matches!(o, Observation::Total),
    },
    Rule {
        meta: &generated::INVOICE_DISCOUNT,
        violated: |o| matches!(o, Observation::Discount),
    },
    Rule {
        meta: &generated::INVOICE_MARKUP_BASE,
        violated: |o| matches!(o, Observation::MarkupBase),
    },
    Rule {
        meta: &generated::INVOICE_MARKUP_MISSING,
        violated: |o| matches!(o, Observation::MarkupMissing),
    },
    Rule {
        meta: &generated::INVOICE_APPROVAL,
        violated: |o| matches!(o, Observation::Status(true)),
    },
    Rule {
        meta: &generated::INVOICE_AMOUNT,
        violated: |o| matches!(o, Observation::Amount(true)),
    },
    Rule {
        meta: &generated::INVOICE_CONTRACT_AMOUNT,
        violated: |o| matches!(o, Observation::ContractAmount),
    },
    Rule {
        meta: &generated::INVOICE_CONTRACT_UNIT,
        violated: |o| matches!(o, Observation::ContractUnit),
    },
    Rule {
        meta: &generated::INVOICE_LUMP_QUANTITY,
        violated: |o| matches!(o, Observation::LumpQuantity),
    },
    BILL,
    Rule {
        meta: &generated::INVOICE_POSITION,
        violated: |o| matches!(o, Observation::Unknown),
    },
    Rule {
        meta: &generated::INVOICE_CANCELLED,
        violated: |o| matches!(o, Observation::Cancelled),
    },
    Rule {
        meta: &generated::INVOICE_CHANGE,
        violated: |o| matches!(o, Observation::Change),
    },
    IMAGE,
];
