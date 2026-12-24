//! Access to the values within a value of the model, for changing them.
//!
//! `#[derive(Gaeb)]` implements [`Node`] for each type. What a change does is
//! up to the caller; so a new kind of change needs no change here or in the
//! model.

use std::any::Any;

use crate::calc::Computed;
use crate::fields::Member;
use crate::model::Document;
use crate::rules::{Clause, Cond};

/// A type of the model that [`Document::edit`] finds. It is sealed: only the
/// types of this crate implement it.
pub trait Part: Any + Sealed {}

/// Keeps other crates from implementing [`Part`]; not exported.
pub trait Sealed {}

/// A value of the model with the values in it.
pub(crate) trait Node: Any {
    /// The fields with their annotations, or the content of a choice, in the
    /// order in which they are written.
    fn parts(&mut self) -> Vec<(&'static Member, &mut dyn Slot)> {
        Vec::new()
    }

    /// The annotations of the variant, if the type is a choice of elements.
    fn variant(&self) -> Option<&'static Member> {
        None
    }

    /// The text of a value without parts.
    fn text(&self) -> Option<&str> {
        None
    }

    /// Where the value of a value list may be written.
    fn allowed(&self) -> Cond {
        &[Clause::ALWAYS]
    }

    /// Turns the value of a value list into the one that the annotation
    /// `instead` names; false if there is none.
    fn substitute(&mut self) -> bool {
        false
    }
}

impl Node for String {
    fn text(&self) -> Option<&str> {
        Some(self)
    }
}

/// The content of an empty element, e.g. a line break.
impl Node for () {}

/// A field: one value or a container of values.
pub(crate) trait Slot {
    fn is_empty(&self) -> bool;

    /// Visits the values with their numbers and removes those for which `keep`
    /// is false. A value that is always there stays.
    fn retain(&mut self, keep: &mut dyn FnMut(usize, &mut dyn Node) -> bool);
}

impl<T: Node> Slot for T {
    fn is_empty(&self) -> bool {
        false
    }

    fn retain(&mut self, keep: &mut dyn FnMut(usize, &mut dyn Node) -> bool) {
        keep(0, self);
    }
}

impl<T: Node> Slot for Option<T> {
    fn is_empty(&self) -> bool {
        self.is_none()
    }

    fn retain(&mut self, keep: &mut dyn FnMut(usize, &mut dyn Node) -> bool) {
        self.take_if(|value| !keep(0, value));
    }
}

impl<T: Node> Slot for Vec<T> {
    fn is_empty(&self) -> bool {
        self.is_empty()
    }

    fn retain(&mut self, keep: &mut dyn FnMut(usize, &mut dyn Node) -> bool) {
        let mut numbers = 0..;
        self.retain_mut(|value| keep(numbers.next().unwrap_or_default(), value));
    }
}

impl<T: Node, const N: usize> Slot for [Option<T>; N] {
    fn is_empty(&self) -> bool {
        self.iter().all(Option::is_none)
    }

    fn retain(&mut self, keep: &mut dyn FnMut(usize, &mut dyn Node) -> bool) {
        for (number, value) in self.iter_mut().enumerate() {
            value.take_if(|value| !keep(number, value));
        }
    }
}

/// Nothing to change: it follows from the other fields.
impl<T> Slot for Computed<T> {
    fn is_empty(&self) -> bool {
        true
    }

    fn retain(&mut self, _: &mut dyn FnMut(usize, &mut dyn Node) -> bool) {}
}

/// Calls `change` for every value of type `T` in `node` and for `node` itself,
/// inner ones first: so what a change puts in is not changed again.
pub(crate) fn edit<T: Part>(node: &mut dyn Node, change: &mut dyn FnMut(&mut T)) {
    for (_, slot) in node.parts() {
        slot.retain(&mut |_, value| {
            edit(value, change);
            true
        });
    }
    let node: &mut dyn Any = node;
    if let Some(value) = node.downcast_mut() {
        change(value);
    }
}

impl Document {
    /// Changes every value of one type, wherever it is in the document: the
    /// type of the parameter says which. Values within others come first.
    ///
    /// # Examples
    ///
    /// ```
    /// use bimrails_gaeb::{Document, Item};
    ///
    /// fn remove_prices(document: &mut Document) {
    ///     document.edit(|item: &mut Item| item.price = None);
    /// }
    /// ```
    pub fn edit<T: Part>(&mut self, mut change: impl FnMut(&mut T)) {
        edit(self, &mut change);
    }

    /// Copies of all values of one type, wherever they are in the document.
    ///
    /// # Examples
    ///
    /// ```
    /// use bimrails_gaeb::{Document, Item};
    ///
    /// fn items_without_price(document: &Document) -> usize {
    ///     let items = document.find::<Item>();
    ///     items.iter().filter(|item| item.price.is_none()).count()
    /// }
    /// ```
    #[must_use]
    pub fn find<T: Part + Clone>(&self) -> Vec<T> {
        let mut found = Vec::new();
        // Values are accessible only in what can be changed.
        self.clone().edit(|value: &mut T| found.push(value.clone()));
        found
    }
}
