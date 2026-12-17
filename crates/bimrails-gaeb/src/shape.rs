//! How one XSD holds a type of the central model.
//!
//! The generated code has one function per central type to read it and one to
//! write it. A [`Shape`] tells them what the type looks like in one XSD: its
//! attributes, its child elements in the order of the XSD, how often each
//! may occur, and the shape of every child.

use crate::model::Facet;

/// No upper bound on the occurrences of a particle.
pub(crate) const UNBOUNDED: u32 = u32::MAX;

/// What a child element holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Text.
    Text,
    /// A decimal.
    Number,
    /// Any content, kept as XML.
    Xml,
    /// A type of the central model.
    Type,
}

/// An attribute of a type in one XSD.
pub(crate) struct Attribute {
    /// The field of the central type.
    pub(crate) field: u32,
    pub(crate) name: &'static str,
    /// The namespace, unless the attribute has none.
    pub(crate) namespace: Option<&'static str>,
}

impl Attribute {
    pub(crate) const fn new(field: u32, name: &'static str) -> Self {
        Self {
            field,
            name,
            namespace: None,
        }
    }

    pub(crate) const fn within(field: u32, name: &'static str, namespace: &'static str) -> Self {
        Self {
            field,
            name,
            namespace: Some(namespace),
        }
    }
}

/// A child element of a type in one XSD.
pub(crate) struct Slot {
    /// The field of the central type.
    pub(crate) field: u32,
    /// The name of the element in this XSD.
    pub(crate) name: &'static str,
    /// The namespace, unless it is the one of the XSD.
    pub(crate) namespace: Option<&'static str>,
    pub(crate) kind: Kind,
    shape: Option<&'static Shape>,
    min: u32,
    max: u32,
    /// Whether the type may hold more than one such element.
    pub(crate) many: bool,
    /// Whether the type must hold such an element.
    pub(crate) required: bool,
    length: Option<usize>,
    digits: Option<usize>,
    fraction: Option<usize>,
}

impl Slot {
    /// The shape of the child element; a simple value has none.
    pub(crate) fn shape(&self) -> &'static Shape {
        self.shape.unwrap_or(&SIMPLE)
    }

    /// The length and digit facets of a simple value.
    pub(crate) fn facets(&self) -> impl Iterator<Item = Facet> {
        let length = self.length.map(Facet::MaxLength);
        let digits = self.digits.map(Facet::TotalDigits);
        let fraction = self.fraction.map(Facet::FractionDigits);
        length.into_iter().chain(digits).chain(fraction)
    }
}

static SIMPLE: Shape = Shape::new(&[], Content::Text, &[]);

/// A sequence or a choice: the `len` particles after it are inside it.
pub(crate) struct Group {
    min: u32,
    max: u32,
    len: usize,
}

/// A part of a content model. The parts of a type are listed as the XSD
/// nests them: a group first, then what it holds.
pub(crate) enum Particle {
    Element(Slot),
    Sequence(Group),
    Choice(Group),
}

impl Particle {
    const fn element(field: u32, name: &'static str, kind: Kind, min: u32, max: u32) -> Self {
        Self::Element(Slot {
            field,
            name,
            namespace: None,
            kind,
            shape: None,
            min,
            max,
            many: false,
            required: false,
            length: None,
            digits: None,
            fraction: None,
        })
    }

    pub(crate) const fn text(field: u32, name: &'static str, min: u32, max: u32) -> Self {
        Self::element(field, name, Kind::Text, min, max)
    }

    pub(crate) const fn number(field: u32, name: &'static str, min: u32, max: u32) -> Self {
        Self::element(field, name, Kind::Number, min, max)
    }

    pub(crate) const fn xml(field: u32, name: &'static str, min: u32, max: u32) -> Self {
        Self::element(field, name, Kind::Xml, min, max)
    }

    pub(crate) const fn child(
        field: u32,
        name: &'static str,
        min: u32,
        max: u32,
        shape: &'static Shape,
    ) -> Self {
        match Self::element(field, name, Kind::Type, min, max) {
            Self::Element(slot) => Self::Element(Slot {
                shape: Some(shape),
                ..slot
            }),
            other => other,
        }
    }

