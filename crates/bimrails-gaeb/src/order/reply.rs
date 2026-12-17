//! Supplier prices and declined items for an X94 quotation or an X97 order confirmation.
//! The caller keys each entry by the customer's `OrderItem` ID.

use super::Mismatch;
use crate::Decimal;
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// Supplier input keyed by the customer's order item IDs.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
#[non_exhaustive]
pub struct OrderReply {
    /// Offer or confirmation number.
    pub number: Option<String>,
    /// New prices. A confirmation retains any omitted price fields.
    pub prices: BTreeMap<String, OrderPrice>,
    /// Items the supplier explicitly cannot deliver.
    pub unavailable: BTreeSet<String>,
}

/// Supplier prices in the document currency (GAEB tgOrderItem).
#[derive(Debug, Clone, Default, Eq, PartialEq, Hash)]
#[non_exhaustive]
pub struct OrderPrice {
    /// Net unit price.
    pub net_price: Option<Decimal>,
    /// Reference quantity for the price.
    pub price_basis: Option<Decimal>,
    /// Gross offer price.
    pub offer_price: Option<Decimal>,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum Exchange {
    Quotation,
    Confirmation,
}

pub(crate) struct Reply<'a> {
    pub exchange: Exchange,
    pub data: &'a OrderReply,
}

pub(super) fn valid_decimal(amount: &Decimal, digits: usize) -> bool {
    amount.fits(digits, 2)
}

impl Reply<'_> {
    pub(crate) fn validate<'a>(
        &self,
        lines: impl Iterator<Item = (usize, Option<&'a str>)>,
    ) -> Result<Vec<Mismatch>, Mismatch> {
        let mut ids = HashSet::new();
        let mut open = vec![];
        if self
            .data
            .number
            .as_ref()
            .is_some_and(|n| n.chars().count() > 15)
        {
            return Err(Mismatch {
                offset: None,
                code: "phase.number",
                message: "supplier number exceeds 15 characters (GAEB tgOrderInfo)",
                source: None,
            });
        }
        for (offset, id) in lines {
            let Some(id) = id.filter(|k| !k.is_empty() && ids.insert(*k)) else {
                return Err(Mismatch {
                    offset: Some(offset.into()),
                    code: "phase.id",
                    message: "missing or ambiguous OrderItem ID (GAEB tgOrderItem 1)",
                    source: None,
                });
            };
            if let Some(issue) = self.line(offset, id)? {
                open.push(issue);
            }
        }
        for id in self.data.prices.keys().chain(&self.data.unavailable) {
            if !ids.contains(id.as_str()) {
                return Err(Mismatch {
                    offset: None,
                    code: "phase.id",
                    message: "unknown OrderItem ID (GAEB tgOrderItem 1)",
                    source: None,
                });
            }
        }
        Ok(open)
    }

    fn line(&self, offset: usize, id: &str) -> Result<Option<Mismatch>, Mismatch> {
        let price = self.data.prices.get(id);
        let absent = self.data.unavailable.contains(id);
        if absent && price.is_some() {
            return Err(Mismatch {
                offset: Some(offset.into()),
                code: "phase.input",
                message: "conflicting price and no supply (GAEB tgOrderItem/DeliveryChara)",
                source: None,
            });
        }
        if let Some(p) = price {
            if [&p.offer_price, &p.net_price, &p.price_basis]
                .into_iter()
                .flatten()
                .any(|v| !valid_decimal(v, 10))
            {
                return Err(Mismatch {
                    offset: Some(offset.into()),
                    code: "phase.price",
                    message: "price outside GAEB tgDecimal_10_2",
                    source: None,
                });
            }
            if p.offer_price.is_some() || p.net_price.is_some() {
                return Ok(None);
            }
        }
        // The schema allows an unpriced line. Keep it open unless the
        // supplier has explicitly declined delivery.
        Ok(
            (!absent && self.exchange == Exchange::Quotation).then_some(Mismatch {
                offset: Some(offset.into()),
                code: "phase.price",
                message: "missing supplier price (GAEB 3.1 §4.3, 3.2–3.4 §3.3, X94)",
                source: None,
            }),
        )
    }
}
