//! Access to the values within a value of the model, to find and change them.
//!
//! `#[derive(Gaeb)]` implements [`Node`] for each type. What is searched for or
//! changed is up to the caller; so a new kind of change needs no change here or
//! in the model.

use std::any::Any;

use crate::calc::Computed;
use crate::rules::{Clause, Cond, Holds, Member};

/// A type of the model that
/// [`Document::edit`](crate::Document::edit) finds. It is sealed: only the
/// types of this crate implement it.
pub trait Part: Any + Sealed {}

/// Keeps other crates from implementing [`Part`]; not exported.
pub trait Sealed {}

/// What the annotations say about the fields of a struct, or about the variants
/// of a choice.
pub(crate) trait Members {
    const MEMBERS: &'static [Member];
}

/// A value of the model with the values in it.
pub(crate) trait Node: Any {
    /// The fields, or the content of a choice, in the order of their
    /// declaration.
    fn parts(&self) -> Vec<&dyn Slot> {
        Vec::new()
    }

    /// The same with their annotations, to change them.
    fn parts_mut(&mut self) -> Vec<(&'static Member, &mut dyn Slot)> {
        Vec::new()
    }

    /// The annotations of the variant, if the type is a choice.
    fn variant(&self) -> Option<&'static Member> {
        None
    }

    /// The text of a value without parts.
    fn text(&self) -> Option<&str> {
        None
    }

    /// Where the value of a value list has a place.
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

/// A field: one value or a container of values.
pub(crate) trait Slot {
    fn values(&self) -> Vec<&dyn Node>;

    fn is_empty(&self) -> bool;

    /// Visits the values with their numbers and removes those for which `keep`
    /// is false. A value that is always there stays.
    fn retain(&mut self, keep: &mut dyn FnMut(usize, &mut dyn Node) -> bool);
}

/// How many values a type of a field holds.
pub(crate) trait Field {
    const HOLDS: Holds;
}

impl<T: Node> Field for T {
    const HOLDS: Holds = Holds::Always;
}

impl<T: Node> Slot for T {
    fn values(&self) -> Vec<&dyn Node> {
        vec![self]
    }

    fn is_empty(&self) -> bool {
        false
    }

    fn retain(&mut self, keep: &mut dyn FnMut(usize, &mut dyn Node) -> bool) {
        keep(0, self);
    }
}

impl<T: Node> Field for Option<T> {
    const HOLDS: Holds = Holds::One;
}

impl<T: Node> Slot for Option<T> {
    fn values(&self) -> Vec<&dyn Node> {
        self.iter().map(|value| value as &dyn Node).collect()
    }

    fn is_empty(&self) -> bool {
        self.is_none()
    }

    fn retain(&mut self, keep: &mut dyn FnMut(usize, &mut dyn Node) -> bool) {
        self.take_if(|value| !keep(0, value));
    }
}

impl<T: Node> Field for Vec<T> {
    const HOLDS: Holds = Holds::Many;
}

impl<T: Node> Slot for Vec<T> {
    fn values(&self) -> Vec<&dyn Node> {
        self.iter().map(|value| value as &dyn Node).collect()
    }

    fn is_empty(&self) -> bool {
        self.is_empty()
    }

    fn retain(&mut self, keep: &mut dyn FnMut(usize, &mut dyn Node) -> bool) {
        let mut numbers = 0..;
        self.retain_mut(|value| keep(numbers.next().unwrap_or_default(), value));
    }
}

impl<T: Node, const N: usize> Field for [Option<T>; N] {
    const HOLDS: Holds = Holds::Many;
}

impl<T: Node, const N: usize> Slot for [Option<T>; N] {
    fn values(&self) -> Vec<&dyn Node> {
        let values = self.iter().flatten();
        values.map(|value| value as &dyn Node).collect()
    }

    fn is_empty(&self) -> bool {
        self.iter().all(Option::is_none)
    }

    fn retain(&mut self, keep: &mut dyn FnMut(usize, &mut dyn Node) -> bool) {
        for (number, value) in self.iter_mut().enumerate() {
            value.take_if(|value| !keep(number, value));
        }
    }
}

impl<T> Field for Computed<T> {
    const HOLDS: Holds = Holds::Computed;
}

/// Nothing to find or change: it follows from the other fields.
impl<T> Slot for Computed<T> {
    fn values(&self) -> Vec<&dyn Node> {
        Vec::new()
    }

    fn is_empty(&self) -> bool {
        true
    }

    fn retain(&mut self, _: &mut dyn FnMut(usize, &mut dyn Node) -> bool) {}
}

/// Calls `change` for every value of type `T` in `node` and for `node` itself,
/// inner ones first: so what a change puts in is not changed again.
pub(crate) fn edit<T: Part>(node: &mut dyn Node, change: &mut dyn FnMut(&mut T)) {
    for (_, slot) in node.parts_mut() {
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

/// Every value of type `T` in `node` and `node` itself, in the order of
/// [`edit`].
pub(crate) fn find<T: Part>(node: &dyn Node) -> Vec<&T> {
    let mut found = Vec::new();
    collect(node, &mut found);
    found
}

fn collect<'a, T: Part>(node: &'a dyn Node, found: &mut Vec<&'a T>) {
    for value in node.parts().into_iter().flat_map(Slot::values) {
        collect(value, found);
    }
    let node: &dyn Any = node;
    found.extend(node.downcast_ref::<T>());
}
