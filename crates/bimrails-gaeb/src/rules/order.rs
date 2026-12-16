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
