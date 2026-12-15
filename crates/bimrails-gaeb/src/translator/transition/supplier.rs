use super::{Diagnostic, Node, Shape, Step, Writer, member, scalar};
use crate::rules::order::{CALL, Observation};
use crate::{
    OrderReply, Purchase,
    order::{
        Mismatch,
        purchase::Line,
        reply::{Exchange, Reply},
    },
};

pub(super) enum Preparation<'a> {
    Supplier(Reply<'a>),
    Purchase(&'a Purchase, std::collections::HashSet<usize>),
}

impl Preparation<'_> {
    pub(super) fn omits(&self, offset: usize) -> bool {
        matches!(self, Self::Purchase(_, omit) if omit.contains(&offset))
    }

    fn header(&self) -> Vec<(&'static str, Option<&str>)> {
        match self {
            Self::Purchase(purchase, _) => vec![
                ("CallOrder", purchase.call_order.as_deref()),
                ("PartNo", purchase.number.as_deref()),
                ("OrderConfNo", None),
            ],
            Self::Supplier(reply) => vec![(reply.exchange.number, reply.data.number.as_deref())],
        }
    }

    fn item(&self, id: &str) -> Vec<(&'static str, Option<&str>)> {
        match self {
            Self::Purchase(purchase, _) => {
                let mut fields = vec![("DeliveryChara", None)];
                if let Some(qty) = purchase.quantities.as_ref().and_then(|m| m.get(id)) {
                    fields.push(("Qty", Some(qty.lexical())));
                }
                fields
            }
            Self::Supplier(reply) => item_values(reply, id),
        }
    }
}

impl<'a> Writer<'a> {
    pub(super) fn buy(
        &mut self,
        root: Node<'_, '_>,
        purchase: &'a Purchase,
    ) -> Result<(), Diagnostic> {
        let ns = self.source.identified()?.namespace;
        let orders = root.children().filter(|o| o.has_tag_name((ns, "Order")));
        if self.data.boq_id.is_some() || orders.clone().count() != 1 {
            return Err(self.source.at(
                root.range().start,
                "phase.input",
                "ambiguous or unrelated order data".into(),
            ));
        }
        let lines = orders
            .flat_map(|order| order.children())
            .filter(|n| n.has_tag_name((ns, "OrderItem")))
            .map(|n| Line {
                offset: n.range().start,
                id: n.attribute("ID").map(str::trim),
                delivery: member(n, "DeliveryChara").and_then(scalar),
                character: member(n, "ItemChara").and_then(scalar),
                quantity: member(n, "Qty").is_some(),
            });
        let diagnostic = |m: Mismatch| self.source.at(m.offset, m.code, m.message.into());
        let selected = purchase.select(lines).map_err(diagnostic)?;
        self.open.extend(selected.open.into_iter().map(diagnostic));
        self.order = Some(Preparation::Purchase(purchase, selected.omit));
        Ok(())
    }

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
        self.order = Some(Preparation::Supplier(reply));
        Ok(())
    }

    pub(super) fn order_header(&mut self, node: Node<'_, '_>, shape: Shape) {
        super::field(&mut self.xml, "DP", self.route.target);
        if member(node, "OrderInfo").is_some() {
            return;
        }
        let Some(order) = &self.order else { return };
        let fields = order.header();
        if fields.iter().all(|(_, value)| value.is_none()) {
            return;
        }
        if let Some(info) = shape.child("OrderInfo") {
            for missing in info.required() {
                self.open.push(self.source.at(
                    node.range().start,
                    "phase.required",
                    format!("missing OrderInfo/{missing}"),
                ));
            }
        }
        self.xml.push_str("<OrderInfo>");
        for (tag, value) in fields {
            if let Some(value) = value {
                super::field(&mut self.xml, tag, value);
            }
        }
        self.xml.push_str("</OrderInfo>");
    }

    pub(super) fn order_fields<'b>(
        &self,
        node: Node<'b, 'b>,
        shape: Shape,
        stack: &mut Vec<Step<'b>>,
    ) {
        let info = node.tag_name().name() == "OrderInfo";
        let id = node.attribute("ID").unwrap_or_default().trim();
        let Some(order) = &self.order else { return };
        let values = if info { order.header() } else { order.item(id) };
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
