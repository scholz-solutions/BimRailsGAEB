//! Puts what another document says about the entries of a bill into this one.
//!
//! A bid contains only what the bidder supplies, such as the prices. An alternative bid
//! also contains the entries that it changes, and an order for a change order those that it
//! adds. Entries belong together if they have the same ordinal number.

use std::collections::HashMap;

use super::structure::{drop_references, identify, ids, references};
use crate::Error;
use crate::model::{
    AlternativeBidStatus, AwardInfo, BillOfQuantities, Category, Content, Description, Document,
    DocumentKind, Entry, Item, PartyRole, SubDescription, TextComplement, Totals, WageChange,
    YesNo,
};
use crate::node::{edit, find};

impl Document {
    /// Takes over what `other` says about the bill of this document. The kind and everything
    /// else stay.
    ///
    /// From a bid come the answers of the bidder:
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
    /// An alternative bid also says which entries it changes, adds or drops. From any other
    /// document, all entries are taken as they are, but not the other fields of the bill and
    /// of the categories that both have.
    ///
    /// Entries are matched by their ordinal numbers and text complements by their marks.
    /// Numbers that differ only in leading zeros match too, unless this document contains
    /// both. Entries that `other` does not contain stay as they are.
    ///
    /// # Errors
    ///
    /// If a bid answers something that this document does not contain, such as an item, a
    /// text complement or a wage change. The document is then half changed.
    pub(crate) fn join(&mut self, other: &Self) -> Result<(), Error> {
        let mut other = other.clone();
        if other.kind.is_bid() {
            self.contractor = other.contractor;
            if let Some(award) = other.award {
                take_award(self.award.get_or_insert_default(), award);
            }
            match (&mut self.wage_change, &other.wage_change) {
                (Some(ours), Some(theirs)) => take_wage_change(ours, theirs)?,
                (None, Some(_)) => return Err(unknown("wage_change", "the wage change")),
                (_, None) => {}
            }
        }
        let ids_before = ids(self);
        if let Some(theirs) = &mut other.bill_of_quantities {
            // Only then, entries come into the document.
            if !other.kind.is_answer() {
                identify(theirs, self);
            }
            let Some(ours) = &mut self.bill_of_quantities else {
                return Err(unknown(BILL, "the bill of quantities"));
            };
            let mut join = Join {
                kind: other.kind,
                ids: HashMap::new(),
            };
            if other.kind.is_bid() {
                take_totals(ours, theirs)?;
            }
            join.contents(&mut ours.content, std::mem::take(&mut theirs.content))?;
            references(self, &mut |id| {
                if let Some(own) = join.ids.get(id) {
                    id.clone_from(own);
                }
                true
            });
        }
        drop_references(self, &ids_before);
        self.calculate();
        Ok(())
    }
}

/// Puts entries of a document of this kind into another one.
struct Join {
    kind: DocumentKind,
    /// The identifiers of replaced entries, by those of the entries in their place.
    ids: HashMap<String, String>,
}

/// What happens to the entry of the document with the same number.
enum Change {
    /// It gets the answers of the bidder.
    Answer,
    /// The other entry takes its place, or is added if there is none.
    Replace,
    Remove,
}

impl Join {
    /// What an entry of the other document does, whose mark in an alternative bid is `status`.
    fn change(&self, status: Option<&AlternativeBidStatus>) -> Change {
        match status {
            _ if self.kind.is_answer() => Change::Answer,
            _ if self.kind != DocumentKind::AlternativeBid => Change::Replace,
            None | Some(AlternativeBidStatus::Identical) => Change::Answer,
            Some(AlternativeBidStatus::NotApplicable) => Change::Remove,
            Some(_) => Change::Replace,
        }
    }

