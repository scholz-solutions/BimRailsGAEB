//! A numbered position of a bill and the facts read from it: what the rules,
//! the price calculation and the operations on a document share.

use crate::{
    Decimal,
    bill::Markup,
    generated::central::{self, Element},
    model::{Origin, Trail},
    rules::{Allocation, ItemFacts},
};

// tgRNoPart, tgRNoIndex and xs:ID derive from xs:token and exclude internal whitespace.
// XSD 1.0 Part 2 §§3.3.8, 4.3.6.
pub(crate) fn token(s: &str) -> &str {
    s.trim_matches([' ', '\n', '\r', '\t'])
}

/// A decimal read as a small whole number, such as tgSubDNo or tgALNSerNo.
pub(crate) fn whole<T: std::str::FromStr>(value: Option<&Decimal>) -> Option<T> {
    value?.lexical().trim().parse().ok()
}

pub(crate) fn yes(value: Option<&String>) -> bool {
    value.map(String::as_str) == Some("Yes")
}

// GAEB 3.1 §2.8.2.11, 3.2–3.4 §4.6.1 tgMarkupType.
pub(crate) fn markup(kind: Option<&str>) -> Markup {
    match kind {
        Some("AllInCat") => Markup::All,
        Some("IdentAsMark") => Markup::Marked,
        Some("ListInSubQty") => Markup::Listed,
        _ => Markup::Other,
    }
}

/// The facts of an item that the rules and the price calculation read.
pub(crate) trait Facts {
    /// Apply the fields this element states, in addition to the facts so far.
    fn apply(&self, facts: &mut ItemFacts);

    fn facts(&self) -> ItemFacts {
        let mut facts = ItemFacts::default();
        self.apply(&mut facts);
        facts
    }
}

fn components(facts: &mut ItemFacts, values: [Option<&Decimal>; 6]) {
    for (index, value) in values.into_iter().enumerate() {
        if let Some(value) = value {
            facts.components.resize_with(6, || None);
            if let Some(slot) = facts.components.get_mut(index) {
                *slot = Some(value.clone());
            }
        }
    }
}

fn supplement(facts: &mut ItemFacts, number: Option<&Decimal>) {
    if number.is_some() {
        facts.content.supplement =
            whole::<u16>(number).and_then(crate::bill::SupplementNumber::new);
    }
}

fn change(facts: &mut ItemFacts, status: Option<&String>, alternative: Option<&String>) {
    if let Some(status) = status {
        facts.content.change_status = Some(status.clone());
    }
    if let Some(status) = alternative {
        facts.status.full_alternative = matches!(status.as_str(), "New" | "Modified");
    }
}

fn flag(field: Option<&String>, value: &str, target: &mut bool) {
    if let Some(field) = field {
        *target = field == value;
    }
}

fn allocation(split: &central::QtySplit) -> Option<Allocation> {
    match (&split.qty, &split.qty_pcnt) {
        (Some(amount), None) => Some(Allocation::Quantity(amount.clone())),
        (None, Some(amount)) => Some(Allocation::Percent(amount.clone())),
        _ => None,
    }
}

// GAEB Lib tgItem. Only the item's own fields are its price; SubDescr has
// its own fields which must not be added to the main price.
impl Facts for central::Item {
    fn apply(&self, facts: &mut ItemFacts) {
        let content = &mut facts.content;
        content.quantity_or_exception |=
            self.qty.is_some() || self.qty_tbd.is_some() || self.lump_sum_item.is_some();
        content.unit |= self.qu.is_some();
        content.description |= self.description.is_some();
        content.lead.declared |= self.sum_descr.is_some();
        content.lead.parts |= !self.sub_descr.is_empty();
        content.lead.repetition |= self.ref_r_no.is_some();
        supplement(facts, self.co_no.as_ref());
        change(
            facts,
            self.co_status.as_ref(),
            self.alter_bid_status.as_ref(),
        );
        if let Some(qty) = &self.qty {
            facts.observe_quantity(Some(qty.clone()));
        }
        if let Some(qty) = &self.bill_qty {
            facts.observe_billing(Some(qty.clone()));
        }
        flag(
            self.lump_sum_item.as_ref(),
            "Yes",
            &mut facts.lump_sum.declared,
        );
        if let Some(unit) = &self.qu {
            facts.lump_sum.unit = Some(unit.clone());
        }
        flag(
            self.provis.as_ref(),
            "WithoutTotal",
            &mut facts.lump_sum.without_total,
        );
        flag(self.qty_tbd.as_ref(), "Yes", &mut facts.free_quantity);
        facts
            .allocations
            .extend(self.qty_split.iter().map(allocation));
        flag(
            self.not_offered.as_ref(),
            "Yes",
            &mut facts.status.not_offered,
        );
        flag(self.not_appl.as_ref(), "Yes", &mut facts.status.cancelled);
        if let Some(discount) = &self.discount_pcnt {
            facts.observe_discount(Some(discount.clone()));
        }
        if let Some(price) = &self.up {
            facts.unit_price = Some(price.clone());
        }
        components(
            facts,
            [
                self.up_comp1.as_ref(),
                self.up_comp2.as_ref(),
                self.up_comp3.as_ref(),
                self.up_comp4.as_ref(),
                self.up_comp5.as_ref(),
                self.up_comp6.as_ref(),
            ],
        );
    }
}

