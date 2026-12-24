//! Another version or phase: the document without what has no place there.
//!
//! The annotations of the model say what has a place. So a new field, version or phase needs no change here.

use std::any::Any;
use std::collections::HashSet;

use super::{Loss, Transformation, Transformed, wording};
use crate::Error;
use crate::fields::{Holds, Member, numbered};
use crate::model::{Document, Phase, TextNode, Version};
use crate::parts::{Node, Slot};
use crate::rules::{Cx, LinkKind, holds, value_not_allowed};
use crate::xml::Element;

/// Takes a document to another version, phase or both.
///
/// Content that the version or phase has no place for is left out and
/// reported as [`Loss`]. This is what makes one phase out of another: a tender
/// (83) made from a cost estimate (82) has no prices, and a bid (84) made from
/// a tender has the ordinal numbers, quantities and text complements to
/// answer, but no short texts.
///
/// Version 3.1 allows nearly the same content in all phases, even prices in a
/// tender. So a document of 3.1 that is taken to a phase keeps only what 3.2
/// allows there, also if it is in that phase already: while someone works on it,
/// it may have more. Only [`Convert::to_version`] leaves the phase alone.
///
/// The amounts depend only on what is in the document. Without the marks of an
/// alternative, for one, an item counts like any other.
///
/// What versions say in different ways is not lost and not reported: e.g.
/// nested lists, or text complements within a paragraph. Formatting that an
/// older version lacks becomes simpler there; the text stays.
///
/// Content is never made up or cut off. What the new version or phase requires
/// in addition, such as the bidder of a bid, or limits more, such as the
/// length of a name, is left to the caller. The same goes for
/// [`Document::creation`], which says who wrote a file and when.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Convert {
    version: Option<Version>,
    phase: Option<Phase>,
}

impl Convert {
    /// To a version and phase.
    #[must_use]
    pub fn to(version: Version, phase: Phase) -> Self {
        Self {
            version: Some(version),
            phase: Some(phase),
        }
    }

    /// To a version. The phase stays, with all that the version allows in it.
    #[must_use]
    pub fn to_version(version: Version) -> Self {
        Self {
            version: Some(version),
            phase: None,
        }
    }

    /// To a phase, in the same version.
    #[must_use]
    pub fn to_phase(phase: Phase) -> Self {
        Self {
            version: None,
            phase: Some(phase),
        }
    }
}

impl Transformation for Convert {
    /// # Errors
    ///
    /// If the version does not have the phase.
    fn apply(&self, mut document: Document) -> Result<Transformed, Error> {
        let phase = self.phase.unwrap_or(document.phase);
        let version = self.version.unwrap_or(document.version);
        let cx = &Cx::new(version, phase.code());
        let mut root = Element::new("GAEB");
        if !holds(phase.allowed(), &root, cx) {
            let reason = value_not_allowed(phase.code());
            return Err(Error::invalid("GAEB/Award/DP", reason));
        }
        (document.version, document.phase) = (version, phase);
        wording::simplify(&mut document);
        let mut fitting = Fitting {
            // The schema of 3.1 is the same for all phases but 84. So it does
            // not say what belongs to a phase, but that of 3.2 does.
            phases_of_3_2: self.phase.is_some() && version < Version::V3_2 && phase != Phase::Bid,
            losses: Vec::new(),
        };
        let place = Place {
            path: &root.name.clone(),
            element: &mut root,
            cx,
            exists: true,
            repeats: false,
        };
        fitting.fit(&mut document, place);
        wording::adapt(&mut document);
        Ok(Transformed {
            document,
            losses: outermost(fitting.losses),
        })
    }
}

/// The losses without those within an element that is left out as a whole: the
/// text and the attributes of an element are different fields of the model.
fn outermost(mut losses: Vec<Loss>) -> Vec<Loss> {
    let left_out = losses.iter().filter(|loss| loss.replacement.is_none());
    let left_out: HashSet<_> = left_out.map(|loss| loss.path.clone()).collect();
    losses.retain(|loss| {
        let mut above = loss.path.match_indices('/').map(|(i, _)| &loss.path[..i]);
        !above.any(|path| left_out.contains(path))
    });
    losses
}

type Field<'a> = (&'static Member, &'a mut dyn Slot);

/// A field that has no place because of another one: it needs one that was
/// `lost`, or comes after one that excludes it.
fn conflict(fields: &[Field<'_>], lost: &[bool], place: &Place<'_>) -> Option<usize> {
    // A value that is always there stays even if it is lost.
    let present = |i: &usize| !lost[*i] && !fields[*i].1.is_empty();
    (0..fields.len()).filter(present).find_map(|own| {
        let links = fields[own].0.rules.links.iter();
        let mut links = links.filter(|link| holds(link.when, place.element, place.cx));
        links.find_map(|link| match link.kind {
            LinkKind::Requires => {
                let gone = !link.others.iter().any(present) && link.others.iter().any(|i| lost[*i]);
                gone.then_some(own)
            }
            LinkKind::Excludes => link.others.iter().copied().find(present),
        })
    })
}

/// Fits the values of a document into a version and phase.
struct Fitting {
    /// Whether a phase contains only what it does in version 3.2.
    phases_of_3_2: bool,
    losses: Vec<Loss>,
}

/// Where the parts of a value are written.
struct Place<'a> {
    /// The element, with an empty child for each one of the original so far:
    /// conditions depend on them, and their numbers are those of the original.
    element: &'a mut Element,
    /// The context of the element; the conditions of its fields need its name.
    cx: &'a Cx<'a>,
    path: &'a str,
    /// Whether there is such a place; if not, all parts are left out.
    exists: bool,
    /// Whether the element may have several values with the same parts.
    repeats: bool,
}

