//! Reads X96 call orders and their terms to compare a delivery or purchase with its source.
//! GAEB 3.1 §§4.3, 7.1, 3.2–3.4 §§3.3, 9.1.

use super::{Node, field, scalar};
use crate::{
    Decimal, Diagnostic, Document,
    order::{
        Order,
        delivery::{Call, Term, Terms, Value},
    },
};

pub(super) fn header(info: Node<'_, '_>) -> Call {
    let number = field(info, "PartNo");
    Call {
        offset: info.range().start,
        kind: field(info, "CallOrder"),
        number_at: number.as_ref().map_or(info.range().start, |n| n.1),
        number: number.map(|n| n.0),
    }
}

// GAEB tgOrderInfo and tgOrderItem. Numeric prices and quantities compare
// by value, while article numbers retain their leading zeroes.
pub(super) fn terms(node: Node<'_, '_>, profile: crate::Profile) -> Result<Terms, Diagnostic> {
    let mut terms = Terms::new();
    for child in node
        .children()
        .filter(|n| n.is_element() && n.tag_name().namespace() == node.tag_name().namespace())
    {
        let term = match child.tag_name().name() {
            "ArtNo" => Term::Article,
            "ArtNoID" => Term::ArticleId,
            "SupplierArtNo" => Term::SupplierArticle,
            "SupplierArtNoID" => Term::SupplierArticleId,
            tag if tag == profile.version.translator().order.article => Term::CustomerArticle,
            "CatalogArtNo" => Term::CatalogArticle,
            "CatalogNo" => Term::Catalog,
            "QU" => Term::Unit,
            "AQU" => Term::AlternativeUnit,
            "OfferNo" => Term::Offer,
            "InquiryNo" => Term::Inquiry,
            "PriceChara" => Term::PriceType,
            "Cur" => Term::Currency,
            "EAN" => Term::Ean,
            "OfferPrice" => Term::OfferPrice,
            "NetPrice" => Term::NetPrice,
            "PriceBasis" => Term::PriceBasis,
            "VAT" => Term::Vat,
            _ => continue,
        };
        let value = scalar(child).ok_or_else(|| {
            super::super::error(
                child,
                "order.terms",
                "expected a scalar order term (GAEB tgOrderItem)",
            )
        })?;
        let value = match term {
            Term::Currency => Value::Currency(child.attribute("ISO").map(str::to_owned), value),
            Term::Ean | Term::OfferPrice | Term::NetPrice | Term::PriceBasis | Term::Vat => {
                let number = Decimal::parse(&value).ok_or_else(|| {
                    super::super::error(
                        child,
                        "order.terms",
                        "invalid numerical term (GAEB tgOrderItem)",
                    )
                })?;
                Value::Number(number.value().clone())
            }
            _ => Value::Text(value),
        };
        terms.insert(term, (value, child.range().start));
    }
    Ok(terms)
}

fn read(doc: &Document, source: bool) -> Result<&Order, Diagnostic> {
    let orders = &crate::Translated::<crate::Order>::try_from(doc)?
        .data
        .orders;
    if let [order] = orders.as_slice()
        && (!source || order.header.eligible())
    {
        return Ok(order);
    }
    Err(Diagnostic::unlocated(
        "order.phase",
        "expected one X96 call order and delivery (GAEB 3.1 §7.1, 3.2–3.4 §9.1)",
    ))
}

// GAEB 3.1 §§4.3, 7.1, 3.2–3.4 §§3.3, 9.1: an X96 placed on one X94 quotation.
pub(super) fn check_purchase(
    doc: &Document,
    reply: &Document,
) -> Result<Vec<Diagnostic>, crate::Error> {
    let single = |doc| match crate::Translated::<crate::Order>::try_from(doc)?
        .data
        .orders
        .as_slice()
    {
        [order] => Ok(order),
        _ => Err(Diagnostic::unlocated(
            "order.phase",
            "expected one X94 quotation and one X96 order (GAEB 3.1 §7.1, 3.2–3.4 §9.1)",
        )),
    };
    Ok(single(doc)?
        .compare_purchase(single(reply)?)
        .into_iter()
        .map(|m| reply.located(m.offset, m.code, m.message.into()))
        .collect())
}

pub(super) fn check(doc: &Document, reply: &Document) -> Result<Vec<Diagnostic>, crate::Error> {
    Ok(read(doc, true)?
        .compare_delivery(read(reply, false)?)
        .into_iter()
        .map(|m| reply.located(m.offset, m.code, m.message.into()))
        .collect())
}