impl Facts for central::MarkupItem {
    fn apply(&self, facts: &mut ItemFacts) {
        let content = &mut facts.content;
        content.description |= self.description.is_some();
        content.lead.repetition |= self.ref_r_no.is_some();
        supplement(facts, self.co_no.as_ref());
        change(
            facts,
            self.co_status.as_ref(),
            self.alter_bid_status.as_ref(),
        );
        flag(
            self.provis.as_ref(),
            "WithoutTotal",
            &mut facts.lump_sum.without_total,
        );
        flag(self.not_appl.as_ref(), "Yes", &mut facts.status.cancelled);
        if let Some(discount) = &self.discount_pcnt {
            facts.observe_discount(Some(discount.clone()));
        }
    }
}

impl Facts for central::SubDescr {
    fn apply(&self, facts: &mut ItemFacts) {
        let content = &mut facts.content;
        content.quantity_or_exception |= self.qty.is_some() || self.qty_tbd.is_some();
        content.unit |= self.qu.is_some();
        content.description |= self.description.is_some();
        if let Some(qty) = &self.qty {
            facts.observe_quantity(Some(qty.clone()));
        }
        if let Some(unit) = &self.qu {
            facts.lump_sum.unit = Some(unit.clone());
        }
        flag(self.qty_tbd.as_ref(), "Yes", &mut facts.free_quantity);
        if let Some(price) = &self.up {
            facts.unit_price = Some(price.clone());
        }
        components(
            facts,
            [
                self.up_comp1.as_ref(),
                self.up_comp2.as_ref(),
                self.up_comp3.as_ref(),
                self.up_comp4.as_ref(),
                self.up_comp5.as_ref(),
                self.up_comp6.as_ref(),
            ],
        );
    }
}

/// A numbered position of an item list: an item or a markup item.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Entry<'a> {
    Item(&'a central::Item),
    Markup(&'a central::MarkupItem),
}

impl<'a> Entry<'a> {
    /// The position the last element of a trail is, if it lies in an item list.
    pub(crate) fn of(trail: &Trail<'a>) -> Option<Self> {
        let [.., (parent, _), (_, element)] = trail else {
            return None;
        };
        if *parent != "Itemlist" {
            return None;
        }
        match element {
            Element::Item(item) => Some(Self::Item(item)),
            Element::MarkupItem(item) => Some(Self::Markup(item)),
            _ => None,
        }
    }

    pub(crate) fn at(self) -> Origin {
        match self {
            Self::Item(x) => x.at,
            Self::Markup(x) => x.at,
        }
    }

    pub(crate) fn id(self) -> Option<&'a str> {
        match self {
            Self::Item(x) => x.id.as_deref(),
            Self::Markup(x) => x.id.as_deref(),
        }
    }

    pub(crate) const fn is_markup(self) -> bool {
        matches!(self, Self::Markup(_))
    }

    pub(crate) fn part(self) -> Option<&'a str> {
        match self {
            Self::Item(x) => x.r_no_part.as_deref(),
            Self::Markup(x) => x.r_no_part.as_deref(),
        }
    }

    pub(crate) fn index(self) -> Option<&'a str> {
        match self {
            Self::Item(x) => x.r_no_index.as_deref(),
            Self::Markup(x) => x.r_no_index.as_deref(),
        }
    }

    pub(crate) fn facts(self) -> ItemFacts {
        match self {
            Self::Item(x) => x.facts(),
            Self::Markup(x) => x.facts(),
        }
    }

    pub(crate) fn description(self) -> Option<&'a central::Description> {
        match self {
            Self::Item(x) => x.description.as_deref(),
            Self::Markup(x) => x.description.as_deref(),
        }
    }

    pub(crate) fn total(self) -> Option<&'a Decimal> {
        match self {
            Self::Item(x) => x.it.as_ref(),
            Self::Markup(x) => x.it.as_ref(),
        }
    }

    pub(crate) fn accepted(self) -> Option<&'a String> {
        match self {
            Self::Item(x) => x.accepted.as_ref(),
            Self::Markup(x) => x.accepted.as_ref(),
        }
    }

    pub(crate) fn serial(self) -> Option<&'a Decimal> {
        match self {
            Self::Item(x) => x.aln_ser_no.as_ref(),
            Self::Markup(x) => x.aln_ser_no.as_ref(),
        }
    }

    pub(crate) fn provisional(self) -> (Option<&'a String>, Option<&'a String>) {
        match self {
            Self::Item(x) => (x.provis.as_ref(), x.provis_accpt.as_ref()),
            Self::Markup(x) => (x.provis.as_ref(), x.provis_accpt.as_ref()),
        }
    }

    pub(crate) fn item(self) -> Option<&'a central::Item> {
        match self {
            Self::Item(x) => Some(x),
            Self::Markup(_) => None,
        }
    }

    pub(crate) fn markup(self) -> Option<&'a central::MarkupItem> {
        match self {
            Self::Item(_) => None,
            Self::Markup(x) => Some(x),
        }
    }
}
