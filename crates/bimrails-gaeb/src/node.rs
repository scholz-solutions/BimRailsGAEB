//! Generic access to the values inside a value of the model, for searching and
//! editing. `#[derive(Gaeb)]` implements [`Node`] for each type.

use std::any::Any;

use crate::calc::{Compare, Computed, Figure};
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
    /// declaration, each with its annotations.
    fn parts(&self) -> Vec<(&'static Member, &dyn Slot)> {
        Vec::new()
    }

    /// The same values for editing.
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

    /// The texts of a value list, with the condition where each may be written.
    fn options(&self) -> &'static [(Cond, &'static str)] {
        &[]
    }

    /// Replaces a value of a value list by the one named in its annotation
    /// `instead`. Returns false if it has none.
    fn substitute(&mut self) -> bool {
        false
    }

    /// The value itself, also if it is in a [`Box`].
    fn inner(&self) -> &dyn Node
    where
        Self: Sized,
    {
        self
    }

    /// The same for editing.
    fn inner_mut(&mut self) -> &mut dyn Node
    where
        Self: Sized,
    {
        self
    }
}

/// A box is no value of its own. It keeps the types small that contain a rarely used value.
impl<T: Node> Node for Box<T> {
    fn inner(&self) -> &dyn Node {
        &**self
    }

    fn inner_mut(&mut self) -> &mut dyn Node {
        &mut **self
    }
}

impl Node for String {
    fn text(&self) -> Option<&str> {
        Some(self)
    }
}

impl Node for Figure {
    fn text(&self) -> Option<&str> {
        Some(self)
    }
}

impl Part for Figure {}

/// The content of a field: one value or a container of values.
pub(crate) trait Slot {
    /// The number of values, including the empty places of an array.
    fn size(&self) -> usize;

    /// The value with this index, unless the place is empty.
    fn value(&self, index: usize) -> Option<&dyn Node>;

    /// The result, if the field is calculated and has one.
    fn result(&self) -> Option<&dyn Any> {
        None
    }

    /// Calls `keep` with the index of each value and the value, and removes
    /// those for which it returns false. A field that always has a value keeps
    /// it.
    fn retain(&mut self, keep: &mut dyn FnMut(usize, &mut dyn Node) -> bool);

    /// Removes the result if the field is calculated.
    fn forget(&mut self) {}

    /// Compares the first result with what the file states if the field is calculated.
    fn compare(&mut self) {}

    /// Forgets what the file states if the field is calculated.
    fn forget_file(&mut self) {}

    /// What the file states and what was calculated instead, if they differ and the result
    /// is still the same.
    fn deviation(&self) -> Option<(String, String)> {
        None
    }
}

impl dyn Slot + '_ {
    /// The values with their indices.
    pub(crate) fn numbered(&self) -> impl Iterator<Item = (usize, &dyn Node)> {
        (0..self.size()).filter_map(|index| Some((index, self.value(index)?)))
    }

    pub(crate) fn values(&self) -> impl Iterator<Item = &dyn Node> {
        self.numbered().map(|(_, value)| value)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.values().next().is_none()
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
    fn size(&self) -> usize {
        1
    }

    fn value(&self, _: usize) -> Option<&dyn Node> {
        Some(self)
    }

    fn retain(&mut self, keep: &mut dyn FnMut(usize, &mut dyn Node) -> bool) {
        keep(0, self);
    }
}

impl<T: Node> Field for Option<T> {
    const HOLDS: Holds = Holds::One;
}

impl<T: Node> Slot for Option<T> {
    fn size(&self) -> usize {
        usize::from(self.is_some())
    }

    fn value(&self, _: usize) -> Option<&dyn Node> {
        self.as_ref().map(Node::inner)
    }

    fn retain(&mut self, keep: &mut dyn FnMut(usize, &mut dyn Node) -> bool) {
        self.take_if(|value| !keep(0, value.inner_mut()));
    }
}

