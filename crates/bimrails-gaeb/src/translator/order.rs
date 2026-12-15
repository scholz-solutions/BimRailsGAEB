pub(super) mod delivery;
use super::{Node, parse, scalar};
use crate::{
    Diagnostic, Document,
    order::{self, Customer, Order},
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

fn item_customers(
    item: Node<'_, '_>,
    profile: crate::Profile,
) -> Result<Vec<(Customer, usize)>, Diagnostic> {
    let ns = profile.namespace;
    let mut customers = vec![];
    // The spelling changed in tgRefItems between 3.1 and 3.2.
    let (number, sub) = if profile.version == "3.1" {
        ("Costumer", "CostumerSubNo")
    } else {
        ("Customer", "CustomerSubNo")
    };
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

impl Document {
    fn orders(&self, field: &str) -> Result<Vec<Order>, Diagnostic> {
        let profile = self.identified()?;
        let ns = profile.namespace;
        let xml = parse(self)?;
        let mut orders = vec![];
        for order in xml
            .root_element()
            .children()
            .filter(|n| n.has_tag_name((ns, "Order")))
        {
            let reference = order
                .children()
                .filter(|n| n.has_tag_name((ns, "OrderInfo")))
                .flat_map(|info| info.children())
                .find(|n| n.has_tag_name((ns, field)))
                .and_then(|n| Some((scalar(n)?, n.range().start)));
            let mut customers = vec![];
            for item in order
                .children()
                .filter(|n| n.has_tag_name((ns, "OrderItem")))
            {
                customers.extend(item_customers(item, profile)?);
            }
            orders.push(Order {
                offset: order.range().start,
                reference,
                customers,
            });
        }
        Ok(orders)
    }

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
        let field = exchange.reference;
        Ok(order::compare(&self.orders(field)?, &reply.orders(field)?)
            .into_iter()
            .map(|e| reply.at(e.offset, e.code, e.message.into()))
            .collect())
    }
}
