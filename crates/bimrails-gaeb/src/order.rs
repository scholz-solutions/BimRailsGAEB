//! Supplier order documents and the comparison of a supplier response with its originating order.
//! Implements GAEB 3.1 §7.1 and 3.2–3.4 §9.1 (`tgOrderInfo`, `tgRefItems`).

pub(crate) mod delivery;
pub(crate) mod inquiry;
pub(crate) mod purchase;
pub(crate) mod reply;
use crate::Decimal;
use delivery::{Call, Terms};
use reply::Exchange;
use std::collections::{HashMap, VecDeque};

#[derive(Debug)]
/// Orders and supplier responses.
pub struct OrderDocument {
    pub(crate) orders: Vec<Order>,
}

#[derive(Debug)]
pub(crate) struct Order {
    pub offset: usize,
    pub header: Call,
    pub reference: Option<(String, usize)>,
    pub terms: Terms,
    pub lines: Vec<Line>,
}

#[derive(Debug)]
pub(crate) struct Line {
    pub offset: usize,
    pub id: Option<String>,
    pub reference: Option<(String, usize)>,
    pub customers: Vec<(Customer, usize)>,
    pub quantity: Option<(Decimal, usize)>,
    pub delivery: Option<String>,
    pub character: Option<String>,
    pub terms: Terms,
}

#[derive(Debug, Eq, Hash, PartialEq)]
pub(crate) struct Customer {
    pub number: String,
    pub sub: Option<String>,
}

pub(crate) struct Mismatch {
    /// `None` for a mismatch in caller input without a source location.
    pub offset: Option<usize>,
    pub code: &'static str,
    pub message: &'static str,
}

const fn error(offset: usize, code: &'static str, message: &'static str) -> Mismatch {
    Mismatch {
        offset: Some(offset),
        code,
        message,
    }
}

const REFERENCE: &str = "order reference differs from the originating document (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderInfo)";
const CUSTOMER: &str =
    "customer position must be returned unchanged (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgRefItems)";

// tgRefItems permits several customer numbers on one supplier line.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Counts are bounded by the two input lengths and decremented only when positive"
)]
fn compare_customers<'a>(
    source: impl Iterator<Item = &'a (Customer, usize)>,
    reply: impl Iterator<Item = &'a (Customer, usize)>,
    at: usize,
    issues: &mut Vec<Mismatch>,
) {
    let mut expected = HashMap::new();
    for (customer, _) in source {
        *expected.entry(customer).or_insert(0usize) += 1;
    }
    let mut changed = 0;
    for (customer, offset) in reply {
        if let Some(n) = expected.get_mut(customer)
            && *n != 0
        {
            *n -= 1;
        } else {
            issues.push(error(*offset, "order.customer", CUSTOMER));
            changed += 1;
        }
    }
    for _ in changed..expected.values().sum() {
        issues.push(error(at, "order.customer", CUSTOMER));
    }
}

impl Order {
    fn key(&self, exchange: Exchange) -> Option<(&str, usize)> {
        match exchange {
            Exchange::Quotation => {
                let (delivery::Value::Text(number), at) =
                    self.terms.get(&delivery::Term::Inquiry)?
                else {
                    return None;
                };
                Some((number, *at))
            }
            Exchange::Confirmation => Some((self.header.number.as_deref()?, self.header.number_at)),
        }
    }

    fn compare(&self, response: &Self, exchange: Exchange, issues: &mut Vec<Mismatch>) {
        let reply = response.key(exchange);
        if self.key(exchange).map(|p| p.0) != reply.map(|p| p.0) {
            issues.push(error(
                reply.map_or(response.offset, |p| p.1),
                "order.reference",
                REFERENCE,
            ));
        }
        compare_customers(
            self.lines.iter().flat_map(|line| &line.customers),
            response.lines.iter().flat_map(|line| &line.customers),
            response.offset,
            issues,
        );
    }
}

impl OrderDocument {
    /// Supplier lines in document order, across all orders.
    pub fn lines(&self) -> impl Iterator<Item = crate::Line<'_>> {
        self.orders
            .iter()
            .flat_map(|o| &o.lines)
            .map(|item| crate::Line {
                id: item.id.as_deref(),
                number: None,
                quantity: item.quantity.as_ref().map(|(value, _)| value),
                unit_price: None,
                total: None,
                source: crate::Span(item.offset),
            })
    }

    /// Item identifiers and quantities, in order and line sequence.
    pub fn items(&self) -> impl Iterator<Item = (Option<&str>, Option<&Decimal>)> {
        self.orders
            .iter()
            .flat_map(|o| &o.lines)
            .map(|line| (line.id.as_deref(), line.quantity.as_ref().map(|(q, _)| q)))
    }

    #[expect(
        clippy::indexing_slicing,
        reason = "The lookup records indices from self.orders and paired has the same length"
    )]
    pub(crate) fn compare(&self, response: &Self, exchange: Exchange) -> Vec<Mismatch> {
        let mut keyed: HashMap<&str, VecDeque<usize>> = HashMap::new();
        for (index, order) in self.orders.iter().enumerate() {
            if let Some((key, _)) = order.key(exchange) {
                keyed.entry(key).or_default().push_back(index);
            }
        }
        let mut paired = vec![false; self.orders.len()];
        let mut issues = vec![];
        let mut rest = vec![];
        for order in &response.orders {
            let index = order
                .key(exchange)
                .and_then(|(key, _)| keyed.get_mut(key))
                .and_then(VecDeque::pop_front);
            if let Some(i) = index {
                paired[i] = true;
                self.orders[i].compare(order, exchange, &mut issues);
            } else {
                rest.push(order);
            }
        }
        let mut others = self.orders.iter().zip(paired).filter(|(_, found)| !*found);
        for reply in rest {
            if let Some((source, _)) = others.next() {
                source.compare(reply, exchange, &mut issues);
            } else {
                issues.push(error(reply.offset, "order.unexpected", REFERENCE));
            }
        }
        for _ in others {
            issues.push(Mismatch {
                offset: None,
                code: "order.missing",
                message: REFERENCE,
            });
        }
        issues.sort_by_key(|v| v.offset);
        issues
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CustomerField {
    Info,
    Article,
    Number,
    SubNumber,
}