impl<T: Node> Field for Vec<T> {
    const HOLDS: Holds = Holds::Many;
}

impl<T: Node> Slot for Vec<T> {
    fn size(&self) -> usize {
        self.len()
    }

    fn value(&self, index: usize) -> Option<&dyn Node> {
        self.get(index).map(|value| value as &dyn Node)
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
    fn size(&self) -> usize {
        N
    }

    fn value(&self, index: usize) -> Option<&dyn Node> {
        self.get(index)?.as_ref().map(|value| value as &dyn Node)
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
impl<T: Compare> Slot for Computed<T> {
    fn size(&self) -> usize {
        0
    }

    fn value(&self, _: usize) -> Option<&dyn Node> {
        None
    }

    fn result(&self) -> Option<&dyn Any> {
        (**self != T::default()).then_some(&**self)
    }

    fn retain(&mut self, _: &mut dyn FnMut(usize, &mut dyn Node) -> bool) {}

    fn forget(&mut self) {
        self.set(T::default());
    }

    fn compare(&mut self) {
        let result = (**self).clone();
        self.stated.take_if(|it| {
            let (stated, own) = &mut **it;
            *own = result;
            stated.differences(own).is_empty()
        });
    }

    fn forget_file(&mut self) {
        self.stated = None;
    }

    fn deviation(&self) -> Option<(String, String)> {
        let (stated, result) = &**self.stated.as_ref()?;
        // After an edit, the result can be another one.
        let differences = (*result == **self).then(|| stated.differences(result))?;
        let (stated, result): (Vec<_>, Vec<_>) = differences.into_iter().unzip();
        (!stated.is_empty()).then(|| (stated.join(", "), result.join(", ")))
    }
}

/// Calls `change` for every value in `node`, including `node` itself. Inner values come
/// first, so that a value inserted by `change` is not changed again. Before that, `prepare`
/// is called for each field of a value.
pub(crate) fn walk(
    node: &mut dyn Node,
    prepare: &mut dyn FnMut(&mut dyn Slot),
    change: &mut dyn FnMut(&mut dyn Any),
) {
    for (_, slot) in node.parts_mut() {
        prepare(slot);
        slot.retain(&mut |_, value| {
            walk(value, prepare, change);
            true
        });
    }
    change(node);
}

/// The identifier of a part of the document, or of the value of a choice.
pub(crate) fn id(node: &dyn Node) -> Option<&str> {
    let mut values = (node.parts().into_iter())
        .flat_map(|(member, slot)| slot.values().map(move |value| (member, value)));
    if node.variant().is_some() {
        return id(values.next()?.1);
    }
    let (_, value) = values.find(|(member, _)| member.is_id())?;
    value.text()
}

/// Removes the results of all calculated fields in `node`.
pub(crate) fn forget(node: &mut dyn Node) {
    walk(node, &mut |slot| slot.forget(), &mut |_| {});
}

/// Calls `change` for every value of type `T` in `node`, in the order of [`walk`].
pub(crate) fn edit<T: Part>(node: &mut dyn Node, change: &mut dyn FnMut(&mut T)) {
    walk(node, &mut |_| {}, &mut |value| {
        if let Some(value) = value.downcast_mut() {
            change(value);
        }
    });
}

/// Returns every value of type `T` in `node`, including `node` itself, in the
/// order of [`edit`].
pub(crate) fn find<T: Part>(node: &dyn Node) -> Vec<&T> {
    let mut found = Vec::new();
    collect(node, &mut found);
    found
}

fn collect<'a, T: Part>(node: &'a dyn Node, found: &mut Vec<&'a T>) {
    let slots = node.parts().into_iter().map(|(_, slot)| slot);
    for value in slots.flat_map(<dyn Slot>::values) {
        collect(value, found);
    }
    let node: &dyn Any = node;
    found.extend(node.downcast_ref::<T>());
}
