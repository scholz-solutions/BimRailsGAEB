use super::super::award::{child, text};
use super::{Node, item_customers, parse, scalar};
use crate::{
    Decimal, Diagnostic, Document,
    order::{
        Order,
        delivery::{Call, Delivery, Line, Terms, Value},
    },
};

fn field(node: Node<'_, '_>, name: &str) -> Option<(String, usize)> {
    let n = child(node, name)?;
    Some((scalar(n)?, n.range().start))
}

pub(in crate::translator) fn header(order: Node<'_, '_>) -> Call {
    let info = child(order, "OrderInfo").unwrap_or(order);
    Call {
        offset: info.range().start,
        kind: field(info, "CallOrder"),
        number: text(info, "PartNo").filter(|s| !s.trim().is_empty()),
    }
}

// GAEB tgOrderInfo and tgOrderItem. Numeric prices and quantities compare
// by value, while article numbers retain their leading zeroes.
fn terms(node: Node<'_, '_>) -> Terms {
    let mut terms = Terms::new();
    for child in node
        .children()
        .filter(|n| n.is_element() && n.tag_name().namespace() == node.tag_name().namespace())
    {
        let name = child.tag_name().name();
        let Some(value) = scalar(child) else { continue };
        let term = match name {
            "ArtNo" | "ArtNoID" | "SupplierArtNo" | "SupplierArtNoID" | "CustomerArtNo"
            | "CustumerArtNo" | "CatalogArtNo" | "CatalogNo" | "QU" | "AQU" | "OfferNo"
            | "InquiryNo" | "PriceChara" => Value::Text(value),
            "Cur" => Value::Currency(child.attribute("ISO").map(str::to_owned), value),
            "EAN" | "OfferPrice" | "NetPrice" | "PriceBasis" | "VAT" => Decimal::parse(&value)
                .map_or(Value::Text(value), |v| Value::Number(v.value().clone())),
            _ => continue,
        };
        terms.insert(name.to_owned(), (term, child.range().start));
    }
    terms
}

fn read(doc: &Document, source: bool) -> Result<Delivery, Diagnostic> {
    let profile = doc.identified()?;
    let xml = parse(doc)?;
    let ns = profile.namespace;
    let mut orders = xml
        .root_element()
        .children()
        .filter(|n| n.has_tag_name((ns, "Order")));
    let invalid = || {
        doc.at(
            0,
            "order.phase",
            "expected one X96 call order and delivery (GAEB 3.1 §7.1, 3.2–3.4 §9.1)".into(),
        )
    };
    let order = orders.next().ok_or_else(invalid)?;
    let header = header(order);
    if orders.next().is_some() || (source && !header.eligible()) {
        return Err(invalid());
    }
    let info = child(order, "OrderInfo").unwrap_or(order);
    let mut lines = vec![];
    for item in order
        .children()
        .filter(|n| n.has_tag_name((ns, "OrderItem")))
    {
        let offset = item.range().start;
        let reference = if source {
            item.attribute("ID")
                .map(|id| (id.trim().to_owned(), offset))
        } else {
            field(item, "RepOrder")
        };
        let key = Order {
            offset,
            reference,
            customers: item_customers(item, profile)?,
        };
        let quantity = field(item, "Qty").and_then(|(v, at)| Some((Decimal::parse(&v)?, at)));
        lines.push(Line {
            key,
            quantity,
            terms: terms(item),
        });
    }
    Ok(Delivery {
        header,
        reference: field(info, "RepOrder"),
        terms: terms(info),
        lines,
    })
}

pub(super) fn check(doc: &Document, reply: &Document) -> Result<Vec<Diagnostic>, Diagnostic> {
    Ok(read(doc, true)?
        .compare(&read(reply, false)?)
        .into_iter()
        .map(|m| reply.at(m.offset, m.code, m.message.into()))
        .collect())
}
