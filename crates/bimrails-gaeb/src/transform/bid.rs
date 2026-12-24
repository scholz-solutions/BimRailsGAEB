//! The answers of a bidder in the tender.
//!
//! Who knows something supplies it: the client the work, the bidder the
//! prices. A bid has only the bidder's part, so an order needs both files.

use super::{Transformation, Transformed};
use crate::Error;
use crate::model::{
    AwardInfo, BillOfQuantities, Category, Content, Description, Document, Entry, Item, MarkupItem,
    PartyRole, Phase, SubDescription, TextComplement, WageChange, YesNo,
};
use crate::parts::edit;
use crate::xml::trim;

/// Puts the answers of a bid (84) into the tender it answers.
///
/// The answers are the bidder with the cash discounts and the date of the bid,
/// prices, totals and factors of wage changes, text complements of the bidder,
/// comments, products, sustainability indicators and the quantities the bidder
/// had to determine. All else stays as in the tender, for the bidder must not
/// change it.
///
/// The entries of both bills are matched by their ordinal numbers, and text
/// complements by their numbers, as GAEB demands. What the bid does not mention
/// stays without a price.
///
/// The document keeps its phase: with the prices it is the complete bid, from
/// which [`Convert`](crate::Convert) makes the order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakeOverBid {
    bid: Document,
}

impl TakeOverBid {
    /// From a bid.
    ///
    /// # Errors
    ///
    /// If the document is of another phase than [`Phase::Bid`].
    pub fn new(bid: Document) -> Result<Self, Error> {
        if bid.phase == Phase::Bid {
            Ok(Self { bid })
        } else {
            let reason = format!("{:?} is not the phase of a bid", bid.phase.code());
            Err(Error::invalid("GAEB/Award/DP", reason))
        }
    }
}

impl Transformation for TakeOverBid {
    /// # Errors
    ///
    /// If the bid answers another tender: its bill has another identifier, or
    /// it has an entry or text complement that the tender does not have.
    fn apply(&self, mut document: Document) -> Result<Transformed, Error> {
        let bid = &self.bid;
        document.contractor.clone_from(&bid.contractor);
        if let Some(award) = &bid.award {
            take_award(document.award.get_or_insert_default(), award)?;
        }
        if let (Some(ours), Some(theirs)) = (&mut document.wage_change, &bid.wage_change) {
            take_wage_change(ours, theirs);
        }
        match (&mut document.bill_of_quantities, &bid.bill_of_quantities) {
            (Some(ours), Some(theirs)) => take_bill(ours, theirs)?,
            (None, Some(_)) => return Err(unknown("the bill of quantities")),
            (_, None) => {}
        }
        Ok(Transformed {
            document,
            losses: Vec::new(),
        })
    }
}

/// Something in the bid that the tender does not have.
fn unknown(what: &str) -> Error {
    Error::invalid(
        "GAEB/Award/BoQ",
        format!("{what} of the bid is not in the tender"),
    )
}

/// Pairs each entry of the bid with the first one of the tender that has the
/// same key and no partner yet.
fn pair<'a, T, K: PartialEq>(
    ours: &'a mut [T],
    theirs: &'a [T],
    key: impl Fn(&T) -> K,
    name: impl Fn(&T) -> String,
) -> Result<Vec<(&'a mut T, &'a T)>, Error> {
    let mut free: Vec<_> = ours.iter_mut().collect();
    let partner = |their: &'a T| {
        let position = free.iter().position(|our| key(our) == key(their));
        let position = position.ok_or_else(|| unknown(&name(their)))?;
        Ok((free.remove(position), their))
    };
    theirs.iter().map(partner).collect()
}

fn take_award(ours: &mut AwardInfo, theirs: &AwardInfo) -> Result<(), Error> {
    if let (Some(our), Some(their)) = (&ours.bill_id, &theirs.bill_id)
        && our != their
    {
        let reason = format!("the bid is for {their:?}, not for {our:?}");
        return Err(Error::invalid("GAEB/Award/AwardInfo/BoQID", reason));
    }
    ours.bid_date.clone_from(&theirs.bid_date);
    ours.cash_discounts.clone_from(&theirs.cash_discounts);
    if theirs.currency.as_ref().is_some_and(|c| c.code.is_some()) {
        ours.currency.clone_from(&theirs.currency);
    }
    Ok(())
}

fn take_wage_change(ours: &mut WageChange, theirs: &WageChange) {
    ours.price_reduction.clone_from(&theirs.price_reduction);
    for (our, their) in ours.groups.iter_mut().zip(&theirs.groups) {
        our.factor.clone_from(&their.factor);
    }
}

fn take_bill(ours: &mut BillOfQuantities, theirs: &BillOfQuantities) -> Result<(), Error> {
    ours.totals.clone_from(&theirs.totals);
    let groups = pair(
        &mut ours.lot_groups,
        &theirs.lot_groups,
        |group| group.number.clone(),
        |group| format!("lot group {}", group.number.as_deref().unwrap_or_default()),
    )?;
    for (our, their) in groups {
        our.totals.clone_from(&their.totals);
    }
    take_entries(entries_mut(&mut ours.content), entries(&theirs.content), "")
}

fn entries(content: &Content) -> &[Entry] {
    match content {
        Content::Categories(entries) | Content::Items(entries) => entries,
    }
}

fn entries_mut(content: &mut Content) -> &mut [Entry] {
    match content {
        Content::Categories(entries) | Content::Items(entries) => entries,
    }
}

