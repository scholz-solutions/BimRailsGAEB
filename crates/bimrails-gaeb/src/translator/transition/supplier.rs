//! Order exchanges X93 to X94 and X96 to X97, and purchases or deliveries from X94 or X96 to X96.
use super::Diagnostic;
use crate::rules::order::{CALL, Observation};
use crate::{
    OrderReply, Purchase,
    order::{
        Mismatch,
        delivery::DELIVERY,
        reply::{Exchange, Reply},
    },
};

/// A call order that a delivery is called off.
#[derive(Clone, Copy)]
pub(super) struct Called<'a> {
    /// Its `PartNo`, if it has one.
    number: Option<&'a str>,
}

pub(super) enum Preparation<'a> {
    Supplier(Reply<'a>),
    // The purchase, the lines it leaves out, and for a delivery called off
    // a call order that order.
    Purchase(
        &'a Purchase,
        std::collections::HashSet<usize>,
        Option<Called<'a>>,
    ),
}

impl Preparation<'_> {
    pub(super) fn omits(&self, offset: usize) -> bool {
        matches!(self, Self::Purchase(_, omit, _) if omit.contains(&offset))
    }

    fn header(&self) -> Vec<(&'static str, Option<&str>)> {
        match self {
            Self::Purchase(purchase, _, Some(base)) => vec![
                ("CallOrder", Some(DELIVERY)),
                ("RepOrder", base.number),
                (
                    "PartNo",
                    purchase.number.as_deref().filter(|v| !v.trim().is_empty()),
                ),
                ("OrderConfNo", None),
            ],
            Self::Purchase(purchase, _, None) => vec![
                ("CallOrder", purchase.call_order.as_deref()),
                ("PartNo", purchase.number.as_deref()),
                ("OrderConfNo", None),
            ],
            Self::Supplier(reply) => {
                let number = match reply.exchange {
                    Exchange::Quotation => "OfferNo",
                    Exchange::Confirmation => "OrderConfNo",
                };
                vec![(number, reply.data.number.as_deref())]
            }
        }
    }

    fn item<'a>(&'a self, id: &'a str) -> Vec<(&'static str, Option<&'a str>)> {
        match self {
            Self::Purchase(purchase, _, base) => {
                let mut fields = vec![("DeliveryChara", None)];
                if base.is_some() {
                    fields.push(("RepOrder", Some(id)));
                }
                if let Some(qty) = purchase.quantities.as_ref().and_then(|m| m.get(id)) {
                    fields.push(("Qty", Some(qty.lexical())));
                }
                fields
            }
            Self::Supplier(reply) => item_values(reply, id),
        }
    }
}

fn item_values<'a>(reply: &'a Reply<'_>, id: &str) -> Vec<(&'static str, Option<&'a str>)> {
    let price = reply.data.prices.get(id);
    let unavailable = reply.data.unavailable.contains(id);
    let mut values = vec![];
    let replace = unavailable || reply.exchange == Exchange::Quotation;
    if replace {
        values.push(("DeliveryChara", unavailable.then_some("no supply")));
    }
    // X96→X97 (GAEB 3.1 §7.1, 3.2–3.4 §9.1, tgOrderItem). A revised
    // NetPrice alone still refers to the order's original PriceBasis.
    for (name, value) in [
        ("OfferPrice", price.and_then(|p| p.offer_price.as_ref())),
        ("NetPrice", price.and_then(|p| p.net_price.as_ref())),
        ("PriceBasis", price.and_then(|p| p.price_basis.as_ref())),
    ] {
        if replace || value.is_some() {
            values.push((name, value.map(crate::Decimal::lexical)));
        }
    }
    values
}

// --- On the central model ----------------------------------------------------

