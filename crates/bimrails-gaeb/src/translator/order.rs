mod delivery;
use super::{
    Node,
    fields::{child, text},
    scalar,
};
use crate::{
    Decimal, Diagnostic, Document, Profile,
    order::{Customer, Line, Order, OrderDocument},
};

use crate::rules::order::Observation;

pub(super) fn observe(root: Node<'_, '_>, profile: crate::Profile) -> Vec<(usize, Observation)> {
    if profile.family != "Order" {
        return vec![];
    }
    let ns = profile.namespace;
    root.children()
        .filter(|n| n.has_tag_name((ns, "Order")))
        .flat_map(|order| order.children())
        .filter(|n| n.has_tag_name((ns, "OrderInfo")) || n.has_tag_name((ns, "OrderItem")))
        .flat_map(|part| part.children())
        .filter_map(|node| {
            let value = if node.has_tag_name((ns, "DeliveryChara")) {
                Observation::Delivery
            } else if node.has_tag_name((ns, "CallOrder")) && scalar(node).as_deref() == Some("V") {
                Observation::CallPermitted
            } else {
                return None;
            };
            Some((node.range().start, value))
        })
        .collect()
}

// Order tgOrder, tgOrderItem and tgRefItems changed spellings in 3.2.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct CustomerField(&'static str, &'static str);

impl CustomerField {
    const INFO: Self = Self("CostumerInfo", "CustomerInfo");
    const ARTICLE: Self = Self("CustumerArtNo", "CustomerArtNo");
    const NUMBER: Self = Self("Costumer", "Customer");
    const SUB_NUMBER: Self = Self("CostumerSubNo", "CustomerSubNo");

    pub(super) fn read(name: &str) -> Option<Self> {
        [Self::INFO, Self::ARTICLE, Self::NUMBER, Self::SUB_NUMBER]
            .into_iter()
            .find(|field| name == field.0 || name == field.1)
    }

    pub(super) fn tag(self, version: crate::Version) -> &'static str {
        if version == crate::Version::V31 {
            self.0
        } else {
            self.1
        }
    }
}

fn item_customers(
    item: Node<'_, '_>,
    profile: crate::Profile,
) -> Result<Vec<(Customer, usize)>, Diagnostic> {
    let ns = profile.namespace;
    let mut customers = vec![];
    let number = CustomerField::NUMBER.tag(profile.version);
    let sub = CustomerField::SUB_NUMBER.tag(profile.version);
    for n in item
        .children()
        .filter(|n| n.has_tag_name((ns, "RefItems")))
        .flat_map(|refs| refs.children())
        .filter(|n| n.has_tag_name((ns, number)))
    {
        let suffix = n
            .next_siblings()
            .skip(1)
            .find(Node::is_element)
            .filter(|v| v.has_tag_name((ns, sub)))
            .and_then(scalar);
        let id =
            scalar(n).ok_or_else(|| super::error(n, "order.customer", "malformed customer OZ"))?;
        customers.push((
            Customer {
                number: id,
                sub: suffix,
            },
            n.range().start,
        ));
    }
    Ok(customers)
}

fn field(node: Node<'_, '_>, name: &str) -> Option<(String, usize)> {
    let n = child(node, name)?;
    Some((scalar(n)?, n.range().start))
}

pub(super) fn project(root: Node<'_, '_>, profile: Profile) -> Result<OrderDocument, Diagnostic> {
    let ns = profile.namespace;
    let mut orders = vec![];
    for order in root.children().filter(|n| n.has_tag_name((ns, "Order"))) {
        let info = child(order, "OrderInfo").unwrap_or(order);
        let mut lines = vec![];
        for item in order
            .children()
            .filter(|n| n.has_tag_name((ns, "OrderItem")))
        {
            let quantity = child(item, "Qty")
                .map(|n| {
                    scalar(n)
                        .as_deref()
                        .and_then(Decimal::parse)
                        .map(|amount| (amount, n.range().start))
                        .ok_or_else(|| {
                            super::error(
                                n,
                                "order.quantity",
                                "invalid quantity (GAEB tgOrderItem/Qty)",
                            )
                        })
                })
                .transpose()?;
            lines.push(Line {
                offset: item.range().start,
                id: item.attribute("ID").map(|id| id.trim().to_owned()),
                reference: field(item, "RepOrder"),
                customers: item_customers(item, profile)?,
                quantity,
                character: text(item, "ItemChara"),
                delivery: text(item, "DeliveryChara"),
                terms: delivery::terms(item)?,
            });
        }
        orders.push(Order {
            offset: order.range().start,
            header: delivery::header(info),
            reference: field(info, "RepOrder"),
            terms: delivery::terms(info)?,
            lines,
        });
    }
    Ok(OrderDocument { orders })
}

impl Document {
    /// Check X93/X94 and X96/X97 references or an X96 delivery against its call order.
    ///
    /// # Errors
    /// Requires an identifiable request and the matching response phase.
    pub fn check_order(&self, reply: &Self) -> Result<Vec<Diagnostic>, Diagnostic> {
        let target = reply.identified()?.phase;
        let source = self.identified()?.phase;
        if source == target
            && crate::transition::find(source, target).is_some_and(|route| {
                matches!(route.strategy, crate::transition::Strategy::Purchase)
            })
        {
            return delivery::check(self, reply);
        }
        let (_, exchange) = crate::transition::supplier(source)
            .filter(|(phase, _)| *phase == target)
            .ok_or_else(|| {
                reply.at(
                    0,
                    "order.phase",
                    "expected X93/X94, X96/X96 or X96/X97 (GAEB 3.1 §7.1, 3.2–3.4 §9.1)".into(),
                )
            })?;
        Ok(self
            .order_model()?
            .compare(reply.order_model()?, exchange)
            .into_iter()
            .map(|e| reply.at(e.offset, e.code, e.message.into()))
            .collect())
    }
}
