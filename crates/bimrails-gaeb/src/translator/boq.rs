//! Reads bills of quantities from the central model: the facts that several
//! projections share, such as markup kinds, adjustments and VAT rates.

use super::Source;
use crate::{
    At, Decimal, Diagnostic, PositionNumber,
    bill::Markup,
    generated::central::{self, BoQBodyMember, Element},
    model::{Origin, Trail, walk},
    pricing::Adjustment,
    rules::{Allocation, ItemFacts, ObservedItem},
};

// tgRNoPart, tgRNoIndex and xs:ID derive from xs:token and exclude internal whitespace.
// XSD 1.0 Part 2 §§3.3.8, 4.3.6.
pub(super) fn token(s: &str) -> &str {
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

/// Whether the first breakdown level of a bill is the lot.
pub(super) fn has_lots(bill: &central::BoQ) -> bool {
    bill.boq_info
        .as_ref()
        .and_then(|info| info.boq_bkdn.first())
        .and_then(|level| level.type_.as_deref())
        == Some("Lot")
}

/// The categories of a bill body, in document order.
pub(super) fn categories(
    body: &central::BoQBody,
) -> impl DoubleEndedIterator<Item = &central::BoQCtgy> {
    body.items.iter().filter_map(|m| match m {
        BoQBodyMember::BoQCtgy(c) => Some(&**c),
        _ => None,
    })
}

/// The one adjustment of tgTotals, or `Err` if it states several.
pub(super) fn adjustment(totals: &central::Totals) -> Result<Option<Adjustment>, ()> {
    match (
        &totals.discount_pcnt,
        &totals.discount_amt,
        &totals.total_lsum,
    ) {
        (None, None, None) => Ok(None),
        (Some(p), None, None) => Ok(Some(Adjustment::Percent(p.clone()))),
        (None, Some(a), None) => Ok(Some(Adjustment::Amount(a.clone()))),
        (None, None, Some(lump)) => Ok(Some(Adjustment::Lump(lump.clone()))),
        _ => Err(()),
    }
}

/// The totals of a bill or category: in `BoQInfo` for the bill.
pub(super) fn totals(section: Element<'_>) -> Option<&central::Totals> {
    match section {
        Element::BoQ(bill) => bill.boq_info.as_ref()?.totals.as_deref(),
        Element::BoQInfo(info) => info.totals.as_deref(),
        Element::BoQCtgy(category) => category.totals.as_deref(),
        _ => None,
    }
}

/// The ID attribute of an element, if its type has one.
pub(super) fn id(element: Element<'_>) -> Option<&str> {
    let mut found = None;
    element.attributes(&mut |name, value| {
        if name == "ID" {
            found = Some(value);
        }
    });
    found
}

/// The facts of an item that the rules and the price calculation read.
pub(super) trait Facts {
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
    pub(super) fn of(trail: &Trail<'a>) -> Option<Self> {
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

    pub(super) fn part(self) -> Option<&'a str> {
        match self {
            Self::Item(x) => x.r_no_part.as_deref(),
            Self::Markup(x) => x.r_no_part.as_deref(),
        }
    }

    pub(super) fn index(self) -> Option<&'a str> {
        match self {
            Self::Item(x) => x.r_no_index.as_deref(),
            Self::Markup(x) => x.r_no_index.as_deref(),
        }
    }

    pub(super) fn facts(self) -> ItemFacts {
        match self {
            Self::Item(x) => x.facts(),
            Self::Markup(x) => x.facts(),
        }
    }

    pub(super) fn description(self) -> Option<&'a central::Description> {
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

    pub(super) fn accepted(self) -> Option<&'a String> {
        match self {
            Self::Item(x) => x.accepted.as_ref(),
            Self::Markup(x) => x.accepted.as_ref(),
        }
    }

    pub(super) fn serial(self) -> Option<&'a Decimal> {
        match self {
            Self::Item(x) => x.aln_ser_no.as_ref(),
            Self::Markup(x) => x.aln_ser_no.as_ref(),
        }
    }

    pub(super) fn provisional(self) -> (Option<&'a String>, Option<&'a String>) {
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

// GAEB 3.1 §2.7.5.2, 3.2–3.4 §4.5.2 and tgAccepted.
pub(super) fn alternative(accepted: Option<&String>, serial: Option<&Decimal>) -> bool {
    match accepted.map(String::as_str) {
        Some("AltAccept") => return false,
        Some("BasReject") => return true,
        _ => {}
    }
    serial.is_some_and(|s| {
        matches!(
            s.lexical().trim(),
            "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"
        )
    })
}

/// Whether a category is an unselected alternative or not applicable.
pub(super) fn dropped(category: &central::BoQCtgy) -> bool {
    alternative(category.accepted.as_ref(), category.alnb_ser_no.as_ref())
        || yes(category.not_appl_boq.as_ref())
}

// GAEB 3.1 §2.7.5.2, 3.2–3.4 §4.5.2 and tgBoQCtgy/NotApplBoQ.
pub(super) fn unselected(trail: &Trail<'_>) -> bool {
    trail.iter().any(|(_, e)| match e {
        Element::BoQCtgy(c) => dropped(c),
        _ => false,
    })
}

// GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1: an OZ has at most five levels including
// the lot and at most 14 characters, so no numbered position lies below more
// than 13 categories. Every position copies its ancestors' parts, so deeper
// nesting would cost memory quadratic in the depth. The bound leaves room for
// the `oz.depth` rule to report moderately over-nested bills.
const MAX_CATEGORY_DEPTH: usize = 16;

/// The `RNoPart` of the categories above the last element of a trail, outermost first.
pub(super) fn category_parts(
    trail: &Trail<'_>,
    src: Source<'_>,
) -> Result<Vec<String>, Diagnostic> {
    let mut parts = Vec::new();
    for (_, element) in trail {
        if let Element::BoQCtgy(category) = element {
            if parts.len() == MAX_CATEGORY_DEPTH {
                let at = trail.last().map_or(category.at, |(_, e)| e.at());
                return Err(src.error(
                    At::of(at),
                    "gaeb.depth",
                    &format!("more than {MAX_CATEGORY_DEPTH} nested categories"),
                ));
            }
            parts.push(required_part(
                category.r_no_part.as_deref(),
                category.at,
                src,
            )?);
        }
    }
    Ok(parts)
}

fn required_part(part: Option<&str>, at: Origin, src: Source<'_>) -> Result<String, Diagnostic> {
    part.map(token)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| src.error(At::of(at), "gaeb.missing", "missing RNoPart"))
}