// tgOrderInfo with the fields the exchange states. A call permission (V)
// that the target phase rejects goes.
fn state_header(
    order: &mut c::Order,
    header: &[(&'static str, Option<&str>)],
    call_rejected: bool,
) {
    match order.order_info.as_deref_mut() {
        Some(info) => {
            for &(tag, value) in header {
                c::ElementMut::OrderInfo(info).set(tag, value);
            }
            if call_rejected
                && !header.iter().any(|(tag, _)| *tag == "CallOrder")
                && info.call_order.as_deref().map(str::trim) == Some("V")
            {
                info.call_order = None;
            }
        }
        None if header.iter().any(|(_, value)| value.is_some()) => {
            let mut info = c::OrderInfo::default();
            for &(tag, value) in header {
                c::ElementMut::OrderInfo(&mut info).set(tag, value);
            }
            order.order_info = Some(Box::new(info));
        }
        None => {}
    }
}

// tgOrderItem with the fields the exchange states for it.
fn state_item(item: &mut c::OrderItem, preparation: &Preparation<'_>) {
    let id = item.id.clone().unwrap_or_default();
    for (tag, value) in preparation.item(id.trim()) {
        if tag == "Qty" {
            item.qty = value.map(|v| {
                Box::new(c::OrderItemQty {
                    value: crate::Decimal::parse(v),
                    ..Default::default()
                })
            });
        } else {
            c::ElementMut::OrderItem(item).set(tag, value);
        }
    }
}

use super::derive::Derive;
use crate::generated::central as c;
use crate::translator::Document;

impl Document {
    fn order_data(
        &self,
        boq_id: Option<&str>,
        single: bool,
    ) -> Result<Option<&c::Order>, Diagnostic> {
        let order = crate::translator::order::order(self)?;
        if boq_id.is_some() || (single && order.is_none()) {
            let root = self
                .central()
                .map_or_else(Default::default, |r| r.element().1.at());
            return Err(self.at(
                crate::At::of(root),
                "phase.input",
                "ambiguous or unrelated order data".into(),
            ));
        }
        Ok(order)
    }

    // GAEB 3.2–3.4 §§9.1–9.3: the X96 purchase or delivery call of an X94 or X96.
    pub(super) fn purchase(
        &self,
        route: &'static super::Transition,
        data: &crate::IssueData<'_>,
        purchase: &Purchase,
    ) -> Result<super::Derivation, Diagnostic> {
        let mut derive = Derive::new(self, route, data)?;
        let profile = self.identified()?;
        let Some(order) = self.order_data(data.boq_id, true)? else {
            return Err(Diagnostic::unlocated(
                "phase.input",
                "ambiguous or unrelated order data",
            ));
        };
        let call = profile.phase == route.target;
        let diagnostic = |m: Mismatch| self.located(m.offset, m.code, m.message.into());
        let selected = purchase.select(order, call).map_err(diagnostic)?;
        derive
            .open
            .extend(selected.open.into_iter().map(diagnostic));
        let base = call.then(|| Called {
            number: crate::order::delivery::number(order),
        });
        self.order_exchange(
            derive,
            route,
            &Preparation::Purchase(purchase, selected.omit, base),
        )
    }

    // GAEB 3.1 §7.1, 3.2–3.4 §9.1: the supplier's X94 quotation or X97
    // confirmation.
    pub(super) fn supplier(
        &self,
        route: &'static super::Transition,
        data: &crate::IssueData<'_>,
        exchange: Exchange,
        reply: &OrderReply,
    ) -> Result<super::Derivation, Diagnostic> {
        let mut derive = Derive::new(self, route, data)?;
        let order = self.order_data(data.boq_id, reply.number.is_some())?;
        let lines = order
            .into_iter()
            .flat_map(|order| &order.order_item)
            .map(|line| (line.at.start(), line.id.as_deref().map(str::trim)));
        let answer = Reply {
            exchange,
            data: reply,
        };
        let diagnostic = |m: Mismatch| self.located(m.offset, m.code, m.message.into());
        let open = answer.validate(lines).map_err(diagnostic)?;
        derive.open.extend(open.into_iter().map(diagnostic));
        self.order_exchange(derive, route, &Preparation::Supplier(answer))
    }

    fn order_exchange(
        &self,
        mut derive: Derive<'_>,
        route: &'static super::Transition,
        preparation: &Preparation<'_>,
    ) -> Result<super::Derivation, Diagnostic> {
        let rules = crate::rules::RuleContext::new(route.target, self.identified()?.version);
        let call_rejected = CALL.rejects(rules, &Observation::CallPermitted);
        derive.transfer();
        let header = preparation.header();
        if let c::Root::GAEB(gaeb) = &mut derive.model
            && let Some(order) = gaeb.order.as_deref_mut()
        {
            order.dp = Some(route.target.to_owned());
            state_header(order, &header, call_rejected);
            order
                .order_item
                .retain(|item| item.at.offset().is_none_or(|o| !preparation.omits(o)));
            for item in &mut order.order_item {
                state_item(item, preparation);
            }
        }
        derive.header(None, None)?;
        derive.finish()
    }
}