/// Kind, number and index. Remarks have no number, so their order counts.
fn key(entry: &Entry) -> (&'static str, &str, &str) {
    let (kind, number, index) = match entry {
        Entry::Category(it) => ("category", &it.number, &None),
        Entry::Item(it) => ("item", &it.number, &it.index),
        Entry::MarkupItem(it) => ("markup item", &it.number, &it.index),
        Entry::Remark(_) => ("remark", &None, &None),
        Entry::PerformanceDescription(it) => ("performance description", &it.number, &None),
    };
    (kind, text(number.as_ref()), text(index.as_ref()))
}

/// The text without white space around it, which does not count in a number.
fn text(part: Option<&String>) -> &str {
    part.map_or("", |text| trim(text))
}

/// Takes over the entries below the ordinal number `above`.
fn take_entries(ours: &mut [Entry], theirs: &[Entry], above: &str) -> Result<(), Error> {
    let number = |entry: &Entry| {
        let (_, number, index) = key(entry);
        format!("{above}{number}{index}")
    };
    let owned = |entry: &Entry| {
        let (kind, number, index) = key(entry);
        (kind, number.to_owned(), index.to_owned())
    };
    let name = |entry: &Entry| format!("{} {}", key(entry).0, number(entry));
    for (our, their) in pair(ours, theirs, owned, name)? {
        let name = || name(their);
        match (our, their) {
            (Entry::Category(our), Entry::Category(it)) => {
                take_category(our, it, &format!("{}.", number(their)))?;
            }
            (Entry::Item(our), Entry::Item(it)) => take_item(our, it, &name())?,
            (Entry::MarkupItem(our), Entry::MarkupItem(it)) => {
                take_markup_item(our, it, &name())?;
            }
            (Entry::Remark(our), Entry::Remark(it)) => {
                take_texts(&mut our.description, &it.description, &name())?;
            }
            (Entry::PerformanceDescription(our), Entry::PerformanceDescription(it)) => {
                take_texts(&mut our.descriptions, &it.descriptions, &name())?;
            }
            _ => {}
        }
    }
    Ok(())
}

fn take_category(ours: &mut Category, theirs: &Category, above: &str) -> Result<(), Error> {
    ours.totals.clone_from(&theirs.totals);
    let ours = ours.content.as_mut().map_or_default(entries_mut);
    let theirs = theirs.content.as_ref().map_or_default(entries);
    take_entries(ours, theirs, above)
}

fn take_item(ours: &mut Item, theirs: &Item, name: &str) -> Result<(), Error> {
    ours.flags.not_offered.clone_from(&theirs.flags.not_offered);
    ours.price.clone_from(&theirs.price);
    ours.total.clone_from(&theirs.total);
    ours.time_quantity.clone_from(&theirs.time_quantity);
    ours.bidder_comments.clone_from(&theirs.bidder_comments);
    if theirs.vat.is_some() {
        ours.vat.clone_from(&theirs.vat);
    }
    if theirs.product.is_some() {
        ours.product.clone_from(&theirs.product);
    }
    if !theirs.sustainability.is_empty() {
        ours.sustainability.clone_from(&theirs.sustainability);
    }
    if ours.quantity_to_be_determined == Some(YesNo::Yes) {
        ours.quantity.clone_from(&theirs.quantity);
    }
    take_texts(&mut ours.description, &theirs.description, name)?;
    let subs = pair(
        &mut ours.sub_descriptions,
        &theirs.sub_descriptions,
        |sub| sub.number.clone(),
        |sub| sub_name(name, sub),
    )?;
    for (our, their) in subs {
        our.price.clone_from(&their.price);
        if our.quantity_to_be_determined == Some(YesNo::Yes)
            || our.quantity_requested == Some(YesNo::Yes)
        {
            our.quantity.clone_from(&their.quantity);
        }
        let name = sub_name(name, their);
        take_texts(&mut our.description, &their.description, &name)?;
    }
    Ok(())
}

fn sub_name(item: &str, sub: &SubDescription) -> String {
    let number = sub.number.as_deref().unwrap_or_default();
    format!("sub-description {number} of {item}")
}

fn take_markup_item(ours: &mut MarkupItem, theirs: &MarkupItem, name: &str) -> Result<(), Error> {
    ours.marked_total.clone_from(&theirs.marked_total);
    ours.markup.clone_from(&theirs.markup);
    ours.discount_percent.clone_from(&theirs.discount_percent);
    ours.total.clone_from(&theirs.total);
    take_texts(&mut ours.description, &theirs.description, name)
}

/// Takes over what the bidder filled into the texts of the entry `name`.
fn take_texts<'a>(
    ours: impl IntoIterator<Item = &'a mut Description>,
    theirs: impl IntoIterator<Item = &'a Description>,
    name: &str,
) -> Result<(), Error> {
    let mut answers = Vec::new();
    for description in theirs {
        // Values are found only in what can be changed.
        edit(&mut description.clone(), &mut |it: &mut TextComplement| {
            if it.completed_by == Some(PartyRole::Bidder) {
                answers.push((it.clone(), false));
            }
        });
    }
    for description in ours {
        edit(description, &mut |our: &mut TextComplement| {
            let mine = |(it, done): &&mut (TextComplement, bool)| {
                !*done && it.mark == our.mark && our.completed_by == it.completed_by
            };
            if let Some((answer, done)) = answers.iter_mut().find(mine) {
                our.value.clone_from(&answer.value);
                our.body.clone_from(&answer.body);
                our.empty.clone_from(&answer.empty);
                *done = true;
            }
        });
    }
    match answers.iter().find(|(_, done)| !done) {
        Some((answer, _)) => {
            let mark = answer.mark.as_deref().unwrap_or_default();
            Err(unknown(&format!("text complement {mark} of {name}")))
        }
        None => Ok(()),
    }
}