/// The OZ of a position whose trail ends at it.
pub(super) fn position_number(
    trail: &Trail<'_>,
    entry: Entry<'_>,
    src: Source<'_>,
) -> Result<PositionNumber, Diagnostic> {
    Ok(PositionNumber {
        categories: category_parts(trail, src)?,
        item: required_part(entry.part(), entry.at(), src)?,
        index: entry.index().map(token).map(str::to_owned),
    })
}

/// The observations the item rules read from one position.
pub(super) fn observed(entry: Entry<'_>, trail: &Trail<'_>) -> ObservedItem {
    let mut facts = entry.facts();
    // GAEB 3.2 §4.6.2, 3.3/3.4 §4.6.3: a position inside a bill or category
    // marked with CONo is a supplement position.
    let supplement = trail.iter().any(|(_, e)| match e {
        Element::BoQCtgy(c) => c.co_no.is_some(),
        Element::BoQ(b) => b.boq_info.as_ref().is_some_and(|i| i.co_no.is_some()),
        _ => false,
    });
    if supplement {
        facts.content.scope = crate::rules::contents::Scope::Supplement;
    }
    let mut sub_prices = vec![];
    if facts.content.lead.parts
        && let Some(item) = entry.item()
    {
        for part in &item.sub_descr {
            let price = part.facts();
            if !price.components.is_empty() {
                sub_prices.push((part.at.start(), price));
            }
        }
    }
    ObservedItem {
        is_markup: entry.is_markup(),
        id: entry.id().map(str::to_owned),
        offset: entry.at().start(),
        facts,
        total: None,
        sub_prices,
    }
}

/// Every position in item lists below an element, with its observations.
pub(super) fn observe_all(name: &'static str, root: Element<'_>) -> Vec<ObservedItem> {
    let mut out = Vec::new();
    walk(name, root, &mut |trail| {
        if let Some(entry) = Entry::of(trail) {
            out.push(observed(entry, trail));
        }
    });
    out
}

/// Every position in item lists below an element, with its trail, in document order.
pub(super) fn entries<'a>(
    name: &'static str,
    element: Element<'a>,
) -> Vec<(Vec<(&'static str, Element<'a>)>, Entry<'a>)> {
    let mut out = Vec::new();
    walk(name, element, &mut |trail: &Trail<'a>| {
        if let Some(entry) = Entry::of(trail) {
            out.push((trail.to_vec(), entry));
        }
    });
    out
}
