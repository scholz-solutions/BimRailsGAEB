//! Selection of X83 supplier articles for an X93 project inquiry.
//! Implements GAEB 3.1 §7 and 3.2–3.4 §9.

use super::Mismatch;
use crate::Decimal;
use std::collections::{BTreeMap, HashSet};

/// Project inquiry for selected X83 supplier articles (GAEB 3.1 §7, 3.2–3.4 §9).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Inquiry {
    /// Customer's optional inquiry number.
    pub number: Option<String>,
    /// Selection by item ID and zero-based index in `Product/Article`.
    /// Selection confirms `ArtNo` identifies the supplier's article. None requests
    /// the exact article quantity. A supplied quantity uses the article's unit.
    pub articles: BTreeMap<(String, usize), Option<Decimal>>,
}

pub(crate) struct Article {
    pub key: (String, usize),
    pub offset: usize,
    pub number: Option<String>,
    pub quantity: Option<Decimal>,
    pub unit: Option<String>,
}

#[derive(Default)]
pub(crate) struct Selection {
    pub materials: Vec<Article>,
    pub open: Vec<Mismatch>,
}

fn error(offset: impl Into<crate::At>, code: &'static str, message: &'static str) -> Mismatch {
    Mismatch {
        offset: Some(offset.into()),
        code,
        message,
        source: None,
    }
}

impl Inquiry {
    // GAEB tgArticle, tgOrderInfo/InquiryNo, tgOrderItem. Article quantities
    // have three decimal places, supplier quantities only two.
    pub(crate) fn select(
        &self,
        articles: impl Iterator<Item = Article>,
    ) -> Result<Selection, Mismatch> {
        if self.number.as_ref().is_some_and(|s| s.chars().count() > 15) {
            return Err(error(
                0,
                "phase.number",
                "InquiryNo exceeds 15 characters (GAEB tgOrderInfo)",
            ));
        }
        let mut selection = Selection::default();
        let mut seen = HashSet::new();
        for mut article in articles {
            let Some((key, quantity)) = self.articles.get_key_value(&article.key) else {
                continue;
            };
            let at = article.offset;
            if !seen.insert(key) {
                return Err(error(
                    at,
                    "phase.id",
                    "ambiguous supplier article (GAEB tgItem/ID)",
                ));
            }
            if let Some(q) = quantity {
                if !q.fits(13, 2) {
                    return Err(error(
                        at,
                        "phase.quantity",
                        "quantity outside GAEB tgDecimal_13_2",
                    ));
                }
                article.quantity = Some(q.clone());
            }
            if article.number.is_none() {
                selection.open.push(error(
                    at,
                    "phase.article",
                    "missing supplier number (GAEB tgOrderItem/ArtNo)",
                ));
            }
            if article.quantity.as_ref().is_none_or(|q| !q.fits(13, 2)) {
                article.quantity = None;
                selection.open.push(error(
                    at,
                    "phase.quantity",
                    "missing exact inquiry quantity (GAEB tgOrderItem/Qty)",
                ));
            }
            if article.unit.is_none() {
                selection.open.push(error(
                    at,
                    "phase.unit",
                    "missing article unit (GAEB tgOrderItem/QU)",
                ));
            }
            selection.materials.push(article);
        }
        if seen.len() != self.articles.len() {
            return Err(error(
                0,
                "phase.id",
                "unknown supplier article (GAEB tgItem/Product/Article)",
            ));
        }
        if seen.is_empty() {
            selection.open.push(error(
                0,
                "phase.items",
                "no material selected (GAEB 3.1 §4.3, 3.2–3.4 §3.3, X93)",
            ));
        }
        Ok(selection)
    }
}
