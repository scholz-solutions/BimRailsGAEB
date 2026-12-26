//! Generic access to the values inside a value of the model, for searching and
//! editing. `#[derive(Gaeb)]` implements [`Node`] for each type.

use std::any::Any;

use crate::calc::Computed;
use crate::rules::{Clause, Cond, Holds, Member};

/// A type of the model: a [`Document`](crate::Document) or a part of one.
///
/// [`edit`](crate::edit) and [`find_all`](crate::find_all) find values of these types
/// inside each other. Only the types of this crate can implement the trait.
#[expect(private_bounds, reason = "this seals the trait")]
pub trait Part: Node {}

/// A value of the model and the values inside it.
pub(crate) trait Node: Any {
    /// The fields of a struct or the content of a choice, in the order of their
    /// declaration.
    fn parts(&self) -> Vec<&dyn Slot> {
        Vec::new()
    }

    /// The same values for editing, each with its annotations.
    fn parts_mut(&mut self) -> Vec<(&'static Member, &mut dyn Slot)> {
        Vec::new()
    }

    /// The annotations of the current variant, if the type is a choice.
    fn variant(&self) -> Option<&'static Member> {
        None
    }

    /// The text of a value that has no parts.
    fn text(&self) -> Option<&str> {
        None
    }

    /// Where a value of a value list may be written.
    fn allowed(&self) -> Cond {
        &[Clause::ALWAYS]
    }

    /// Replaces a value of a value list by the one named in its annotation
    /// `instead`. Returns false if it has none.
    fn substitute(&mut self) -> bool {
        false
    }
}

impl Node for String {
    fn text(&self) -> Option<&str> {
        Some(self)
    }
}

/// The content of a field: one value or a container of values.
pub(crate) trait Slot {
    fn values(&self) -> Vec<&dyn Node>;

    fn is_empty(&self) -> bool {
        self.values().is_empty()
    }

    /// Calls `keep` with the index of each value and the value, and removes
    /// those for which it returns false. A field that always has a value keeps
    /// it.
    fn retain(&mut self, keep: &mut dyn FnMut(usize, &mut dyn Node) -> bool);

    /// Removes the calculated values.
    fn forget(&mut self) {
        self.retain(&mut |_, value| {
            forget(value);
            true
        });
    }
}

/// How many values a field of this type holds.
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

    fn retain(&mut self, keep: &mut dyn FnMut(usize, &mut dyn Node) -> bool) {
        for (number, value) in self.iter_mut().enumerate() {
            value.take_if(|value| !keep(number, value));
        }
    }
}

impl<T> Field for Computed<T> {
    const HOLDS: Holds = Holds::Computed;
}

/// Calculated fields are invisible to searching and editing.
impl<T: Default> Slot for Computed<T> {
    fn values(&self) -> Vec<&dyn Node> {
        Vec::new()
    }

    fn retain(&mut self, _: &mut dyn FnMut(usize, &mut dyn Node) -> bool) {}

    fn forget(&mut self) {
        *self = Self::default();
    }
}

impl Field for bool {
    const HOLDS: Holds = Holds::Nothing;
}

/// Information that is not in the XML.
impl Slot for bool {
    fn values(&self) -> Vec<&dyn Node> {
        Vec::new()
    }

    fn retain(&mut self, _: &mut dyn FnMut(usize, &mut dyn Node) -> bool) {}
}

/// Removes the calculated values in `node`.
pub(crate) fn forget(node: &mut dyn Node) {
    for (_, slot) in node.parts_mut() {
        slot.forget();
    }
}

/// Calls `change` for every value of type `T` in `node`, including `node`
/// itself. Inner values come first, so that a value inserted by `change` is not
/// changed again.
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

/// Returns every value of type `T` in `node`, including `node` itself, in the
/// order of [`edit`].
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
