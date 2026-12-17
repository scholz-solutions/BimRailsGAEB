//! Call orders and the checks on a `COfromCO` delivery placed against one.
//! Implements GAEB 3.1 §§4.3, 7.1 and 3.2–3.4 §§3.3, 9.1.

use super::{Mismatch, compare_customers, error, header, id, reference};
use crate::{At, Decimal, generated::central as c};
use std::collections::{BTreeMap, HashMap};

// GAEB 3.1 §§4.3, 7.1 and 3.2–3.4 §§3.3, 9.1, tgOrderInfo/CallOrder.
pub(crate) const DELIVERY: &str = "COfromCO";

/// tgOrderInfo/CallOrder, where it was read.
pub(crate) fn kind(order: &c::Order) -> Option<(&str, At)> {
    let info = order.order_info.as_deref()?;
    Some((info.call_order.as_deref()?, At::child(info.at, "CallOrder")))
}

/// tgOrderInfo/PartNo, the number of the order, when it has one.
pub(crate) fn number(order: &c::Order) -> Option<&str> {
    order
        .order_info
        .as_deref()
        .and_then(|i| i.part_no.as_deref())
        .filter(|s| !s.trim().is_empty())
}

/// Whether a delivery may be called off this order.
pub(crate) fn eligible(order: &c::Order) -> bool {
    matches!(kind(order).map(|v| v.0), Some("CO" | "CreateCOfromOffer"))
}

// A call may request a partial delivery. Prior deliveries are not in the X96 pair.
pub(super) fn permitted(amount: &Decimal, ordered: Option<&Decimal>) -> bool {
    amount.value() > &bigdecimal::BigDecimal::from(0)
        && ordered.is_none_or(|limit| amount.value() <= limit.value())
}

#[derive(Debug, PartialEq)]
pub(crate) enum Value<'a> {
    Text(&'a str),
    Currency(Option<&'a str>, &'a str),
    Number(bigdecimal::BigDecimal),
}

#[derive(Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Term {
    Article,
    ArticleId,
    SupplierArticle,
    SupplierArticleId,
    CustomerArticle,
    CatalogArticle,
    Catalog,
    Unit,
    AlternativeUnit,
    Offer,
    Inquiry,
    PriceType,
    Currency,
    Ean,
    OfferPrice,
    NetPrice,
    PriceBasis,
    Vat,
}

pub(crate) type Terms<'a> = BTreeMap<Term, (Value<'a>, At)>;

fn term(name: &str) -> Option<Term> {
    Some(match name {
        "ArtNo" => Term::Article,
        "ArtNoID" => Term::ArticleId,
        "SupplierArtNo" => Term::SupplierArticle,
        "SupplierArtNoID" => Term::SupplierArticleId,
        "CustomerArtNo" => Term::CustomerArticle,
        "CatalogArtNo" => Term::CatalogArticle,
        "CatalogNo" => Term::Catalog,
        "AQU" => Term::AlternativeUnit,
        "OfferNo" => Term::Offer,
        "InquiryNo" => Term::Inquiry,
        "PriceChara" => Term::PriceType,
        "EAN" => Term::Ean,
        "OfferPrice" => Term::OfferPrice,
        "NetPrice" => Term::NetPrice,
        "PriceBasis" => Term::PriceBasis,
        "VAT" => Term::Vat,
        _ => return None,
    })
}

/// The terms of tgOrderInfo or tgOrderItem. Numeric prices and quantities
/// compare by value, while article numbers retain their leading zeroes.
/// Errors name the first numeric term that is not a number.
pub(crate) fn terms(element: c::Element<'_>) -> Result<Terms<'_>, At> {
    let mut terms = Terms::new();
    let at = element.at();
    let mut failure = None;
    element.values(&mut |name, text| {
        let Some(term) = term(name) else {
            return;
        };
        let value = match term {
            Term::Ean | Term::OfferPrice | Term::NetPrice | Term::PriceBasis | Term::Vat => {
                if let Some(number) = Decimal::parse(text) {
                    Value::Number(number.value().clone())
                } else {
                    failure.get_or_insert(At::child(at, name));
                    return;
                }
            }
            _ => Value::Text(text),
        };
        terms.insert(term, (value, At::child(at, name)));
    });
    if let Some(at) = failure {
        return Err(at);
    }
    match element {
        c::Element::OrderItem(item) => {
            if let Some(unit) = &item.qu {
                let value = unit.value.as_deref().unwrap_or_default();
                terms.insert(Term::Unit, (Value::Text(value), At::of(unit.at)));
            }
        }
        c::Element::OrderInfo(info) => {
            if let Some(cur) = &info.cur {
                let value =
                    Value::Currency(cur.iso.as_deref(), cur.value.as_deref().unwrap_or_default());
                terms.insert(Term::Currency, (value, At::of(cur.at)));
            }
        }
        _ => {}
    }
    Ok(terms)
}

// The terms of an order header. A document whose terms are not numbers
// was rejected when it was read.
pub(super) fn header_terms(order: &c::Order) -> Terms<'_> {
    order
        .order_info
        .as_deref()
        .and_then(|i| terms(c::Element::OrderInfo(i)).ok())
        .unwrap_or_default()
}

