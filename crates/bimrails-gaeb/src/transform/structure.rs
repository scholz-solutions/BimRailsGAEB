//! Moving, inserting, removing and renumbering the entries of a bill.
//!
//! Entries are addressed by their identifier, which the schema requires for every
//! entry. References use it too, so they stay valid when the numbers change.

use crate::Error;
use crate::model::{
    BillOfQuantities, Breakdown, BreakdownKind, Content, Document, Entry, MasterAgreementItem,
};

/// A place in a bill of quantities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place<'a> {
    /// In front of the entry with this identifier.
    Before(&'a str),
    /// At the end of the category with this identifier.
    Into(&'a str),
    /// At the end of the top level of the bill.
    End,
}

impl Document {
    /// Moves an entry and everything in it to another place.
    ///
    /// The numbers do not change, so two entries may have the same number
    /// afterwards. [`renumber`](Self::renumber) assigns new ones.
    ///
    /// # Errors
    ///
    /// If the entry or the place does not exist, the place is inside the entry,
    /// or it does not accept entries of this kind; see
    /// [`insert_entry`](Self::insert_entry).
    pub fn move_entry(&mut self, id: &str, to: Place<'_>) -> Result<(), Error> {
        let bill = bill(self)?;
        let mut content = bill.content.clone();
        let entry = content.take(id)?;
        content.insert(entry, to)?;
        bill.content = content;
        self.calculate();
        Ok(())
    }

    /// Adds an entry to the bill of quantities.
    ///
    /// # Errors
    ///
    /// If the place does not exist or does not accept entries of this kind. A
    /// category contains either categories or items, never both. Remarks and
    /// performance descriptions can go anywhere.
    pub fn insert_entry(&mut self, entry: Entry, at: Place<'_>) -> Result<(), Error> {
        bill(self)?.content.insert(entry, at)?;
        self.calculate();
        Ok(())
    }

    /// Removes an entry and everything in it, and returns it.
    ///
    /// # Errors
    ///
    /// If the entry does not exist.
    pub fn remove_entry(&mut self, id: &str) -> Result<Entry, Error> {
        let entry = bill(self)?.content.take(id)?;
        self.calculate();
        Ok(entry)
    }

    /// Renumbers categories and all kinds of items in their current order. The
    /// numbers get leading zeros up to the length that the breakdown of the bill
    /// defines. Indices are removed, because every entry then has a number of its
    /// own. Remarks and performance descriptions keep their numbers.
    ///
    /// `step` is the distance between the numbers of two items, e.g. 10 to leave
    /// room for later additions. Categories are always numbered in steps of 1.
    ///
    /// Use it only before the bill is sent to anyone. GAEB requires the numbers of
    /// a tender (83) to stay the same in the bid (84), and those of an order (86)
    /// up to the invoice.
    ///
    /// # Errors
    ///
    /// If the step is 0, the breakdown has no level for an entry, or a number
    /// does not fit into its level.
    pub fn renumber(&mut self, step: u32) -> Result<(), Error> {
        if step == 0 {
            return Err(refuse("numbers need a step of at least 1"));
        }
        let bill = bill(self)?;
        let of_items = |level: &&Breakdown| level.kind == Some(BreakdownKind::Item);
        let of_categories = |level: &&Breakdown| {
            let kind = level.kind.as_ref();
            matches!(kind, Some(BreakdownKind::Lot | BreakdownKind::Level))
        };
        let levels = Levels {
            categories: &bill
                .breakdown
                .iter()
                .filter(of_categories)
                .collect::<Vec<_>>(),
            items: bill.breakdown.iter().find(of_items),
            step,
        };
        let mut content = bill.content.clone();
        levels.number(&mut content)?;
        bill.content = content;
        self.calculate();
        Ok(())
    }
}

/// The levels of the breakdown from a category downwards.
#[derive(Clone, Copy)]
struct Levels<'a> {
    categories: &'a [&'a Breakdown],
    items: Option<&'a Breakdown>,
    step: u32,
}

impl Levels<'_> {
    fn number(self, content: &mut Content) -> Result<(), Error> {
        let (mut categories, mut items) = (0, 0);
        let mut number_item = |(own, index): (&mut Option<String>, &mut Option<String>)| {
            items += u64::from(self.step);
            *own = Some(number(items, self.items, "items")?);
            *index = None;
            Ok(())
        };
        for entry in content.entries_mut() {
            match entry {
                Entry::Category(category) => {
                    let (own, below) = self.categories.split_first().unzip();
                    categories += 1;
                    category.number = Some(number(categories, own.copied(), "categories")?);
                    let below = Self {
                        categories: below.unwrap_or_default(),
                        ..self
                    };
                    if let Some(content) = &mut category.content {
                        below.number(content)?;
                    }
                }
                Entry::Item(it) => number_item((&mut it.number, &mut it.index))?,
                Entry::MarkupItem(it) => number_item((&mut it.number, &mut it.index))?,
                Entry::MasterAgreementItems(group) => {
                    let mut items = group.items.iter_mut().map(number_of);
                    items.try_for_each(&mut number_item)?;
                }
                Entry::Remark(_) | Entry::PerformanceDescription(_) => {}
            }
        }
        Ok(())
    }
}

