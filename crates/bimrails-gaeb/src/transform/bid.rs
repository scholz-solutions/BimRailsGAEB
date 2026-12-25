//! Copies the answers of a bidder into the tender.
//!
//! A bid contains only what the bidder supplies, such as the prices. The work
//! itself is described in the tender, so an order needs both files.

use super::{Transformation, Transformed};
use crate::Error;
use crate::model::{
    AwardInfo, BillOfQuantities, Content, Description, Document, Entry, Item, MarkupItem,
    MasterAgreementItem, PartyRole, Phase, SubDescription, TextComplement, YesNo,
};
use crate::node::{edit, find};

/// Copies the answers of a bid (84) into the tender it answers. The same works for
/// a time contract (84Z and 83Z).
///
/// These are taken from the bid:
///
/// - the bidder, the date of the bid, the currency and the cash discounts
/// - prices, discounts, VAT rates, time quantities and the factors of wage
///   changes
/// - in a time contract, the markups and markdowns; the client sets the prices of
///   the items, except for hourly paid work
/// - text complements of the bidder, comments, products and sustainability
///   indicators
/// - quantities that the bidder had to determine
///
/// Everything else stays as in the tender, because the bidder must not change
/// it. Entries that the bid does not contain stay as they are.
///
/// As GAEB requires, entries are matched by their ordinal numbers and text
/// complements by their marks.
///
/// The document keeps its phase. Use [`Convert`](crate::Convert) to turn the
/// result into an order (86 or 86ZR).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakeOverBid {
    bid: Document,
}

impl TakeOverBid {
    /// Creates the transformation from a bid.
    ///
    /// # Errors
    ///
    /// If the phase of the document is neither [`Phase::Bid`] nor
    /// [`Phase::TimeContractBid`].
    pub fn new(bid: Document) -> Result<Self, Error> {
        if matches!(bid.phase, Phase::Bid | Phase::TimeContractBid) {
            Ok(Self { bid })
        } else {
            let reason = format!("{:?} is not the phase of a bid", bid.phase.code());
            Err(Error::invalid("phase", reason))
        }
    }
}

impl Transformation for TakeOverBid {
    /// # Errors
    ///
    /// If the bid answers another tender: the identifiers of the bills differ,
    /// or the bid has an entry or text complement that the tender does not
    /// have.
    fn apply(&self, mut document: Document) -> Result<Transformed, Error> {
        let bid = &self.bid;
        document.contractor.clone_from(&bid.contractor);
        if let Some(award) = &bid.award {
            take_award(document.award.get_or_insert_default(), award)?;
        }
        if let (Some(ours), Some(theirs)) = (&mut document.wage_change, &bid.wage_change) {
            ours.price_reduction.clone_from(&theirs.price_reduction);
            for (our, their) in ours.groups.iter_mut().zip(&theirs.groups) {
                our.factor.clone_from(&their.factor);
            }
        }
        match (&mut document.bill_of_quantities, &bid.bill_of_quantities) {
            (Some(ours), Some(theirs)) => take_bill(ours, theirs)?,
            (None, Some(_)) => return Err(unknown("the bill of quantities")),
            (_, None) => {}
        }
        Ok(document.into())
    }
}

/// The error for something in the bid that the tender does not have.
fn unknown(what: &str) -> Error {
    Error::invalid(
        "bill_of_quantities",
        format!("{what} of the bid is not in the tender"),
    )
}

/// Pairs each entry of the bid with the first entry of the tender that has the
/// same key and is not paired yet.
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
        return Err(Error::invalid("award.bill_id", reason));
    }
    ours.bid_date.clone_from(&theirs.bid_date);
    ours.cash_discounts.clone_from(&theirs.cash_discounts);
    if theirs.currency.as_ref().is_some_and(|c| c.code.is_some()) {
        ours.currency.clone_from(&theirs.currency);
    }
    Ok(())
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
    take_entries(ours.content.entries_mut(), theirs.content.entries(), "")
}

/// Kind, number and index. Entries without a number are paired in their order.
fn key(entry: &Entry) -> (&'static str, &str, &str) {
    let (kind, number, index) = match entry {
        Entry::Category(it) => ("category", &it.number, &None),
        Entry::Item(it) => ("item", &it.number, &it.index),
        Entry::MarkupItem(it) => ("markup item", &it.number, &it.index),
        Entry::MasterAgreementItems(_) => ("master agreement items", &None, &None),
        Entry::Remark(_) => ("remark", &None, &None),
        Entry::PerformanceDescription(it) => ("performance description", &it.number, &None),
    };
    (kind, text(number.as_ref()), text(index.as_ref()))
}

