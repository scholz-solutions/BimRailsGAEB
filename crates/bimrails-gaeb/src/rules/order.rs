use super::{Rule, RuleSet};

#[derive(Debug)]
pub(crate) enum Observation {
    Delivery,
    CallPermitted,
}

pub(crate) const CALL: Rule<Observation> = Rule {
    code: "order.call",
    source: "GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderInfo/CallOrder",
    message: "CallOrder V is allowed only in X93 and X97",
    set: RuleSet::Common,
    phases: &["94", "96"],
    violated: |value| matches!(value, Observation::CallPermitted),
};

pub(crate) static RULES: &[Rule<Observation>] = &[
    CALL,
    Rule {
        code: "order.delivery",
        source: "GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderItem 2",
        message: "an inquiry must not contain a delivery indicator",
        set: RuleSet::Common,
        phases: &["93"],
        violated: |value| matches!(value, Observation::Delivery),
    },
];
