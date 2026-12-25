//! Copies the answers of a bidder into the tender.
//!
//! A bid contains only what the bidder supplies, such as the prices. The work
//! itself is described in the tender, so an order needs both files.

use crate::Error;
use crate::model::{
    AwardInfo, BillOfQuantities, Content, Description, Document, Entry, Item, MarkupItem,
    PartyRole, Phase, SubDescription, TextComplement, Totals, WageChange, YesNo,
};
use crate::node::{edit, find};

impl Document {
    /// Copies the answers of a bid (84) into this tender. The same works for
    /// a time contract (84Z and 83Z).
    ///
    /// These are taken from the bid:
    ///
    /// - the bidder, the date of the bid, the currency and the cash discounts
    /// - prices, discounts, VAT rates if the bid gives them, time quantities, and the
    ///   price reduction and factors of a wage change
    /// - in a time contract, the markups and markdowns; the client sets the prices of
    ///   the items, except for hourly paid work
    /// - text complements of the bidder, comments, products, sustainability
    ///   indicators, and the marks of items that are not offered
    /// - quantities that the bidder had to determine
    ///
    /// Everything else stays as in the tender, because the bidder must not change
    /// it. Entries that the bid does not contain stay as they are.
    ///
    /// As GAEB requires, entries are matched by their ordinal numbers and text
    /// complements by their marks.
    ///
    /// The document keeps its phase. Use [`convert`](Self::convert) to turn the
    /// result into an order (86 or 86ZR).
    ///
    /// # Errors
    ///
    /// If `bid` has another phase than [`Phase::Bid`] or [`Phase::TimeContractBid`], or
    /// if it answers another tender: the identifiers of the bills differ, or the bid
    /// contains something that the tender does not, such as an item, a text complement
    /// or a wage change.
    pub fn take_over_bid(&mut self, bid: &Self) -> Result<(), Error> {
        if !matches!(bid.phase, Phase::Bid | Phase::TimeContractBid) {
            let reason = format!("{:?} is not the phase of a bid", bid.phase.code());
            return Err(Error::new("phase", reason));
        }
        let mut document = self.clone();
        document.contractor.clone_from(&bid.contractor);
        if let Some(award) = &bid.award {
            take_award(document.award.get_or_insert_default(), award)?;
        }
        match (&mut document.wage_change, &bid.wage_change) {
            (Some(ours), Some(theirs)) => take_wage_change(ours, theirs)?,
            (None, Some(_)) => return Err(unknown("wage_change", "the wage change")),
            (_, None) => {}
        }
        match (&mut document.bill_of_quantities, &bid.bill_of_quantities) {
            (Some(ours), Some(theirs)) => take_bill(ours, theirs, bid.phase)?,
            (None, Some(_)) => return Err(unknown(BILL, "the bill of quantities")),
            (_, None) => {}
        }
        document.calculate();
        *self = document;
        Ok(())
    }
}

const BILL: &str = "bill_of_quantities";

/// The error for something in the field `path` of the bid that the tender does not
/// have.
fn unknown(path: &str, what: &str) -> Error {
    Error::new(path, format!("{what} of the bid is not in the tender"))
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
        let position = position.ok_or_else(|| unknown(BILL, &name(their)))?;
        Ok((free.remove(position), their))
    };
    theirs.iter().map(partner).collect()
}

fn take_award(ours: &mut AwardInfo, theirs: &AwardInfo) -> Result<(), Error> {
    if let (Some(our), Some(their)) = (&ours.bill_id, &theirs.bill_id)
        && our != their
    {
        let reason = format!("the bid is for {their:?}, not for {our:?}");
        return Err(Error::new("award.bill_id", reason));
    }
    ours.bid_date.clone_from(&theirs.bid_date);
    ours.cash_discounts.clone_from(&theirs.cash_discounts);
    if theirs.currency.as_ref().is_some_and(|c| c.code.is_some()) {
        ours.currency.clone_from(&theirs.currency);
    }
    Ok(())
}

/// Pairs the groups in their order, because they have no key.
fn take_wage_change(ours: &mut WageChange, theirs: &WageChange) -> Result<(), Error> {
    if theirs.groups.len() > ours.groups.len() {
        let group = format!("group {} of the wage change", ours.groups.len() + 1);
        return Err(unknown("wage_change", &group));
    }
    ours.price_reduction.clone_from(&theirs.price_reduction);
    for (our, their) in ours.groups.iter_mut().zip(&theirs.groups) {
        our.factor.clone_from(&their.factor);
    }
    Ok(())
}

