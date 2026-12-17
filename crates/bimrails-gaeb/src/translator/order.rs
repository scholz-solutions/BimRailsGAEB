//! Reads X93, X94, X96 and X97 orders from the central model and checks
//! request against reply.

mod delivery;
use super::Source;
use crate::{
    At, Decimal, Diagnostic, Document, Profile,
    generated::central::{self, Element},
    order::delivery::terms,
    rules::order::Observation,
};

pub(super) fn observe(root: &central::Root, profile: Profile) -> Vec<(At, Observation)> {
    if profile.family != crate::Family::Order {
        return vec![];
    }
    let mut out = Vec::new();
    let Some(order) = root.gaeb().and_then(|g| g.order.as_deref()) else {
        return out;
    };
    let mut part = |at: crate::model::Origin, delivery: bool, call: Option<&String>| {
        if delivery {
            out.push((At::child(at, "DeliveryChara"), Observation::Delivery));
        }
        if call.map(String::as_str) == Some("V") {
            out.push((At::child(at, "CallOrder"), Observation::CallPermitted));
        }
    };
    if let Some(info) = &order.order_info {
        part(info.at, false, info.call_order.as_ref());
    }
    for item in &order.order_item {
        part(item.at, item.delivery_chara.is_some(), None);
    }
    out.sort_by_key(|(at, _)| *at);
    out
}

/// Rejects an order whose quantities or numeric terms are not numbers.
pub(super) fn read(root: &central::Root, src: Source<'_>) -> Result<(), Diagnostic> {
    let Some(order) = root.gaeb().and_then(|g| g.order.as_deref()) else {
        return Ok(());
    };
    let terms = |element| {
        terms(element).map(drop).map_err(|at| {
            src.error(
                at,
                "order.terms",
                "invalid numerical term (GAEB tgOrderItem)",
            )
        })
    };
    for item in &order.order_item {
        if let Some(n) = item.qty.as_ref().filter(|n| n.value.is_none()) {
            return Err(src.error(
                At::of(n.at),
                "order.quantity",
                "invalid quantity (GAEB tgOrderItem/Qty)",
            ));
        }
        terms(Element::OrderItem(item))?;
    }
    if let Some(info) = order.order_info.as_deref() {
        terms(Element::OrderInfo(info))?;
    }
    Ok(())
}

/// The order of an order document, if it has one.
pub(super) fn order(doc: &Document) -> Result<Option<&central::Order>, Diagnostic> {
    crate::Translated::<central::Order>::try_from(doc).map_err(|e| e.diagnostic)?;
    Ok(doc
        .central()
        .and_then(central::Root::gaeb)
        .and_then(|g| g.order.as_deref()))
}

impl<'a> crate::Translated<'a, central::Order> {
    /// Supplier lines in document order.
    #[must_use]
    pub fn lines(&self) -> Vec<crate::Line<'a>> {
        self.data
            .order_item
            .iter()
            .map(|item| crate::Line {
                id: item.id.as_deref(),
                number: None,
                quantity: item.qty.as_ref().and_then(|q| q.value.as_ref()),
                unit_price: None,
                total: None,
                source: crate::Span(At::of(item.at)),
            })
            .collect()
    }

    /// Item identifiers and quantities, in line sequence.
    #[must_use]
    pub fn items(&self) -> Vec<(Option<&'a str>, Option<&'a Decimal>)> {
        self.data
            .order_item
            .iter()
            .map(|item| {
                (
                    item.id.as_deref().map(str::trim),
                    item.qty.as_ref().and_then(|q| q.value.as_ref()),
                )
            })
            .collect()
    }
}

impl crate::Translated<'_, central::Order> {
    /// Check X93/X94 and X96/X97 references, an X96 order against its X94
    /// quotation or an X96 delivery against its call order.
    ///
    /// # Errors
    /// Requires an identifiable request and the matching response phase.
    pub fn check_order(&self, reply: &Document) -> Result<Vec<Diagnostic>, crate::Error> {
        let target = reply.identified()?.phase.as_str();
        let source = self.source.identified()?.phase.as_str();
        let issues = self.order_issues(reply, source, target)?;
        Ok(Document::with_header(issues, reply, &[self.source]))
    }

    fn order_issues(
        &self,
        reply: &Document,
        source: &str,
        target: &str,
    ) -> Result<Vec<Diagnostic>, crate::Error> {
        let purchase = crate::transition::find(source, target)
            .is_some_and(|route| matches!(route.strategy, crate::transition::Strategy::Purchase));
        if purchase && source != target {
            return delivery::check_purchase(self.source, reply);
        }
        if purchase {
            return delivery::check(self.source, reply);
        }
        let (_, exchange) = crate::transition::supplier(source)
            .filter(|(phase, _)| *phase == target)
            .ok_or_else(|| {
                Diagnostic::unlocated(
                    "order.phase",
                    "expected X93/X94, X94/X96, X96/X96 or X96/X97 (GAEB 3.1 §7.1, 3.2–3.4 §9.1)",
                )
            })?;
        Ok(
            crate::order::compare(order(self.source)?, order(reply)?, exchange)
                .into_iter()
                .map(|e| reply.located(e.offset, e.code, e.message.into()))
                .collect(),
        )
    }
}