    fn contents(&mut self, ours: &mut Content, theirs: Content) -> Result<(), Error> {
        if ours.entries().is_empty() && matches!(theirs, Content::Items(_)) {
            *ours = Content::Items(Vec::new());
        }
        let theirs = match theirs {
            Content::Categories(entries) | Content::Items(entries) => entries,
        };
        let positions = pair(ours.entries(), &theirs, key);
        // The entries by their old position. A new one goes behind the one that it follows.
        let own = ours.entries_mut().drain(..).map(|entry| vec![entry]);
        let mut entries: Vec<_> = std::iter::once(Vec::new()).chain(own).collect();
        let mut last = 0;
        for (mut their, position) in theirs.into_iter().zip(positions) {
            let status = status_mut(&mut their).take();
            let change = self.change(status.as_ref());
            let Some(position) = position else {
                match change {
                    Change::Answer => return Err(unknown(BILL, &name(&their))),
                    Change::Replace => entries[last].push(their),
                    Change::Remove => {}
                }
                continue;
            };
            last = position + 1;
            if let Change::Remove = change {
                entries[last].clear();
                continue;
            }
            let Some(our) = entries[last].first_mut() else {
                continue;
            };
            match (change, our, their) {
                (change, Entry::Category(our), Entry::Category(it)) => {
                    self.category(our, it, &change)?;
                }
                (Change::Answer, our, their) => take_answers(our, &their, self.kind)?,
                (_, our, mut their) => {
                    let id = std::mem::replace(their.id_mut(), our.id_mut().clone());
                    self.ids.extend(id.zip(our.id_mut().take()));
                    *our = their;
                }
            }
        }
        *ours.entries_mut() = entries.into_iter().flatten().collect();
        Ok(())
    }

    /// The categories in a category that is replaced have marks of their own.
    fn category(
        &mut self,
        ours: &mut Category,
        mut theirs: Category,
        change: &Change,
    ) -> Result<(), Error> {
        let content = theirs.content.take();
        if self.kind.is_bid() {
            if let Change::Replace = change {
                theirs.content = ours.content.take();
                theirs.id.clone_from(&ours.id);
                *ours = theirs;
            } else {
                take_total(&mut ours.totals, &theirs.totals);
                ours.markup = theirs.markup;
            }
        }
        match content {
            Some(content) => self.contents(ours.content.get_or_insert_default(), content),
            None => Ok(()),
        }
    }
}

fn status_mut(entry: &mut Entry) -> &mut Option<AlternativeBidStatus> {
    match entry {
        Entry::Category(it) => &mut it.alternative_bid_status,
        Entry::Item(it) | Entry::Hourly(it) | Entry::Material(it) => &mut it.alternative_bid_status,
        Entry::MarkupItem(it) | Entry::ClientMarkup(it) | Entry::ContractorMarkup(it) => {
            &mut it.alternative_bid_status
        }
        Entry::Remark(it) => &mut it.alternative_bid_status,
        Entry::PerformanceDescription(it) => &mut it.alternative_bid_status,
    }
}

const BILL: &str = "bill_of_quantities";

/// The error for something in the field `path` of the bid that the tender does not
/// have.
fn unknown(path: &str, what: &str) -> Error {
    Error::new(path, format!("{what} of the bid is not in the tender"))
}

