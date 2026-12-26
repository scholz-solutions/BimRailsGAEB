//! Puts what another document says about the entries of a bill into this one.
//!
//! A bid contains only what the bidder supplies, such as the prices. An alternative bid
//! also contains the entries that it changes, and an order for a change order those that it
//! adds. Entries belong together if they have the same ordinal number.

use std::collections::{HashMap, HashSet, VecDeque};

use super::structure::{drop_references, identify, ids, references};
use crate::Error;
use crate::calc::Number;
use crate::format::without_zeros;
use crate::model::{
    AlternativeBidStatus, AwardInfo, BillOfQuantities, Category, Content, Description, Document,
    DocumentKind, Entry, Item, LotGroup, PartyRole, SubDescription, TextComplement, Totals,
    WageChange, YesNo,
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
    /// An alternative bid also says which entries it changes, adds or drops. It is complete,
    /// so an item or category that it does not contain is not offered and is removed.
    ///
    /// An order is for changes. It adds entries or replaces those with the same number, but
    /// one that is not approved replaces nothing. Each order has its own VAT rate, discounts
    /// and lump sums, so those of the bills and categories become part of the items, in
    /// percent. The VAT rate of this document stays where it is.
    ///
    /// Entries are matched by their ordinal numbers and text complements by their marks.
    /// Numbers that differ only in leading zeros match too, unless this document contains
    /// both. Remarks without a number can only be matched in a bid, by their order.
    ///
    /// # Errors
    ///
    /// If a bid answers something that this document does not contain, such as an item, a
    /// text complement or a wage change. The document is then half changed.
    pub(crate) fn join(&mut self, mut other: Self) -> Result<(), Error> {
        if other.kind.is_bid() {
            self.contractor = other.contractor.take();
            if let Some(award) = other.award.take() {
                take_award(self.award.get_or_insert_default(), award);
            }
            match (&mut self.wage_change, &other.wage_change) {
                (Some(ours), Some(theirs)) => take_wage_change(ours, theirs)?,
                (None, Some(_)) => return Err(unknown("wage_change", "the wage change")),
                (_, None) => {}
            }
        } else {
            self.discounts_to_items();
            other.discounts_to_items();
            other.rates_to_items();
        }
        let mut ids_before = ids(self);
        if let Some(theirs) = &mut other.bill_of_quantities {
            // Only then, entries come into the document.
            if !other.kind.is_answer() {
                identify(theirs, self);
                ids_before.extend(ids(theirs));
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
            if !other.kind.is_answer() {
                ours.take_catalogues(&theirs.catalogues);
            }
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

    /// Makes the discounts and lump sums of the bill and its categories part of the discounts
    /// of the items. Those that cannot be a percentage stay, for example without a total.
    pub(crate) fn discounts_to_items(&mut self) {
        /// A discount of 5 % is a markup of -5 %.
        fn markup(totals: &mut Totals, above: Option<Number>) -> Option<Number> {
            let own = totals.discount_in_percent();
            let all = own.and_then(|it| it.after_markup(above.unwrap_or(Number::ZERO)).ok());
            let Some(all) = all else { return above };
            totals.lump_sum = None;
            totals.discount_amount = None;
            totals.discount_percent = None;
            Some(all.negated())
        }
        self.calculate();
        let Some(bill) = &mut self.bill_of_quantities else {
            return;
        };
        let above = markup(&mut bill.totals, None);
        bill.content.hand_down(&above, &|above, entry| match entry {
            Entry::Category(it) => markup(&mut it.totals, *above),
            Entry::Item(it) => {
                above.map(|markup| it.add_markup(markup));
                None
            }
            _ => None,
        });
    }

    /// Gives the VAT rates of the bill and its categories to the items.
    pub(crate) fn rates_to_items(&mut self) {
        let Some(bill) = &mut self.bill_of_quantities else {
            return;
        };
        let rate = bill.totals.vat_percent.clone();
        bill.content.hand_down(&rate, &|above, entry| match entry {
            Entry::Category(it) => it.totals.vat_percent.clone().or_else(|| above.clone()),
            Entry::Item(it) => {
                it.vat_percent = it.vat_percent.take().or_else(|| above.clone());
                None
            }
            _ => None,
        });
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
        let mut theirs = match theirs {
            Content::Categories(entries) | Content::Items(entries) => entries,
        };
        if let Some(entry) = theirs.iter().find(|it| !it.is_text()) {
            ours.make_room(entry)?;
        }
        let statuses: Vec<_> = theirs.iter_mut().map(|it| status_mut(it).take()).collect();
        let our_keys: Vec<_> = ours.entries().iter().map(key).collect();
        let their_keys = theirs.iter().zip(&statuses).map(|(entry, status)| {
            let key = key(entry);
            // Without a number, only the order of the entries says which belong together.
            let is_known = self.kind.is_bid() && *status != Some(AlternativeBidStatus::New);
            (is_known || !key.number.is_empty()).then_some(key)
        });
        let their_keys: Vec<_> = their_keys.collect();
        let positions = pair(
            our_keys.iter().cloned().map(Some),
            their_keys.iter().cloned(),
        );
        // The entries by their old position, each with the new ones behind it.
        let own = ours.entries_mut().drain(..).map(|entry| vec![entry]);
        let mut entries: Vec<_> = std::iter::once(Vec::new()).chain(own).collect();
        if self.kind == DocumentKind::AlternativeBid {
            let kept: HashSet<_> = positions.iter().flatten().collect();
            for (position, own) in entries.iter_mut().skip(1).enumerate() {
                own.retain(|it| kept.contains(&position) || it.is_text());
            }
        }
        // A bid is complete, so new entries keep their place in it.
        let is_bid = self.kind.is_bid();
        let mut last = if is_bid { 0 } else { entries.len() - 1 };
        for (((their, status), key), position) in (theirs.into_iter().zip(statuses))
            .zip(their_keys)
            .zip(positions)
        {
            let change = self.change(status.as_ref());
            let Some(position) = position else {
                match change {
                    Change::Answer => return Err(unknown(BILL, &name(&their))),
                    Change::Replace => {
                        if let Some(key) = key.filter(|_| !is_bid) {
                            let before = our_keys.iter().rposition(|it| it.is_before(&key));
                            last = before.map_or(0, |position| position + 1);
                        }
                        entries[last].push(their);
                    }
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
            let is_approved = is_bid || their.is_approved();
            match (change, our, their) {
                (change, Entry::Category(our), Entry::Category(it)) => {
                    if is_approved && it.not_applicable == Some(YesNo::Yes) {
                        our.not_applicable = Some(YesNo::Yes);
                    }
                    self.category(our, it, &change)?;
                }
                (Change::Answer, our, their) => take_answers(our, &their, self.kind)?,
                _ if !is_approved => {}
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

/// By what entries belong together.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    kind: &'static str,
    /// Empty for an entry without a number.
    number: String,
    index: String,
}

impl Key {
    fn new(kind: &'static str, number: Option<&String>, index: Option<&String>) -> Self {
        // The white space around a number is not part of it.
        let text = |part: Option<&String>| part.map_or("", |it| it.trim_ascii()).to_owned();
        Self {
            kind,
            number: text(number),
            index: text(index),
        }
    }

    fn without_zeros(self) -> Self {
        let number = without_zeros(&self.number).to_owned();
        Self { number, ..self }
    }

    /// Whether the number is lower than another one.
    fn is_before(&self, other: &Self) -> bool {
        let rank = |key: &Self| {
            let number = without_zeros(&key.number).to_owned();
            (number.len(), number, key.index.clone())
        };
        !self.number.is_empty() && rank(self) < rank(other)
    }
}

/// Returns for each of `theirs` the position of the first of `ours` that has the same key
/// and is not taken yet. For those left over, leading zeros do not matter.
fn pair(
    ours: impl Iterator<Item = Option<Key>>,
    theirs: impl Iterator<Item = Option<Key>>,
) -> Vec<Option<usize>> {
    let (ours, theirs): (Vec<_>, Vec<_>) = (ours.collect(), theirs.collect());
    let mut positions = vec![None; theirs.len()];
    let mut taken = HashSet::new();
    let exact: fn(Key) -> Key = |key| key;
    for form in [exact, Key::without_zeros] {
        let mut free = HashMap::<_, VecDeque<_>>::new();
        for (position, our) in ours.iter().enumerate() {
            if let Some(our) = our
                && !taken.contains(&position)
            {
                let same = free.entry(form(our.clone())).or_default();
                same.push_back(position);
            }
        }
        for (position, their) in positions.iter_mut().zip(&theirs) {
            if position.is_none()
                && let Some(their) = their
            {
                let same = free.get_mut(&form(their.clone()));
                *position = same.and_then(VecDeque::pop_front);
                taken.extend(*position);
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
    let key = |group: &LotGroup| Some(Key::new("lot group", group.number.as_ref(), None));
    let positions = pair(
        ours.lot_groups.iter().map(key),
        theirs.lot_groups.iter().map(key),
    );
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
    Key::new(kind, number.as_ref(), index.as_ref())
}

/// Kind and number of an entry, for error messages.
fn name(entry: &Entry) -> String {
    let Key { kind, number, .. } = key(entry);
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
    let key = |sub: &SubDescription| Some(Key::new("sub-description", sub.number.as_ref(), None));
    let positions = pair(
        ours.sub_descriptions.iter().map(key),
        theirs.sub_descriptions.iter().map(key),
    );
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
