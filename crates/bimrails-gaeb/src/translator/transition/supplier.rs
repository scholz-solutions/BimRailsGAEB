use super::{Diagnostic, Node, Shape, Step, Writer, member, scalar};
use crate::rules::order::{CALL, Observation};
use crate::{
    OrderReply,
    order::{
        Mismatch,
        reply::{Exchange, Reply},
    },
};

impl<'a> Writer<'a> {
    pub(super) fn supply(
        &mut self,
        root: Node<'_, '_>,
        exchange: Exchange,
        data: &'a OrderReply,
    ) -> Result<(), Diagnostic> {
        let ns = self.source.identified()?.namespace;
        let orders = root.children().filter(|o| o.has_tag_name((ns, "Order")));
        if self.data.boq_id.is_some() || (data.number.is_some() && orders.clone().count() != 1) {
            return Err(self.source.at(
                root.range().start,
                "phase.input",
                "ambiguous or unrelated order data".into(),
            ));
        }
        let lines = orders
            .flat_map(|order| order.children())
            .filter(|n| n.has_tag_name((ns, "OrderItem")))
            .map(|n| (n.range().start, n.attribute("ID").map(str::trim)));
        let reply = Reply { exchange, data };
        let diagnostic = |m: Mismatch| self.source.at(m.offset, m.code, m.message.into());
        let open = reply.validate(lines).map_err(diagnostic)?;
        self.open.extend(open.into_iter().map(diagnostic));
        self.order = Some(reply);
        Ok(())
    }

    pub(super) fn order_header(&mut self, node: Node<'_, '_>, shape: Shape) {
        let Some(reply) = &self.order else { return };
        super::field(&mut self.xml, "DP", self.route.target);
        let Some(number) = &reply.data.number else {
            return;
        };
        if member(node, "OrderInfo").is_none() {
            if shape
                .child("OrderInfo")
                .is_some_and(|info| info.required().any(|tag| tag == "Inquiry"))
            {
                self.open.push(self.source.at(
                    node.range().start,
                    "phase.required",
                    "missing OrderInfo/Inquiry".into(),
                ));
            }
            self.xml.push_str("<OrderInfo>");
            super::field(&mut self.xml, reply.exchange.number, number);
            self.xml.push_str("</OrderInfo>");
        }
    }

    pub(super) fn order_fields<'b>(
        &self,
        node: Node<'b, 'b>,
        shape: Shape,
        stack: &mut Vec<Step<'b>>,
    ) {
        let Some(reply) = &self.order else { return };
        let info = node.tag_name().name() == "OrderInfo";
        let id = node.attribute("ID").unwrap_or_default().trim();
        let values = if info {
            vec![(reply.exchange.number, reply.data.number.as_deref())]
        } else {
            item_values(reply, id)
        };
        let Some(ns) = node.tag_name().namespace() else {
            return;
        };
        for (tag, kind) in shape.elements().rev() {
            if let Some((_, text)) = values.iter().find(|(name, _)| *name == tag) {
                if let Some(value) = text {
                    stack.push(Step::Field(tag, (*value).to_owned()));
                }
                continue;
            }
            for child in node.children().rev().filter(|c| c.has_tag_name((ns, tag))) {
                if tag == "CallOrder"
                    && CALL.rejects(self.target.profile, &Observation::CallPermitted)
                    && scalar(child).as_deref() == Some("V")
                {
                    continue;
                }
                stack.push(Step::Start(child, kind));
            }
        }
    }
}

fn item_values<'a>(reply: &'a Reply<'_>, id: &str) -> Vec<(&'static str, Option<&'a str>)> {
    let price = reply.data.prices.get(id);
    let unavailable = reply.data.unavailable.contains(id);
    let mut values = vec![];
    if unavailable || reply.exchange.quote {
        values.push(("DeliveryChara", unavailable.then_some("no supply")));
    }
    if reply.exchange.quote || unavailable || price.is_some() {
        values.extend([
            (
                "OfferPrice",
                price
                    .and_then(|p| p.offer_price.as_ref())
                    .map(crate::Decimal::lexical),
            ),
            (
                "NetPrice",
                price
                    .and_then(|p| p.net_price.as_ref())
                    .map(crate::Decimal::lexical),
            ),
            (
                "PriceBasis",
                price
                    .and_then(|p| p.price_basis.as_ref())
                    .map(crate::Decimal::lexical),
            ),
        ]);
    }
    values
}