/// The text without the white space around it, which is not part of a number.
fn text(part: Option<&String>) -> &str {
    part.map_or("", |text| text.trim_ascii())
}

/// Takes over entries. `above` is the ordinal number of the category that holds
/// them, with a dot at the end; it is only used in error messages.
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
                our.totals.clone_from(&it.totals);
                our.markup.clone_from(&it.markup);
                let mut none = Content::default();
                let ours = our.content.as_mut().unwrap_or(&mut none);
                let theirs = it.content.as_ref().map_or(&[][..], Content::entries);
                take_entries(ours.entries_mut(), theirs, &format!("{}.", number(their)))?;
            }
            (Entry::Item(our), Entry::Item(it)) => take_item(our, it, &name())?,
            (Entry::MarkupItem(our), Entry::MarkupItem(it)) => {
                take_markup_item(our, it, &name())?;
            }
            (Entry::MasterAgreementItems(our), Entry::MasterAgreementItems(it)) => {
                take_agreement_items(&mut our.items, &it.items, above)?;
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

/// Like [`take_entries`], for the items for master agreements.
fn take_agreement_items(
    ours: &mut [MasterAgreementItem],
    theirs: &[MasterAgreementItem],
    above: &str,
) -> Result<(), Error> {
    let key = |item: &MasterAgreementItem| {
        let (kind, number, index) = match item {
            MasterAgreementItem::Hourly(it) => ("hourly item", &it.number, &it.index),
            MasterAgreementItem::Material(it) => ("material item", &it.number, &it.index),
            MasterAgreementItem::ClientMarkup(it) => ("client markup", &it.number, &it.index),
            MasterAgreementItem::ContractorMarkup(it) => {
                ("contractor markup", &it.number, &it.index)
            }
        };
        let number = text(number.as_ref()).to_owned();
        (kind, number, text(index.as_ref()).to_owned())
    };
    let name = |item: &MasterAgreementItem| {
        let (kind, number, index) = key(item);
        format!("{kind} {above}{number}{index}")
    };
    for (our, their) in pair(ours, theirs, key, name)? {
        let name = || name(their);
        match (our, their) {
            (MasterAgreementItem::Hourly(our), MasterAgreementItem::Hourly(it)) => {
                take_item(our, it, &name())?;
            }
            (MasterAgreementItem::Material(our), MasterAgreementItem::Material(it)) => {
                our.markup.clone_from(&it.markup);
            }
            (
                MasterAgreementItem::ContractorMarkup(our),
                MasterAgreementItem::ContractorMarkup(it),
            ) => take_markup_item(our, it, &name())?,
            _ => {}
        }
    }
    Ok(())
}

fn take_markup_item(ours: &mut MarkupItem, theirs: &MarkupItem, name: &str) -> Result<(), Error> {
    ours.markup.clone_from(&theirs.markup);
    ours.discount_percent.clone_from(&theirs.discount_percent);
    take_texts(&mut ours.description, &theirs.description, name)
}

fn take_item(ours: &mut Item, theirs: &Item, name: &str) -> Result<(), Error> {
    ours.flags.not_offered.clone_from(&theirs.flags.not_offered);
    // Where the client asks for a markup, the price is that of the client.
    if ours.markup_requested.is_none() {
        ours.price.clone_from(&theirs.price);
    }
    ours.markup.clone_from(&theirs.markup);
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

/// Takes over the text complements of the bidder. `name` is the entry they
/// belong to, for error messages.
fn take_texts<'a>(
    ours: impl IntoIterator<Item = &'a mut Description>,
    theirs: impl IntoIterator<Item = &'a Description>,
    name: &str,
) -> Result<(), Error> {
    let answers = theirs.into_iter().flat_map(|it| find::<TextComplement>(it));
    let answers = answers.filter(|it| it.completed_by == Some(PartyRole::Bidder));
    let mut answers: Vec<_> = answers.collect();
    for description in ours {
        edit(description, &mut |our: &mut TextComplement| {
            let mine =
                |it: &&TextComplement| it.mark == our.mark && it.completed_by == our.completed_by;
            if let Some(at) = answers.iter().position(mine) {
                let answer = answers.remove(at);
                our.value.clone_from(&answer.value);
                our.body.clone_from(&answer.body);
                our.empty.clone_from(&answer.empty);
            }
        });
    }
    match answers.first() {
        Some(answer) => {
            let mark = answer.mark.as_deref().unwrap_or_default();
            Err(unknown(&format!("text complement {mark} of {name}")))
        }
        None => Ok(()),
    }
}