/// The number and the index of an item for a master agreement.
fn number_of(item: &mut MasterAgreementItem) -> (&mut Option<String>, &mut Option<String>) {
    match item {
        MasterAgreementItem::Hourly(it) => (&mut it.number, &mut it.index),
        MasterAgreementItem::Material(it) => (&mut it.number, &mut it.index),
        MasterAgreementItem::ClientMarkup(it) | MasterAgreementItem::ContractorMarkup(it) => {
            (&mut it.number, &mut it.index)
        }
    }
}

/// The number, with leading zeros up to the length of the level.
fn number(number: u64, level: Option<&Breakdown>, of: &str) -> Result<String, Error> {
    let level = level.ok_or_else(|| refuse(format!("no level of the breakdown for {of}")))?;
    let length = level.length.as_deref().unwrap_or_default();
    let width = usize::from(length.trim_ascii().parse::<u8>().unwrap_or_default());
    let text = format!("{number:0width$}");
    if text.len() > width {
        let reason = format!("number {number} needs more than the {length:?} characters of {of}");
        return Err(refuse(reason));
    }
    Ok(text)
}

fn refuse(reason: impl Into<String>) -> Error {
    Error::new("bill_of_quantities", reason)
}

fn bill(document: &mut Document) -> Result<&mut BillOfQuantities, Error> {
    let bill = document.bill_of_quantities.as_mut();
    bill.ok_or_else(|| refuse("missing"))
}

/// Finding, removing and inserting entries by their identifier.
impl Content {
    /// The contents of the categories directly in this one.
    fn below(&mut self) -> impl Iterator<Item = &mut Self> {
        self.entries_mut()
            .iter_mut()
            .filter_map(|entry| match entry {
                Entry::Category(category) => category.content.as_mut(),
                _ => None,
            })
    }

    fn position(&self, id: &str) -> Option<usize> {
        let mut entries = self.entries().iter();
        entries.position(|entry| entry.id() == Some(id))
    }

    /// Removes the entry `id`, at any depth, and returns it.
    fn take(&mut self, id: &str) -> Result<Entry, Error> {
        let (content, position) =
            (self.around(id)).ok_or_else(|| refuse(format!("no entry with the ID {id:?}")))?;
        Ok(content.entries_mut().remove(position))
    }

    fn insert(&mut self, entry: Entry, at: Place<'_>) -> Result<(), Error> {
        let missing = |kind, id| refuse(format!("no {kind} with the ID {id:?} at another place"));
        let (content, position) = match at {
            Place::End => (self, None),
            Place::Into(id) => {
                let content = self.of_category(id);
                (content.ok_or_else(|| missing("category", id))?, None)
            }
            Place::Before(id) => {
                let around = self.around(id).ok_or_else(|| missing("entry", id))?;
                (around.0, Some(around.1))
            }
        };
        content.make_room(&entry)?;
        let entries = content.entries_mut();
        entries.insert(position.unwrap_or(entries.len()), entry);
        Ok(())
    }

    /// The content of the category `id`.
    fn of_category(&mut self, id: &str) -> Option<&mut Self> {
        let (content, position) = self.around(id)?;
        match &mut content.entries_mut()[position] {
            Entry::Category(it) => Some(it.content.get_or_insert_default()),
            _ => None,
        }
    }

    /// The content that holds the entry `id`, and the position of the entry in
    /// it.
    fn around(&mut self, id: &str) -> Option<(&mut Self, usize)> {
        match self.position(id) {
            Some(position) => Some((self, position)),
            None => self.below().find_map(|content| content.around(id)),
        }
    }

    /// Switches to categories or items, whichever `entry` needs. Fails if the
    /// content already has entries of the other kind.
    fn make_room(&mut self, entry: &Entry) -> Result<(), Error> {
        let is_category = |entry: &Entry| matches!(entry, Entry::Category(_));
        let is_item = |entry: &Entry| {
            matches!(
                entry,
                Entry::Item(_) | Entry::MarkupItem(_) | Entry::MasterAgreementItems(_)
            )
        };
        let own = self.entries_mut();
        if is_category(entry) {
            if own.iter().any(is_item) {
                return Err(refuse("a category cannot be next to items"));
            }
            *self = Self::Categories(std::mem::take(own));
        } else if is_item(entry) {
            if own.iter().any(is_category) {
                return Err(refuse("an item cannot be next to categories"));
            }
            *self = Self::Items(std::mem::take(own));
        }
        Ok(())
    }
}
