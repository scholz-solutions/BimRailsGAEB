//! Moving, inserting, removing and renumbering the entries of a bill.
//!
//! Entries are addressed by their identifier, which the schema requires for every
//! entry. References use it too, so they stay valid when the numbers change.

use std::collections::{HashMap, HashSet};

use crate::Error;
use crate::model::{
    BillOfQuantities, Breakdown, BreakdownKind, Content, CostElement, CostSection, Document, Entry,
    LotGroup, MarkupItem, Reference, ReferenceGroup, TextSource, Usage, WageChangePart,
};
use crate::node::{Node, edit, find};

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
        self.recalculate();
        Ok(())
    }

    /// Adds an entry to the bill of quantities, e.g. a new one, a copy of one that is
    /// already there, or one of another bill.
    ///
    /// The entry and those in it get a new identifier if they have none, or one that is
    /// already used in the document. References from one of them to another follow. All
    /// other references stay as they are: a copy of a markup item applies to the same
    /// items as the original. In an entry of another bill, they can lead to nothing or
    /// to something else here, e.g. to another catalogue. The numbers stay too;
    /// [`renumber`](Self::renumber) assigns new ones.
    ///
    /// # Errors
    ///
    /// If the place does not exist or does not accept entries of this kind. A
    /// category contains either categories or items, never both. Remarks and
    /// performance descriptions can go anywhere.
    pub fn insert_entry(&mut self, mut entry: Entry, at: Place<'_>) -> Result<(), Error> {
        identify(&mut entry, self);
        bill(self)?.content.insert(entry, at)?;
        self.recalculate();
        Ok(())
    }

    /// Removes an entry and everything in it, and returns it.
    ///
    /// It also disappears from the lists that name it: the lots of a lot group, the
    /// items of a markup item, the base items of an extended use, and the parts of a
    /// wage change. A lot group or a wage change with nothing left to apply to is
    /// removed too. A [`TextSource`] that names the entry stays: the text of that item
    /// is incomplete now, which nobody would notice without the reference.
    ///
    /// # Errors
    ///
    /// If the entry does not exist.
    pub fn remove_entry(&mut self, id: &str) -> Result<Entry, Error> {
        let before = ids(self);
        let entry = bill(self)?.content.take(id)?;
        drop_references(self, &before);
        self.recalculate();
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
        let mut number_item = |own: &mut Option<String>, index: &mut Option<String>| {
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
                Entry::Item(it) | Entry::Hourly(it) => number_item(&mut it.number, &mut it.index)?,
                Entry::MarkupItem(it) | Entry::ClientMarkup(it) | Entry::ContractorMarkup(it) => {
                    number_item(&mut it.number, &mut it.index)?;
                }
                Entry::Material(it) => number_item(&mut it.number, &mut it.index)?,
                Entry::Remark(_) | Entry::PerformanceDescription(_) => {}
            }
        }
        Ok(())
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

/// The identifiers of the bills, entries, lot groups and parts of the costs in `node`.
pub(super) fn ids(node: &dyn Node) -> HashSet<String> {
    let bills = find::<BillOfQuantities>(node).into_iter();
    let groups = find::<LotGroup>(node).into_iter();
    let entries = find::<Entry>(node).into_iter();
    let sections = find::<CostSection>(node).into_iter();
    let elements = find::<CostElement>(node).into_iter();
    (bills.map(|it| it.id.as_deref()))
        .chain(groups.map(|it| it.id.as_deref()))
        .chain(entries.map(Entry::id))
        .chain(sections.map(|it| it.id.as_deref()))
        .chain(elements.map(|it| it.id.as_deref()))
        .flatten()
        .map(str::to_owned)
        .collect()
}

/// Gives a new identifier to `entry` and the entries in it if they have none, or one
/// that `document` already uses. The references between them follow.
fn identify(entry: &mut Entry, document: &mut Document) {
    let mut used = ids(document);
    // A new identifier must not make a reference to a missing entry valid.
    let mut unfit = &used | &ids(entry);
    let mut collect = |id: &mut String| {
        unfit.insert(id.clone());
        true
    };
    references(document, &mut collect);
    references(entry, &mut collect);
    let mut free = (1_u64..).map(|number| format!("_{number}"));
    let mut names = HashMap::new();
    edit(entry, &mut |it: &mut Entry| {
        let old = it.id_mut().take();
        let own = old.clone().filter(|id| used.insert(id.clone()));
        let new = own.or_else(|| free.find(|id| !unfit.contains(id)));
        if let (Some(old), Some(new)) = (old, &new) {
            names.entry(old).or_insert_with(|| new.clone());
        }
        *it.id_mut() = new;
    });
    references(entry, &mut |id| {
        if let Some(new) = names.get(id) {
            id.clone_from(new);
        }
        true
    });
}

