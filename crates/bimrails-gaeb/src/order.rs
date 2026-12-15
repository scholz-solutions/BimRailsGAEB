pub(crate) mod delivery;
pub(crate) mod inquiry;
pub(crate) mod purchase;
pub(crate) mod reply;
use std::collections::{HashMap, VecDeque};

#[derive(Debug)]
pub(crate) struct Order {
    pub offset: usize,
    pub reference: Option<(String, usize)>,
    pub customers: Vec<(Customer, usize)>,
}

#[derive(Debug, Eq, Hash, PartialEq)]
pub(crate) struct Customer {
    pub number: String,
    pub sub: Option<String>,
}

pub(crate) struct Mismatch {
    pub offset: usize,
    pub code: &'static str,
    pub message: &'static str,
}

const fn error(offset: usize, code: &'static str, message: &'static str) -> Mismatch {
    Mismatch {
        offset,
        code,
        message,
    }
}

const REFERENCE: &str = "order reference differs from the originating document (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderInfo)";
const CUSTOMER: &str =
    "customer position must be returned unchanged (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgRefItems)";

impl Order {
    fn compare(&self, response: &Self, issues: &mut Vec<Mismatch>) {
        // An optional customer key must agree on both sides of a matched pair.
        if self.reference.as_ref().map(|(value, _)| value)
            != response.reference.as_ref().map(|(value, _)| value)
        {
            issues.push(Mismatch {
                offset: response.reference.as_ref().map_or(response.offset, |r| r.1),
                code: "order.reference",
                message: REFERENCE,
            });
        }
        // tgRefItems permits several customer numbers on one supplier line.
        let mut expected = HashMap::new();
        for (customer, _) in &self.customers {
            *expected.entry(customer).or_insert(0usize) += 1;
        }
        let mut changed = 0;
        for (customer, offset) in &response.customers {
            if let Some(n) = expected.get_mut(customer)
                && *n != 0
            {
                *n -= 1;
            } else {
                issues.push(Mismatch {
                    offset: *offset,
                    code: "order.customer",
                    message: CUSTOMER,
                });
                changed += 1;
            }
        }
        for _ in changed..expected.values().sum() {
            issues.push(Mismatch {
                offset: response.offset,
                code: "order.customer",
                message: CUSTOMER,
            });
        }
    }
}

pub(crate) fn compare(request: &[Order], response: &[Order]) -> Vec<Mismatch> {
    let mut keyed: HashMap<&str, VecDeque<usize>> = HashMap::new();
    for (index, order) in request.iter().enumerate() {
        if let Some((key, _)) = &order.reference {
            keyed.entry(key).or_default().push_back(index);
        }
    }
    let mut paired = vec![false; request.len()];
    let mut issues = vec![];
    let mut rest = vec![];
    for order in response {
        let index = order
            .reference
            .as_ref()
            .and_then(|(key, _)| keyed.get_mut(key.as_str()))
            .and_then(VecDeque::pop_front);
        if let Some(i) = index {
            paired[i] = true;
            request[i].compare(order, &mut issues);
        } else {
            rest.push(order);
        }
    }
    let mut others = request.iter().zip(paired).filter(|(_, found)| !*found);
    for reply in rest {
        if let Some((source, _)) = others.next() {
            source.compare(reply, &mut issues);
        } else {
            issues.push(Mismatch {
                offset: reply.offset,
                code: "order.unexpected",
                message: REFERENCE,
            });
        }
    }
    for _ in others {
        issues.push(Mismatch {
            offset: 0,
            code: "order.missing",
            message: REFERENCE,
        });
    }
    issues.sort_by_key(|v| v.offset);
    issues
}
