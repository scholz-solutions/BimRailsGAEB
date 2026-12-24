//! Changes of the structure of a bill: entries go to another place, are added
//! or removed, and get new numbers.
//!
//! Entries are named by their identifier, which the schema requires for each
//! and which stays when the numbers change. References use it too, so they
//! still name the same entry afterwards.

use super::{Transformation, Transformed};
use crate::Error;
use crate::model::{BillOfQuantities, Breakdown, BreakdownKind, Content, Document, Entry};

/// A place in a bill of quantities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// In front of the entry with this identifier.
    Before(String),
    /// The end of the category with this identifier.
    EndOf(String),
    /// The end of the bill, on the top level.
    End,
}

/// Moves an entry with everything in it to another place, or to another
/// position in the same category.
///
/// The numbers stay, so two entries may have the same one afterwards;
/// [`Renumber`] gives new ones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    id: String,
    to: Place,
}

impl Move {
    /// Moves the entry with the identifier `id`.
    #[must_use]
    pub fn new(id: impl Into<String>, to: Place) -> Self {
        Self { id: id.into(), to }
    }
}

impl Transformation for Move {
    /// # Errors
    ///
    /// If the entry or the place does not exist, the place is in the entry
    /// itself, or it is not for entries of this kind; see [`Insert`].
    fn apply(&self, mut document: Document) -> Result<Transformed, Error> {
        let content = content(&mut document)?;
        let entry = take(content, &self.id).ok_or_else(|| unknown(&self.id))?;
        insert(content, entry, &self.to)?;
        Ok(document.into())
    }
}

/// Adds an entry to a bill of quantities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Insert {
    entry: Entry,
    at: Place,
}

impl Insert {
    /// Adds `entry` at a place.
    #[must_use]
    pub fn new(entry: Entry, at: Place) -> Self {
        Self { entry, at }
    }
}

impl Transformation for Insert {
    /// # Errors
    ///
    /// If the place does not exist or is not for entries of this kind: the
    /// schema allows either categories or items in a category, and both with
    /// remarks and performance descriptions.
    fn apply(&self, mut document: Document) -> Result<Transformed, Error> {
        insert(content(&mut document)?, self.entry.clone(), &self.at)?;
        Ok(document.into())
    }
}

/// Removes an entry with everything in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remove {
    id: String,
}

impl Remove {
    /// Removes the entry with the identifier `id`.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }
}

impl Transformation for Remove {
    /// # Errors
    ///
    /// If the entry does not exist.
    fn apply(&self, mut document: Document) -> Result<Transformed, Error> {
        take(content(&mut document)?, &self.id).ok_or_else(|| unknown(&self.id))?;
        Ok(document.into())
    }
}

/// Numbers categories, items and markup items by their order, as the
/// breakdown of the bill says: with leading zeros up to the length of the
/// level. An index is dropped, for each entry has a number of its own then.
///
/// Only for bills that nobody else has yet: GAEB demands that the numbers of a
/// tender (83) stay the same in the bid (84), and those of an order (86) up to
/// the invoice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Renumber {
    step: u32,
}

impl Renumber {
    /// Numbers items in steps of `step`, e.g. 10, so that others fit in
    /// between later; categories always in steps of 1.
    #[must_use]
    pub fn new(step: u32) -> Self {
        Self { step }
    }
}

impl Transformation for Renumber {
    /// # Errors
    ///
    /// If the step is 0, or the breakdown has no level for an entry or one
    /// that is too short for its number.
    fn apply(&self, mut document: Document) -> Result<Transformed, Error> {
        if self.step == 0 {
            return Err(refuse("numbers need a step of at least 1"));
        }
        let bill = bill(&mut document)?;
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
            step: self.step,
        };
        levels.number(&mut bill.content)?;
        Ok(document.into())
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
        for entry in entries(content) {
            match entry {
                Entry::Category(category) => {
                    let (own, below) = self.categories.split_first().unzip();
                    categories += 1;
                    category.number = Some(number(categories, own.copied(), "categories")?);
                    let below = Self {
                        categories: below.unwrap_or_default(),
                        ..self
                    };
                    category
                        .content
                        .as_mut()
                        .map_or(Ok(()), |c| below.number(c))?;
                }
                Entry::Item(item) => {
                    items += u64::from(self.step);
                    item.number = Some(number(items, self.items, "items")?);
                    item.index = None;
                }
                Entry::MarkupItem(item) => {
                    items += u64::from(self.step);
                    item.number = Some(number(items, self.items, "items")?);
                    item.index = None;
                }
                Entry::Remark(_) | Entry::PerformanceDescription(_) => {}
            }
        }
        Ok(())
    }
}