/// Kind, number and index of an entry. Those without a number are paired in their order.
type Key = (&'static str, String, String);

fn key_of(kind: &'static str, number: Option<&String>, index: Option<&String>) -> Key {
    // The white space around a number is not part of it.
    let text = |part: Option<&String>| part.map_or("", |it| it.trim_ascii()).to_owned();
    (kind, text(number), text(index))
}

/// The number without leading zeros. In a number with letters, they count.
fn without_zeros(number: String) -> String {
    match number.trim_start_matches('0') {
        _ if !number.bytes().all(|c| c.is_ascii_digit()) => number,
        "" if !number.is_empty() => "0".to_owned(),
        digits => digits.to_owned(),
    }
}

/// Returns for each of `theirs` the position of the first of `ours` that has the same key
/// and is not taken yet. For those left over, leading zeros do not matter.
fn pair<T>(ours: &[T], theirs: &[T], key: impl Fn(&T) -> Key) -> Vec<Option<usize>> {
    let mut free: Vec<_> = (0..ours.len()).collect();
    let mut positions = vec![None; theirs.len()];
    for is_exact in [true, false] {
        let key = |entry: &T| match key(entry) {
            (kind, number, index) if !is_exact => (kind, without_zeros(number), index),
            key => key,
        };
        for (position, their) in positions.iter_mut().zip(theirs) {
            if position.is_none() {
                let wanted = key(their);
                let at = free.iter().position(|our| key(&ours[*our]) == wanted);
                *position = at.map(|at| free.remove(at));
            }
        }
    }
    positions
}

fn take_award(ours: &mut AwardInfo, theirs: AwardInfo) {
    ours.bid_date = theirs.bid_date;
    ours.cash_discounts = theirs.cash_discounts;
    if theirs.currency.as_ref().is_some_and(|it| it.code.is_some()) {
        ours.currency = theirs.currency;
    }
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

/// Takes over a total. Without a VAT rate of the bidder, that of the client stays.
fn take_total(ours: &mut Totals, theirs: &Totals) {
    let vat_percent = theirs.vat_percent.clone().or(ours.vat_percent.take());
    *ours = Totals {
        vat_percent,
        ..theirs.clone()
    };
}

fn take_totals(ours: &mut BillOfQuantities, theirs: &BillOfQuantities) -> Result<(), Error> {
    take_total(&mut ours.totals, &theirs.totals);
    let positions = pair(&ours.lot_groups, &theirs.lot_groups, |group| {
        key_of("lot group", group.number.as_ref(), None)
    });
    for (their, position) in theirs.lot_groups.iter().zip(positions) {
        let position = position.ok_or_else(|| {
            let number = their.number.as_deref().unwrap_or_default();
            unknown(BILL, &format!("lot group {number}"))
        })?;
        take_total(&mut ours.lot_groups[position].totals, &their.totals);
    }
    Ok(())
}

fn key(entry: &Entry) -> Key {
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
    key_of(kind, number.as_ref(), index.as_ref())
}

/// Kind and number of an entry, for error messages.
fn name(entry: &Entry) -> String {
    let (kind, number, _) = key(entry);
    format!("{kind} {}", entry.full_number().unwrap_or(&number))
}

/// Takes over the answers in an entry other than a category. `kind` is that of the bid.
fn take_answers(ours: &mut Entry, theirs: &Entry, kind: DocumentKind) -> Result<(), Error> {
    let name = name(theirs);
    match (ours, theirs) {
        (Entry::Item(our), Entry::Item(it)) | (Entry::Hourly(our), Entry::Hourly(it)) => {
            // In a time contract, only the price of hourly paid work is the bidder's.
            if kind != DocumentKind::TimeContractBid || matches!(theirs, Entry::Hourly(_)) {
                our.price.clone_from(&it.price);
            }
            take_item(our, it, &name)
        }
        (Entry::MarkupItem(our), Entry::MarkupItem(it))
        | (Entry::ContractorMarkup(our), Entry::ContractorMarkup(it)) => {
            our.markup.clone_from(&it.markup);
            our.discount_percent.clone_from(&it.discount_percent);
            take_texts(&mut our.description, &it.description, &name)
        }
        (Entry::Material(our), Entry::Material(it)) => {
            our.markup.clone_from(&it.markup);
            Ok(())
        }
        (Entry::Remark(our), Entry::Remark(it)) => {
            take_texts(&mut our.description, &it.description, &name)
        }
        (Entry::PerformanceDescription(our), Entry::PerformanceDescription(it)) => {
            take_texts(&mut our.descriptions, &it.descriptions, &name)
        }
        // The bidder gives nothing for a markup of the client.
        _ => Ok(()),
    }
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
    let positions = pair(&ours.sub_descriptions, &theirs.sub_descriptions, |sub| {
        key_of("sub-description", sub.number.as_ref(), None)
    });
    for (their, position) in theirs.sub_descriptions.iter().zip(positions) {
        let name = sub_name(name, their);
        let position = position.ok_or_else(|| unknown(BILL, &name))?;
        let our = &mut ours.sub_descriptions[position];
        our.price.clone_from(&their.price);
        if our.quantity_to_be_determined == Some(YesNo::Yes)
            || our.quantity_requested == Some(YesNo::Yes)
        {
            our.quantity.clone_from(&their.quantity);
        }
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