impl Place<'_> {
    fn within(&self, label: &str) -> String {
        format!("{}/{label}", self.path)
    }
}

impl Fitting {
    /// Leaves out the parts of `node` that have no place.
    fn fit(&mut self, node: &mut dyn Node, place: Place<'_>) {
        let name = place.element.name.clone();
        let cx = &place.cx.at(&name);
        let mut place = Place { cx, ..place };
        let mut parts = node.parts();
        let mut lost = vec![false; parts.len()];
        for ((member, slot), lost) in parts.iter_mut().zip(&mut lost) {
            let empty = slot.is_empty();
            slot.retain(&mut |number, value| self.keep(member, number, value, &mut place));
            *lost = !empty && slot.is_empty();
        }
        while let Some(i) = conflict(&parts, &lost, &place) {
            self.leave_out_field(&mut parts[i], &place);
            lost[i] = true;
        }
    }

    fn leave_out_field(&mut self, (member, slot): &mut Field<'_>, place: &Place<'_>) {
        slot.retain(&mut |number, _| {
            let number = (member.holds == Holds::Many).then_some(number);
            let label = member.label(place.element, place.cx, number);
            self.leave_out(place.within(&label));
            false
        });
    }

    fn leave_out(&mut self, path: String) {
        self.losses.push(Loss {
            path,
            replacement: None,
        });
    }

    /// Fits a value of the field `member`; false if it has no place.
    fn keep(
        &mut self,
        member: &'static Member,
        number: usize,
        value: &mut dyn Node,
        place: &mut Place<'_>,
    ) -> bool {
        let names = member.path(place.element, place.cx);
        let above = match names {
            [] => names,
            [above @ .., "."] => above,
            _ => return self.keep_element(member, number, value, place, false),
        };
        // The value has no element of its own, but its parts have.
        let exists = place.exists && self.has_place(member, place);
        let cx = &member.cx(place.element, place.cx);
        let path = &above
            .iter()
            .fold(place.path.to_owned(), |path, name| format!("{path}/{name}"));
        let element = place.element.descend(above);
        let name = element.name.clone();
        let mut inner = Place {
            element,
            cx: &cx.at(&name),
            path,
            exists,
            repeats: member.holds == Holds::Many || names.is_empty() && place.repeats,
        };
        let Some(variant) = value.variant() else {
            self.fit(value, inner);
            return exists;
        };
        let node = (value as &dyn Any).downcast_ref::<TextNode>();
        let moves = exists && node.is_some_and(wording::moves);
        let Some((_, content)) = value.parts().pop() else {
            return self.keep_element(variant, 0, &mut (), &mut inner, moves);
        };
        let mut keep = true;
        content.retain(&mut |_, content| {
            keep = self.keep_element(variant, 0, content, &mut inner, moves);
            keep
        });
        keep
    }

    /// Fits a value that is an element or attribute of its own. If it `moves`,
    /// it has a place, though not this one.
    fn keep_element(
        &mut self,
        member: &'static Member,
        number: usize,
        value: &mut dyn Node,
        place: &mut Place<'_>,
        moves: bool,
    ) -> bool {
        let exists = moves || place.exists && self.has_place(member, place);
        let cx = &member.cx(place.element, place.cx);
        let Some((last, wrappers)) = member.path(place.element, place.cx).split_last() else {
            return exists;
        };
        // Each of several attributes is in an element of its own.
        let (counted, wrappers) = match wrappers.split_last() {
            Some((own, above)) if member.holds != Holds::One && last.starts_with('@') => {
                (*own, above)
            }
            _ => (*last, wrappers),
        };
        let parent = place.element.descend(wrappers);
        let name = numbered(counted, number);
        let before = parent.children.iter().filter(|c| c.name == name).count();
        parent.children.push(Element::new(name));
        let number = match member.holds {
            Holds::One if before == 0 && !place.repeats => None,
            _ if last.ends_with('#') => Some(number),
            _ => Some(before),
        };
        let path = place.within(&member.label(place.element, place.cx, number));
        let mut child = Element::new(numbered(last, 0));
        let suits = |value: &dyn Node| {
            holds(value.allowed(), &child, cx)
                && (value.text()).is_none_or(|text| member.rules.lists(text, &child, cx))
        };
        if !exists {
            self.leave_out(path);
            return false;
        }
        if !suits(value) {
            let replaced = value.substitute() && suits(value);
            self.losses.push(Loss {
                path,
                replacement: value.text().filter(|_| replaced).map(str::to_owned),
            });
            return replaced;
        }
        let place = Place {
            element: &mut child,
            cx,
            path: &path,
            exists,
            repeats: false,
        };
        self.fit(value, place);
        true
    }

    /// Whether the version and phase have the field or variant.
    fn has_place(&self, member: &Member, place: &Place<'_>) -> bool {
        let (rules, element) = (&member.rules, &*place.element);
        let cx_3_2 = &Cx {
            version: Version::V3_2,
            ..*place.cx
        };
        rules.has_place(element, place.cx)
            && !(self.phases_of_3_2 && holds(rules.forbidden, element, cx_3_2))
    }
}