    pub(crate) const fn sequence(min: u32, max: u32, len: usize) -> Self {
        Self::Sequence(Group { min, max, len })
    }

    pub(crate) const fn choice(min: u32, max: u32, len: usize) -> Self {
        Self::Choice(Group { min, max, len })
    }

    const fn with(self, change: Change) -> Self {
        let slot = match self {
            Self::Element(slot) => slot,
            other @ (Self::Sequence(_) | Self::Choice(_)) => return other,
        };
        Self::Element(match change {
            Change::Many => Slot { many: true, ..slot },
            Change::Required => Slot {
                required: true,
                ..slot
            },
            Change::Namespace(namespace) => Slot {
                namespace: Some(namespace),
                ..slot
            },
            Change::Length(max) => Slot {
                length: Some(max),
                ..slot
            },
            Change::Digits(max) => Slot {
                digits: Some(max),
                ..slot
            },
            Change::Fraction(max) => Slot {
                fraction: Some(max),
                ..slot
            },
        })
    }

    /// The type may hold more than one such element.
    pub(crate) const fn many(self) -> Self {
        self.with(Change::Many)
    }

    /// The type must hold such an element.
    pub(crate) const fn required(self) -> Self {
        self.with(Change::Required)
    }

    /// The element is of another namespace than the XSD's.
    pub(crate) const fn namespace(self, namespace: &'static str) -> Self {
        self.with(Change::Namespace(namespace))
    }

    /// The `maxLength` facet of the text.
    pub(crate) const fn length(self, max: usize) -> Self {
        self.with(Change::Length(max))
    }

    /// The `totalDigits` facet of the decimal.
    pub(crate) const fn digits(self, max: usize) -> Self {
        self.with(Change::Digits(max))
    }

    /// The `fractionDigits` facet of the decimal.
    pub(crate) const fn fraction(self, max: usize) -> Self {
        self.with(Change::Fraction(max))
    }

    const fn bounds(&self) -> (u32, u32) {
        match self {
            Self::Element(slot) => (slot.min, slot.max),
            Self::Sequence(group) | Self::Choice(group) => (group.min, group.max),
        }
    }

    // How many particles this one takes in the list, with what it holds.
    const fn size(&self) -> usize {
        match self {
            Self::Element(_) => 1,
            Self::Sequence(group) | Self::Choice(group) => group.len.saturating_add(1),
        }
    }
}

#[derive(Clone, Copy)]
enum Change {
    Many,
    Required,
    Namespace(&'static str),
    Length(usize),
    Digits(usize),
    Fraction(usize),
}

/// What a type holds besides its attributes.
pub(crate) enum Content {
    /// Nothing.
    Empty,
    /// Text.
    Text,
    /// Child elements.
    Elements(&'static [Particle]),
}

/// A choice the XSD requires an answer to: one of the fields must be there.
pub(crate) struct Choice {
    fields: u64,
    /// The names of the elements, for a message.
    pub(crate) name: &'static str,
}

impl Choice {
    pub(crate) const fn new(fields: &[u32], name: &'static str) -> Self {
        let mut mask = 0;
        let mut rest = fields;
        while let [field, tail @ ..] = rest {
            mask |= bit(*field);
            rest = tail;
        }
        Self { fields: mask, name }
    }

