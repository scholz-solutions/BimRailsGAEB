//! Checks the numbered subdescriptions (`tgSubDescr`) of a bid position against the request.
//! An X84 may omit subdescriptions that carry no bidder fields.
use super::{
    BREAKDOWN, Issue, ItemFacts, NOT_OFFERED, Position, check_quantity, missing_components,
};
use std::collections::HashMap;

pub(super) const SOURCE: &str = "GAEB 3.1 §§2.7.4.2, 4.3, 3.2–3.4 §§3.3, 4.4.2, X83–X86 tgSubDescr";

#[derive(Clone, Debug)]
pub(crate) struct SubItem {
    pub offset: usize,
    pub number: u8,
    pub facts: ItemFacts,
    pub price_required: bool,
    pub required_components: [bool; 6],
    pub allowed_components: [bool; 6],
    pub unit: Option<String>,
    pub description: super::complements::Description,
}

impl SubItem {
    pub(crate) fn missing_components(&self, input: &ItemFacts) -> bool {
        missing_components(self.required_components, input)
    }

    // GAEB 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3 Item 4:
    // UPComp can also be volunteered without UPBkdn.
    pub(crate) fn invalid_components(&self, input: &ItemFacts) -> bool {
        input.components.len() > self.allowed_components.len()
            || self.allowed_components.contains(&true)
                && input
                    .components
                    .iter()
                    .zip(self.allowed_components)
                    .any(|(value, allowed)| value.is_some() && !allowed)
    }

    fn check(&self, reply: Option<&Self>, bid: &Position, x84: bool, issues: &mut Vec<Issue>) {
        let empty = ItemFacts::default();
        let data = reply.map_or(&empty, |part| &part.facts);
        let at = reply.map_or(bid.item.offset, |part| part.offset);
        let declined = bid.item.facts.status.not_offered;
        let absent = super::complements::Description::default();
        self.description.check(
            reply.map_or(&absent, |part| &part.description),
            at,
            x84,
            issues,
        );
        check_quantity(&self.facts, data, declined, at, issues);
        if reply.is_some_and(|part| part.unit.is_some() && part.unit != self.unit) {
            issues.push(Issue::new(at, "bid.unit", "subitem unit changed", SOURCE));
        }
        let has_price = data.unit_price.is_some();
        if declined {
            if has_price {
                issues.push(Issue::new(
                    at,
                    "bid.not-offered",
                    NOT_OFFERED.meta.message(),
                    NOT_OFFERED.meta.source(),
                ));
            }
            return;
        }
        if self.price_required != has_price {
            let (code, message) = if has_price {
                ("bid.price", "subitem price not enabled by issuer")
            } else {
                ("bid.offer-missing", "requested subitem price missing")
            };
            issues.push(Issue::new(at, code, message, SOURCE));
        }
        if self.missing_components(data) || self.invalid_components(data) {
            issues.push(Issue::new(
                at,
                "bid.components",
                "subitem price breakdown differs from request",
                BREAKDOWN,
            ));
        }
    }
}

pub(super) fn check(request: &Position, bid: &Position, x84: bool, issues: &mut Vec<Issue>) {
    let mut remaining: HashMap<_, _> = request.subitems.iter().map(|p| (p.number, p)).collect();
    for reply in &bid.subitems {
        if let Some(part) = remaining.remove(&reply.number) {
            part.check(Some(reply), bid, x84, issues);
        } else {
            issues.push(Issue::new(
                reply.offset,
                "bid.unexpected",
                "unknown or duplicate SubDNo",
                SOURCE,
            ));
        }
    }
    // X84 may omit subdescriptions that carry no bidder fields.
    for part in &request.subitems {
        if remaining.contains_key(&part.number) {
            part.check(None, bid, x84, issues);
        }
    }
}