pub(super) fn item_terms(item: &c::OrderItem) -> Terms<'_> {
    terms(c::Element::OrderItem(item)).unwrap_or_default()
}

pub(super) fn compare_terms(
    source: &Terms<'_>,
    target: &Terms<'_>,
    at: At,
    issues: &mut Vec<Mismatch>,
) {
    const TERMS: &str = "delivery must retain the order terms (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderInfo and tgOrderItem)";
    for (name, (value, at)) in target {
        if source.get(name).is_none_or(|(v, _)| v != value) {
            issues.push(error(*at, "order.terms", TERMS));
        }
    }
    for _ in source.keys().filter(|name| !target.contains_key(*name)) {
        issues.push(error(at, "order.terms", TERMS));
    }
}

fn check_header(source: &c::Order, reply: &c::Order, issues: &mut Vec<Mismatch>) {
    let at = header(reply);
    let kind = kind(reply);
    if kind.is_none_or(|v| v.0 != DELIVERY) {
        issues.push(error(
            kind.map_or(at, |v| v.1),
            "order.call",
            "expected delivery from a call order (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderInfo)",
        ));
    }
    let called = reply
        .order_info
        .as_deref()
        .and_then(|i| reference(i.at, i.rep_order.as_ref()));
    if number(source).is_none()
        || source
            .order_info
            .as_deref()
            .and_then(|i| i.part_no.as_deref())
            != called.map(|v| v.0)
    {
        issues.push(error(
            called.map_or(at, |v| v.1),
            "order.reference",
            super::REFERENCE,
        ));
    }
    if number(reply).is_none() {
        issues.push(error(
            at,
            "order.number",
            "missing delivery PartNo (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderInfo)",
        ));
    }
    compare_terms(&header_terms(source), &header_terms(reply), at, issues);
}

/// Compare a delivery with the call order it was placed against.
pub(crate) fn compare(source: &c::Order, reply: &c::Order) -> Vec<Mismatch> {
    const AMOUNT: &str = "invalid call quantity (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderItem/Qty)";
    const ITEM: &str = "delivery must reference an order item once (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderItem/RepOrder)";
    let mut issues = Vec::new();
    check_header(source, reply, &mut issues);
    if reply.order_item.is_empty() {
        issues.push(error(header(reply), "order.item", ITEM));
    }
    let mut lines: HashMap<_, _> = source
        .order_item
        .iter()
        .filter_map(|item| Some((id(item)?, item)))
        .collect();
    for line in &reply.order_item {
        let at = At::of(line.at);
        let key = reference(line.at, line.rep_order.as_ref());
        let Some(original) = key.and_then(|(id, _)| lines.remove(id)) else {
            issues.push(error(key.map_or(at, |v| v.1), "order.item", ITEM));
            continue;
        };
        compare_customers(
            std::iter::once(original),
            std::iter::once(line),
            at,
            &mut issues,
        );
        let limit = original.qty.as_ref().and_then(|q| q.value.as_ref());
        let quantity = line
            .qty
            .as_ref()
            .and_then(|q| Some((q.value.as_ref()?, At::of(q.at))));
        if quantity.is_none_or(|(q, _)| !super::reply::valid_decimal(q, 13) || !permitted(q, limit))
        {
            issues.push(error(
                quantity.map_or(at, |q| q.1),
                "order.quantity",
                AMOUNT,
            ));
        }
        compare_terms(&item_terms(original), &item_terms(line), at, &mut issues);
    }
    issues.sort_by_key(|e| e.offset);
    issues
}