    /// Whether none of the fields in `have` answers the choice.
    pub(crate) const fn open(&self, have: u64) -> bool {
        self.fields & have == 0
    }
}

/// The bit of a field in a set of fields. A central type has at most 64.
pub(crate) const fn bit(field: u32) -> u64 {
    1_u64.wrapping_shl(field)
}

/// The set of the fields that are marked as present.
pub(crate) fn fields(present: &[(u32, bool)]) -> u64 {
    present
        .iter()
        .filter(|(_, present)| *present)
        .fold(0, |set, &(field, _)| set | bit(field))
}

/// A type of the central model as one XSD holds it.
pub(crate) struct Shape {
    pub(crate) attributes: &'static [Attribute],
    pub(crate) content: Content,
    pub(crate) choices: &'static [Choice],
    // The fields this XSD has a place for.
    fields: u64,
    // The particles inside the repeated group, as a range of the list.
    repeated: (usize, usize),
}

impl Shape {
    pub(crate) const fn new(
        attributes: &'static [Attribute],
        content: Content,
        choices: &'static [Choice],
    ) -> Self {
        let mut fields = 0;
        let mut rest = attributes;
        while let [attribute, tail @ ..] = rest {
            fields |= bit(attribute.field);
            rest = tail;
        }
        let mut repeated = (0, 0);
        let mut rest = match content {
            Content::Elements(particles) => particles,
            Content::Empty | Content::Text => &[],
        };
        let mut index: usize = 0;
        while let [particle, tail @ ..] = rest {
            index = index.saturating_add(1);
            match particle {
                Particle::Element(slot) => fields |= bit(slot.field),
                Particle::Sequence(group) | Particle::Choice(group)
                    if group.max > 1 && repeated.1 == 0 =>
                {
                    repeated = (index, index.saturating_add(group.len));
                }
                Particle::Sequence(_) | Particle::Choice(_) => {}
            }
            rest = tail;
        }
        Self {
            attributes,
            content,
            choices,
            fields,
            repeated,
        }
    }

    /// Whether this XSD has a place for the field.
    pub(crate) const fn has(&self, field: u32) -> bool {
        self.fields & bit(field) != 0
    }

    /// Whether the type holds text.
    pub(crate) const fn text(&self) -> bool {
        matches!(self.content, Content::Text)
    }

    /// The particles of the type; none if it holds no child elements.
    pub(crate) const fn particles(&self) -> &'static [Particle] {
        match self.content {
            Content::Elements(particles) => particles,
            Content::Empty | Content::Text => &[],
        }
    }

    /// The attribute of this name.
    pub(crate) fn attribute(
        &self,
        namespace: Option<&str>,
        name: &str,
    ) -> Option<&'static Attribute> {
        self.attributes
            .iter()
            .find(|a| a.name == name && a.namespace == namespace)
    }

    /// The attribute that holds the field.
    pub(crate) fn attribute_of(&self, field: u32) -> Option<&'static Attribute> {
        self.attributes.iter().find(|a| a.field == field)
    }

    /// The child element of this name; `namespace` is given for an element
    /// of another namespace than the XSD's.
    pub(crate) fn element(&self, namespace: Option<&str>, name: &str) -> Option<&'static Slot> {
        self.slots()
            .map(|(_, slot)| slot)
            .find(|slot| slot.name == name && slot.namespace == namespace)
    }

    /// The child element that holds the field, and whether it is part of
    /// the repeated group.
    pub(crate) fn slot(&self, field: u32) -> Option<(&'static Slot, bool)> {
        self.slots()
            .find(|(_, slot)| slot.field == field)
            .map(|(index, slot)| (slot, self.repeats(index)))
    }

    /// Where the XSD holds the elements of a field among its child
    /// elements: one place for all members of the repeated group.
    pub(crate) fn place(&self, field: u32) -> Option<usize> {
        let (index, _) = self.slots().find(|(_, slot)| slot.field == field)?;
        Some(if self.repeats(index) {
            self.repeated.0
        } else {
            index
        })
    }

    fn slots(&self) -> impl Iterator<Item = (usize, &'static Slot)> {
        self.particles()
            .iter()
            .enumerate()
            .filter_map(|(index, particle)| match particle {
                Particle::Element(slot) => Some((index, slot)),
                Particle::Sequence(_) | Particle::Choice(_) => None,
            })
    }

    const fn repeats(&self, index: usize) -> bool {
        self.repeated.0 <= index && index < self.repeated.1
    }

    /// What to write, in the order of the XSD: every child element outside
    /// the repeated group once, and the group as a whole.
    pub(crate) fn steps(&self) -> impl Iterator<Item = Step> {
        let mut seen = 0_u64;
        let mut group = false;
        self.slots().filter_map(move |(index, slot)| {
            if self.repeats(index) {
                return (!std::mem::replace(&mut group, true)).then_some(Step::Group);
            }
            let new = seen & bit(slot.field) == 0;
            seen |= bit(slot.field);
            new.then_some(Step::Element(slot))
        })
    }

    /// Whether the type has a repeated group.
    pub(crate) const fn has_group(&self) -> bool {
        self.repeated.1 > 0
    }

    /// Whether these child elements, named by their fields, are what the XSD
    /// allows, in number and order.
    pub(crate) fn admits(&self, fields: &[u32]) -> bool {
        occurrences(self.particles(), fields, 0) == Some(fields.len())
    }

    /// Whether the type holds these child elements: a type without child
    /// elements is not asked.
    pub(crate) fn fits(&self, fields: &[u32]) -> bool {
        !matches!(self.content, Content::Elements(_)) || self.admits(fields)
    }
}

