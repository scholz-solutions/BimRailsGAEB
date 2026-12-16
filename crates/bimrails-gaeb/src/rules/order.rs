//! Rules on call orders and delivery indicators in the trade phases X93, X94 and X96.
//! GAEB 3.1 §7.1, 3.2–3.4 §9.1.
use super::{Rule, generated};

#[derive(Debug)]
pub(crate) enum Observation {
    Delivery,
    CallPermitted,
}

pub(crate) const CALL: Rule<Observation> = Rule {
    meta: &generated::ORDER_CALL,
    violated: |value| matches!(value, Observation::CallPermitted),
};

pub(crate) static RULES: &[Rule<Observation>] = &[
    CALL,
    Rule {
        meta: &generated::ORDER_DELIVERY,
        violated: |value| matches!(value, Observation::Delivery),
    },
];