/// Removes the references to what the document no longer has. `before` are the
/// [`ids`] that it had.
pub(super) fn drop_references(document: &mut Document, before: &HashSet<String>) {
    let mut count = 0;
    loop {
        let gone = before - &ids(document);
        if gone.len() == count {
            return;
        }
        count = gone.len();
        // This can remove lot groups, to which others refer.
        references(document, &mut |id| !gone.contains(id));
    }
}

/// Calls `keep`, which may change it, with the target of every reference to something that
/// [`ids`] finds. Removes the references for which it returns false, and the lot
/// groups and wage changes that apply to nothing without them. The source of a text
/// always stays.
fn references(node: &mut dyn Node, keep: &mut dyn FnMut(&mut String) -> bool) {
    edit(node, &mut |it: &mut TextSource| {
        for id in [&mut it.item, &mut it.performance_description] {
            id.as_mut().map(&mut *keep);
        }
    });
    edit(node, &mut |it: &mut Usage| {
        it.base_items.retain_mut(&mut *keep);
    });
    edit(node, &mut |it: &mut MarkupItem| {
        it.items.retain_mut(&mut *keep);
        (it.marked_quantities).retain_mut(|it| it.item.as_mut().is_none_or(&mut *keep));
    });
    edit(node, &mut |it: &mut ReferenceGroup| {
        it.references.retain_mut(|it| match it {
            Reference::Item(it)
            | Reference::ItemCategory(it)
            | Reference::Element(it)
            | Reference::Category(it)
            | Reference::Dimension(it) => it.id.as_mut().is_none_or(&mut *keep),
            Reference::ConsortiumMember(_) | Reference::ProjectItem(_) => true,
        });
    });
    edit(node, &mut |it: &mut BillOfQuantities| {
        (it.lot_groups).retain_mut(|group| retain(&mut group.lots, &mut *keep));
    });
    edit(node, &mut |it: &mut Document| {
        let mut keep_part = |part: &mut WageChangePart| match part {
            WageChangePart::BillOfQuantities(id)
            | WageChangePart::Lot(id)
            | WageChangePart::LotGroup(id)
            | WageChangePart::Item(id) => keep(id),
        };
        it.wage_change.take_if(|change| {
            !retain(&mut change.groups, |group| {
                retain(&mut group.parts, &mut keep_part)
            })
        });
    });
}

/// Like [`Vec::retain_mut`]. Returns false if this removed all values.
fn retain<T>(values: &mut Vec<T>, keep: impl FnMut(&mut T) -> bool) -> bool {
    let was_empty = values.is_empty();
    values.retain_mut(keep);
    was_empty || !values.is_empty()
}

impl Entry {
    fn id_mut(&mut self) -> &mut Option<String> {
        match self {
            Self::Category(it) => &mut it.id,
            Self::Item(it) | Self::Hourly(it) => &mut it.id,
            Self::MarkupItem(it) | Self::ClientMarkup(it) | Self::ContractorMarkup(it) => {
                &mut it.id
            }
            Self::Material(it) => &mut it.id,
            Self::Remark(it) => &mut it.id,
            Self::PerformanceDescription(it) => &mut it.id,
        }
    }
}

/// Finding, removing and inserting entries by their identifier.
impl Content {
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
                let around = self.around(id);
                match around.map(|(content, position)| &mut content.entries_mut()[position]) {
                    Some(Entry::Category(it)) => (it.content.get_or_insert_default(), None),
                    _ => return Err(missing("category", id)),
                }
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

    /// The content that holds the entry `id`, at any depth, and the position of the
    /// entry in it.
    fn around(&mut self, id: &str) -> Option<(&mut Self, usize)> {
        let mut ids = self.entries().iter().map(Entry::id);
        if let Some(position) = ids.position(|own| own == Some(id)) {
            return Some((self, position));
        }
        self.entries_mut().iter_mut().find_map(|entry| match entry {
            Entry::Category(it) => it.content.as_mut()?.around(id),
            _ => None,
        })
    }

    /// Switches to categories or items, whichever `entry` needs. Fails if the
    /// content already has entries of the other kind.
    fn make_room(&mut self, entry: &Entry) -> Result<(), Error> {
        // `None` for entries that can be next to both.
        let is_category = |entry: &Entry| match entry {
            Entry::Category(_) => Some(true),
            Entry::Remark(_) | Entry::PerformanceDescription(_) => None,
            _ => Some(false),
        };
        let Some(wanted) = is_category(entry) else {
            return Ok(());
        };
        let own = self.entries_mut();
        if own.iter().filter_map(is_category).any(|it| it != wanted) {
            return Err(refuse("a category cannot be next to items"));
        }
        let own = std::mem::take(own);
        *self = if wanted {
            Self::Categories(own)
        } else {
            Self::Items(own)
        };
        Ok(())
    }
}