/// A part of a type to write.
pub(crate) enum Step {
    /// A child element outside the repeated group.
    Element(&'static Slot),
    /// The repeated group.
    Group,
}

// XSD content models are deterministic (XML Schema 1.0 part 1, §3.8.6,
// Unique Particle Attribution): the next element decides which particle it
// belongs to. So each particle takes as many elements as it can.
//
// The occurrences of the first particle of `particles` in `fields` from
// `at`: the position after them, or `None` if they are too few.
fn occurrences(particles: &[Particle], fields: &[u32], mut at: usize) -> Option<usize> {
    let (particle, inside) = particles.split_first()?;
    let (min, max) = particle.bounds();
    let mut count = 0_u32;
    while count < max {
        match once(particle, inside, fields, at) {
            Some(next) if next > at => {
                at = next;
                count = count.saturating_add(1);
            }
            // An occurrence without elements: any number of them fits.
            Some(_) => {
                count = count.max(min);
                break;
            }
            None => break,
        }
    }
    (count >= min).then_some(at)
}

// One occurrence of a particle; `inside` starts with what a group holds.
fn once(particle: &Particle, inside: &[Particle], fields: &[u32], at: usize) -> Option<usize> {
    match particle {
        Particle::Element(slot) => {
            (fields.get(at) == Some(&slot.field)).then(|| at.saturating_add(1))
        }
        Particle::Sequence(group) => {
            let mut rest = inside.get(..group.len)?;
            let mut at = at;
            while let Some(first) = rest.first() {
                at = occurrences(rest, fields, at)?;
                rest = rest.get(first.size()..)?;
            }
            Some(at)
        }
        Particle::Choice(group) => {
            let mut rest = inside.get(..group.len)?;
            let mut empty = rest.is_empty();
            while let Some(first) = rest.first() {
                match occurrences(rest, fields, at) {
                    Some(next) if next > at => return Some(next),
                    Some(_) => empty = true,
                    None => {}
                }
                rest = rest.get(first.size()..)?;
            }
            empty.then_some(at)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Content, Particle, Shape, UNBOUNDED};

    // (A, B?, (C | D)*, E{1,2})
    static SHAPE: Shape = Shape::new(
        &[],
        Content::Elements(&[
            Particle::sequence(1, 1, 6),
            Particle::text(0, "A", 1, 1),
            Particle::text(1, "B", 0, 1),
            Particle::choice(0, UNBOUNDED, 2),
            Particle::text(2, "C", 1, 1),
            Particle::text(3, "D", 1, 1),
            Particle::text(4, "E", 1, 2),
        ]),
        &[],
    );

    #[test]
    fn admits_what_the_content_model_allows() {
        for fields in [&[0, 4][..], &[0, 1, 4], &[0, 2, 3, 2, 4, 4], &[0, 1, 3, 4]] {
            assert!(SHAPE.admits(fields), "{fields:?}");
        }
    }

    #[test]
    fn refuses_missing_repeated_and_misplaced_elements() {
        for fields in [
            &[][..],
            &[0],
            &[4],
            &[0, 1, 1, 4],
            &[0, 4, 4, 4],
            &[0, 4, 2],
            &[1, 0, 4],
        ] {
            assert!(!SHAPE.admits(fields), "{fields:?}");
        }
    }

    #[test]
    fn knows_its_fields_and_the_repeated_group() {
        assert!(SHAPE.has(3) && !SHAPE.has(5));
        assert_eq!(
            SHAPE.slot(2).map(|(slot, group)| (slot.name, group)),
            Some(("C", true))
        );
        assert_eq!(
            SHAPE.slot(4).map(|(slot, group)| (slot.name, group)),
            Some(("E", false))
        );
    }
}