/// Takes over the totals. Without a VAT rate of the bidder, that of the client stays.
fn take_totals(ours: &mut Totals, theirs: &Totals) {
    let vat_percent = theirs.vat_percent.clone().or(ours.vat_percent.take());
    *ours = Totals {
        vat_percent,
        ..theirs.clone()
    };
}

fn take_bill(
    ours: &mut BillOfQuantities,
    theirs: &BillOfQuantities,
    phase: Phase,
) -> Result<(), Error> {
    take_totals(&mut ours.totals, &theirs.totals);
    let groups = pair(
        &mut ours.lot_groups,
        &theirs.lot_groups,
        |group| group.number.clone(),
        |group| format!("lot group {}", group.number.as_deref().unwrap_or_default()),
    )?;
    for (our, their) in groups {
        take_totals(&mut our.totals, &their.totals);
    }
    take_entries(
        ours.content.entries_mut(),
        theirs.content.entries(),
        "",
        phase,
    )
}

/// Kind, number and index. Entries without a number are paired in their order.
fn key(entry: &Entry) -> (&'static str, String, String) {
    let (kind, number, index) = match entry {
        Entry::Category(it) => ("category", &it.number, &None),
        Entry::Item(it) => ("item", &it.number, &it.index),
        Entry::MarkupItem(it) => ("markup item", &it.number, &it.index),
        Entry::Hourly(it) => ("hourly item", &it.number, &it.index),
        Entry::Material(it) => ("material item", &it.number, &it.index),
        Entry::ClientMarkup(it) => ("client markup", &it.number, &it.index),
        Entry::ContractorMarkup(it) => ("contractor markup", &it.number, &it.index),
        Entry::Remark(_) => ("remark", &None, &None),
        Entry::PerformanceDescription(it) => ("performance description", &it.number, &None),
    };
    // The white space around a number is not part of it.
    let text = |part: &Option<String>| part.as_deref().unwrap_or_default().trim_ascii().to_owned();
    (kind, text(number), text(index))
}

/// Takes over entries. `above` is the ordinal number of the category that holds
/// them, with a dot at the end; it is only used in error messages. `phase` is that
/// of the bid.
fn take_entries(
    ours: &mut [Entry],
    theirs: &[Entry],
    above: &str,
    phase: Phase,
) -> Result<(), Error> {
    let number = |entry: &Entry| {
        let (_, number, index) = key(entry);
        format!("{above}{number}{index}")
    };
    let name = |entry: &Entry| format!("{} {}", key(entry).0, number(entry));
    for (our, their) in pair(ours, theirs, key, name)? {
        let name = name(their);
        match (our, their) {
            (Entry::Category(our), Entry::Category(it)) => {
                take_totals(&mut our.totals, &it.totals);
                our.markup.clone_from(&it.markup);
                let mut none = Content::default();
                let ours = our.content.as_mut().unwrap_or(&mut none);
                let theirs = it.content.as_ref().map_or(&[][..], Content::entries);
                take_entries(
                    ours.entries_mut(),
                    theirs,
                    &format!("{}.", number(their)),
                    phase,
                )?;
            }
            (Entry::Item(our), Entry::Item(it)) | (Entry::Hourly(our), Entry::Hourly(it)) => {
                // In a time contract, only the price of hourly paid work is the bidder's.
                if phase == Phase::Bid || matches!(their, Entry::Hourly(_)) {
                    our.price.clone_from(&it.price);
                }
                take_item(our, it, &name)?;
            }
            (Entry::MarkupItem(our), Entry::MarkupItem(it))
            | (Entry::ContractorMarkup(our), Entry::ContractorMarkup(it)) => {
                take_markup_item(our, it, &name)?;
            }
            (Entry::Material(our), Entry::Material(it)) => our.markup.clone_from(&it.markup),
            (Entry::Remark(our), Entry::Remark(it)) => {
                take_texts(&mut our.description, &it.description, &name)?;
            }
            (Entry::PerformanceDescription(our), Entry::PerformanceDescription(it)) => {
                take_texts(&mut our.descriptions, &it.descriptions, &name)?;
            }
            // The bidder gives nothing for a markup of the client.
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
    ours.markup.clone_from(&theirs.markup);
    ours.time_quantity.clone_from(&theirs.time_quantity);
    ours.bidder_comments.clone_from(&theirs.bidder_comments);
    if theirs.vat_percent.is_some() {
        ours.vat_percent.clone_from(&theirs.vat_percent);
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
            Err(unknown(BILL, &format!("text complement {mark} of {name}")))
        }
        None => Ok(()),
    }
}
