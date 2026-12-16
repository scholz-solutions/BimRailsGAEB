//! Call orders and the checks on a `COfromCO` delivery placed against one.
//! Implements GAEB 3.1 §§4.3, 7.1 and 3.2–3.4 §§3.3, 9.1.

use super::{Mismatch, Order, compare_customers, error};
use crate::Decimal;
use std::collections::{BTreeMap, HashMap};

// GAEB 3.1 §§4.3, 7.1 and 3.2–3.4 §§3.3, 9.1, tgOrderInfo/CallOrder.
pub(crate) const DELIVERY: &str = "COfromCO";

#[derive(Debug)]
pub(crate) struct Call {
    pub offset: usize,
    pub kind: Option<(String, usize)>,
    pub number: Option<String>,
    pub number_at: usize,
}

impl Call {
    pub(crate) fn provided_number(&self) -> Option<&str> {
        self.number.as_deref().filter(|s| !s.trim().is_empty())
    }

    pub(crate) fn eligible(&self) -> bool {
        matches!(
            self.kind.as_ref().map(|v| v.0.as_str()),
            Some("CO" | "CreateCOfromOffer")
        )
    }
}

// A call may request a partial delivery. Prior deliveries are not in the X96 pair.
pub(super) fn permitted(amount: &Decimal, ordered: Option<&Decimal>) -> bool {
    amount.value() > &bigdecimal::BigDecimal::from(0)
        && ordered.is_none_or(|limit| amount.value() <= limit.value())
}

#[derive(Debug, PartialEq)]
pub(crate) enum Value {
    Text(String),
    Currency(Option<String>, String),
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

pub(crate) type Terms = BTreeMap<Term, (Value, usize)>;

pub(super) fn compare_terms(
    source: &Terms,
    target: &Terms,
    offset: usize,
    issues: &mut Vec<Mismatch>,
) {
    const TERMS: &str = "delivery must retain the order terms (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderInfo and tgOrderItem)";
    for (name, (value, at)) in target {
        if source.get(name).is_none_or(|(v, _)| v != value) {
            issues.push(error(*at, "order.terms", TERMS));
        }
    }
    for _ in source.keys().filter(|name| !target.contains_key(*name)) {
        issues.push(error(offset, "order.terms", TERMS));
    }
}

impl Order {
    fn check_header(&self, reply: &Self, issues: &mut Vec<Mismatch>) {
        let header = &reply.header;
        if header.kind.as_ref().is_none_or(|v| v.0 != DELIVERY) {
            issues.push(error(
                header.kind.as_ref().map_or(header.offset, |v| v.1),
                "order.call",
                "expected delivery from a call order (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderInfo)",
            ));
        }
        if self.header.provided_number().is_none()
            || self.header.number.as_ref() != reply.reference.as_ref().map(|v| &v.0)
        {
            issues.push(error(
                reply.reference.as_ref().map_or(header.offset, |v| v.1),
                "order.reference",
                super::REFERENCE,
            ));
        }
        if header.provided_number().is_none() {
            issues.push(error(
                header.offset,
                "order.number",
                "missing delivery PartNo (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderInfo)",
            ));
        }
        compare_terms(&self.terms, &reply.terms, header.offset, issues);
    }

    pub(crate) fn compare_delivery(&self, reply: &Self) -> Vec<Mismatch> {
        const AMOUNT: &str = "invalid call quantity (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderItem/Qty)";
        const ITEM: &str = "delivery must reference an order item once (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderItem/RepOrder)";
        let mut issues = Vec::new();
        self.check_header(reply, &mut issues);
        if reply.lines.is_empty() {
            issues.push(error(reply.header.offset, "order.item", ITEM));
        }
        let mut source: HashMap<_, _> = self
            .lines
            .iter()
            .filter_map(|line| Some((line.id.as_ref()?, line)))
            .collect();
        for line in &reply.lines {
            let at = line.offset;
            let key = line.reference.as_ref();
            let Some(original) = key.and_then(|(id, _)| source.remove(id)) else {
                issues.push(error(key.map_or(at, |v| v.1), "order.item", ITEM));
                continue;
            };
            compare_customers(
                original.customers.iter(),
                line.customers.iter(),
                at,
                &mut issues,
            );
            let limit = original.quantity.as_ref().map(|q| &q.0);
            if line
                .quantity
                .as_ref()
                .is_none_or(|(q, _)| !super::reply::valid_decimal(q, 13) || !permitted(q, limit))
            {
                issues.push(error(
                    line.quantity.as_ref().map_or(at, |q| q.1),
                    "order.quantity",
                    AMOUNT,
                ));
            }
            compare_terms(&original.terms, &line.terms, at, &mut issues);
        }
        issues.sort_by_key(|e| e.offset);
        issues
    }
}