/// The number with as many characters as the level has.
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
    Error::invalid("bill_of_quantities", reason)
}

fn unknown(id: &str) -> Error {
    refuse(format!("no entry with the ID {id:?}"))
}

fn bill(document: &mut Document) -> Result<&mut BillOfQuantities, Error> {
    let bill = document.bill_of_quantities.as_mut();
    bill.ok_or_else(|| refuse("missing"))
}

fn content(document: &mut Document) -> Result<&mut Content, Error> {
    Ok(&mut bill(document)?.content)
}

fn entries(content: &mut Content) -> &mut Vec<Entry> {
    match content {
        Content::Categories(entries) | Content::Items(entries) => entries,
    }
}

/// The contents of the categories directly in `content`.
fn below(content: &mut Content) -> impl Iterator<Item = &mut Content> {
    entries(content).iter_mut().filter_map(|entry| match entry {
        Entry::Category(category) => category.content.as_mut(),
        _ => None,
    })
}

fn is(entry: &Entry, id: &str) -> bool {
    let own = match entry {
        Entry::Category(it) => &it.id,
        Entry::Item(it) => &it.id,
        Entry::MarkupItem(it) => &it.id,
        Entry::Remark(it) => &it.id,
        Entry::PerformanceDescription(it) => &it.id,
    };
    own.as_deref() == Some(id)
}

/// Takes the entry `id` out of the content or a category in it.
fn take(content: &mut Content, id: &str) -> Option<Entry> {
    let own = entries(content);
    if let Some(at) = own.iter().position(|entry| is(entry, id)) {
        return Some(own.remove(at));
    }
    below(content).find_map(|content| take(content, id))
}

fn insert(content: &mut Content, entry: Entry, at: &Place) -> Result<(), Error> {
    let (content, position) = match at {
        Place::End => {
            let end = entries(content).len();
            (content, end)
        }
        Place::EndOf(id) => {
            let content = content_of(content, id).ok_or_else(|| {
                refuse(format!("no category with the ID {id:?} at another place"))
            })?;
            let end = entries(content).len();
            (content, end)
        }
        Place::Before(id) => around(content, id)
            .ok_or_else(|| refuse(format!("no entry with the ID {id:?} at another place")))?,
    };
    make_room(content, &entry)?;
    entries(content).insert(position, entry);
    Ok(())
}

/// The content of the category `id`.
fn content_of<'a>(content: &'a mut Content, id: &str) -> Option<&'a mut Content> {
    entries(content).iter_mut().find_map(|entry| {
        let found = is(entry, id);
        let Entry::Category(category) = entry else {
            return None;
        };
        if found {
            Some(category.content.get_or_insert_default())
        } else {
            content_of(category.content.as_mut()?, id)
        }
    })
}

/// The content that has the entry `id`, and the position of the entry in it.
fn around<'a>(content: &'a mut Content, id: &str) -> Option<(&'a mut Content, usize)> {
    match entries(content).iter().position(|entry| is(entry, id)) {
        Some(position) => Some((content, position)),
        None => below(content).find_map(|content| around(content, id)),
    }
}

/// Makes the content one for the kind of `entry`, if nothing in it is against
/// that.
fn make_room(content: &mut Content, entry: &Entry) -> Result<(), Error> {
    let is_category = |entry: &Entry| matches!(entry, Entry::Category(_));
    let is_item = |entry: &Entry| matches!(entry, Entry::Item(_) | Entry::MarkupItem(_));
    let own = entries(content);
    if is_category(entry) {
        if own.iter().any(is_item) {
            return Err(refuse("a category cannot be next to items"));
        }
        *content = Content::Categories(std::mem::take(own));
    } else if is_item(entry) {
        if own.iter().any(is_category) {
            return Err(refuse("an item cannot be next to categories"));
        }
        *content = Content::Items(std::mem::take(own));
    }
    Ok(())
}
