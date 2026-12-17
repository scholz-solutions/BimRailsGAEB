//! Supplier order documents and the comparison of a supplier response with its originating order.
//! Implements GAEB 3.1 §7.1 and 3.2–3.4 §9.1 (`tgOrderInfo`, `tgRefItems`).

pub(crate) mod delivery;
pub(crate) mod inquiry;
pub(crate) mod purchase;
pub(crate) mod reply;
use crate::rules::generated as r;
use crate::{At, Diagnostic, generated::central as c, locations::Source};
use reply::Exchange;
use std::collections::HashMap;

/// Rejects an order whose quantities or numeric terms are not numbers.
pub(crate) fn validate(root: &c::Root, src: Source<'_>) -> Result<(), Diagnostic> {
    let Some(order) = root.gaeb().and_then(|g| g.order.as_deref()) else {
        return Ok(());
    };
    let terms = |element| {
        delivery::terms(element).map(drop).map_err(|at| {
            src.error(
                at,
                "order.terms",
                "invalid numerical term (GAEB tgOrderItem)",
            )
        })
    };
    for item in &order.order_item {
        if let Some(n) = item.qty.as_ref().filter(|n| n.value.is_none()) {
            return Err(src.error(
                At::of(n.at),
                "order.quantity",
                "invalid quantity (GAEB tgOrderItem/Qty)",
            ));
        }
        terms(c::Element::OrderItem(item))?;
    }
    if let Some(info) = order.order_info.as_deref() {
        terms(c::Element::OrderInfo(info))?;
    }
    Ok(())
}

/// A customer position of a supplier line: the number and its sub number.
type Customer<'a> = (&'a str, Option<&'a str>);

// tgRefItems: the customer positions of a line, each where it was read.
fn customers(item: &c::OrderItem) -> Vec<(Customer<'_>, At)> {
    let mut out: Vec<(Customer<'_>, At)> = vec![];
    for member in item.ref_items.iter().flat_map(|r| &r.items) {
        match member {
            c::RefItemsMember::Customer(n) => {
                out.push(((n.value.as_deref().unwrap_or_default(), None), At::of(n.at)));
            }
            // The sub number follows its customer number directly.
            c::RefItemsMember::CustomerSubNo(sub) => {
                if let Some(((_, last), _)) = out.last_mut()
                    && last.is_none()
                {
                    *last = Some(sub);
                }
            }
            _ => {}
        }
    }
    out
}

// The ID of a line, as tgOrderItem compares it.
fn id(item: &c::OrderItem) -> Option<&str> {
    item.id.as_deref().map(str::trim)
}

// The header of an order: its OrderInfo, or the order where there is none.
fn header(order: &c::Order) -> At {
    At::of(order.order_info.as_deref().map_or(order.at, |i| i.at))
}

// tgOrderInfo/RepOrder and tgOrderItem/RepOrder.
fn reference(at: crate::model::Origin, value: Option<&String>) -> Option<(&str, At)> {
    Some((value?.as_str(), At::child(at, "RepOrder")))
}

#[derive(Clone, Copy)]
pub(crate) struct Mismatch {
    /// `None` for a mismatch in caller input without a source location.
    pub offset: Option<crate::At>,
    pub code: &'static str,
    pub message: &'static str,
    /// The reference of the registered rule the mismatch violates.
    pub source: Option<&'static str>,
}

// A violation of a registered rule of the order exchange.
pub(super) fn found(offset: impl Into<crate::At>, rule: &'static crate::BusinessRule) -> Mismatch {
    Mismatch {
        offset: Some(offset.into()),
        code: rule.code(),
        message: rule.message(),
        source: Some(rule.source()),
    }
}

fn error(offset: impl Into<crate::At>, code: &'static str, message: &'static str) -> Mismatch {
    Mismatch {
        offset: Some(offset.into()),
        code,
        message,
        source: None,
    }
}

// tgRefItems permits several customer numbers on one supplier line.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Counts are bounded by the two input lengths and decremented only when positive"
)]
fn compare_customers<'a>(
    source: impl Iterator<Item = &'a c::OrderItem>,
    reply: impl Iterator<Item = &'a c::OrderItem>,
    at: At,
    issues: &mut Vec<Mismatch>,
) {
    let mut expected = HashMap::new();
    for (customer, _) in source.flat_map(customers) {
        *expected.entry(customer).or_insert(0usize) += 1;
    }
    let mut changed = 0;
    for (customer, offset) in reply.flat_map(customers) {
        if let Some(n) = expected.get_mut(&customer)
            && *n != 0
        {
            *n -= 1;
        } else {
            issues.push(found(offset, &r::ORDER_CUSTOMER));
            changed += 1;
        }
    }
    for _ in changed..expected.values().sum() {
        issues.push(found(at, &r::ORDER_CUSTOMER));
    }
}

// The number that pairs a reply with its order.
fn key(order: &c::Order, exchange: Exchange) -> Option<(&str, At)> {
    let info = order.order_info.as_deref()?;
    let (value, name) = match exchange {
        Exchange::Quotation => (info.inquiry_no.as_deref()?, "InquiryNo"),
        Exchange::Confirmation => (info.part_no.as_deref()?, "PartNo"),
    };
    Some((value, At::child(info.at, name)))
}

/// Compare the order of a response with the order of its originating
/// document. A document holds at most one order.
pub(crate) fn compare(
    source: Option<&c::Order>,
    response: Option<&c::Order>,
    exchange: Exchange,
) -> Vec<Mismatch> {
    let mut issues = vec![];
    match (source, response) {
        (Some(source), Some(response)) => {
            let reply = key(response, exchange);
            if key(source, exchange).map(|p| p.0) != reply.map(|p| p.0) {
                issues.push(found(
                    reply.map_or(At::of(response.at), |p| p.1),
                    &r::ORDER_REFERENCE,
                ));
            }
            compare_customers(
                source.order_item.iter(),
                response.order_item.iter(),
                At::of(response.at),
                &mut issues,
            );
        }
        (None, Some(response)) => {
            issues.push(found(At::of(response.at), &r::ORDER_UNEXPECTED));
        }
        (Some(_), None) => issues.push(Mismatch {
            offset: None,
            code: r::ORDER_MISSING.code(),
            message: r::ORDER_MISSING.message(),
            source: Some(r::ORDER_MISSING.source()),
        }),
        (None, None) => {}
    }
    issues.sort_by_key(|v| v.offset);
    issues
}
