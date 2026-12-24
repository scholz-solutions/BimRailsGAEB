//! Another version or phase: the document without what has no place there.
//!
//! The annotations of the model say what has a place. So a new field, version
//! or phase needs no change here.

use std::any::Any;
use std::fmt;

use super::{Loss, Transformation, Transformed, wording};
use crate::Error;
use crate::model::{Document, Phase, TextNode, Version};
use crate::node::{Node, Slot};
use crate::rules::{Cx, Holds, LinkKind, Member, holds};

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
        let mut cx = Cx::new(version, phase.code());
        if !holds(phase.allowed(), &cx) {
            let reason = format!("{:?} is not in version {}", phase.code(), version.number());
            return Err(Error::invalid("phase", reason));
        }
        // The schema of 3.1 is the same for all phases but 84. So it does not say
        // what belongs to a phase, but that of 3.2 does.
        if self.phase.is_some() && phase != Phase::Bid {
            cx.phases_of = version.max(Version::V3_2);
        }
        (document.version, document.phase) = (version, phase);
        wording::simplify(&mut document);
        let mut fitting = Fitting::default();
        fitting.fit(&mut document, &Path::Document, &cx);
        wording::adapt(&mut document);
        Ok(Transformed {
            document,
            losses: fitting.losses,
        })
    }
}

/// Fits the values of a document into a version and phase.
#[derive(Default)]
struct Fitting {
    losses: Vec<Loss>,
}

impl Fitting {
    /// Leaves out the parts of the value at `path` that have no place.
    fn fit(&mut self, node: &mut dyn Node, path: &Path<'_>, cx: &Cx<'_>) {
        // The path says where a value is, not which variant it is.
        let is_choice = node.variant().is_some();
        let mut fields: Vec<_> = (node.parts_mut().into_iter())
            .map(|(member, slot)| Field {
                path: if is_choice {
                    *path
                } else {
                    Path::Field(path, member.name)
                },
                member,
                slot,
                is_lost: false,
            })
            .collect();
        let present = fields.iter().filter(|field| field.is_present());
        let present: Vec<_> = present.map(|field| field.member.name).collect();
        let cx = &Cx {
            fields: &present,
            ..*cx
        };
        for field in &mut fields {
            let was_present = field.is_present();
            let (member, path) = (field.member, &field.path);
            (field.slot).retain(&mut |number, value| {
                self.keep(member, value, &path.of_value(member, number), cx)
            });
            field.is_lost = was_present && !field.is_present();
        }
        while let Some(i) = conflict(&fields, cx) {
            self.leave_out(&mut fields[i]);
        }
    }

    /// Leaves out all values of a field, and what is known of their parts.
    fn leave_out(&mut self, field: &mut Field<'_>) {
        let (member, path) = (field.member, &field.path);
        let outer = path.to_string();
        (self.losses).retain(|loss| !is_within(&loss.path, &outer));
        (field.slot).retain(&mut |number, _| {
            self.lose(&path.of_value(member, number), None);
            false
        });
        field.is_lost = true;
    }

    fn lose(&mut self, path: &Path<'_>, replacement: Option<String>) {
        self.losses.push(Loss {
            path: path.to_string(),
            replacement,
        });
    }

    /// Fits a value of the field or variant `member`; false if it has no place.
    fn keep(
        &mut self,
        member: &Member,
        value: &mut dyn Node,
        path: &Path<'_>,
        cx: &Cx<'_>,
    ) -> bool {
        let mut inner = member.cx(cx);
        if member.holds == Holds::Variant {
            // Whether the variant has a place is known from the field it is in.
            inner.has_place = cx.has_place;
        } else if let Some(variant) = value.variant() {
            let node = (value as &dyn Any).downcast_ref::<TextNode>();
            let moves = inner.has_place && node.is_some_and(wording::moves);
            inner.has_place = moves || variant.cx(&inner).has_place;
        }
        // Of a value that is always there, only the parts are left out.
        if !inner.has_place && !matches!(member.holds, Holds::Always | Holds::Variant) {
            self.lose(path, None);
            return false;
        }
        let suits = |value: &dyn Node| {
            holds(value.allowed(), &inner)
                && (value.text()).is_none_or(|text| member.rules.lists(text, &inner))
        };
        if !suits(value) {
            let is_replaced = value.substitute() && suits(value);
            let text = value.text().filter(|_| is_replaced);
            self.lose(path, text.map(str::to_owned));
            return is_replaced;
        }
        self.fit(value, path, &inner);
        true
    }
}

/// A field of a value that is fitted.
struct Field<'a> {
    member: &'static Member,
    slot: &'a mut dyn Slot,
    path: Path<'a>,
    /// It had a value, which has no place.
    is_lost: bool,
}

impl Field<'_> {
    /// A value that is always there stays even if it is lost.
    fn is_present(&self) -> bool {
        !self.is_lost && !self.slot.is_empty()
    }
}

/// A field that has no place because of another one: it needs one that was
/// lost, or comes after one that excludes it.
fn conflict(fields: &[Field<'_>], cx: &Cx<'_>) -> Option<usize> {
    let present = |i: &usize| fields[*i].is_present();
    (0..fields.len()).filter(present).find_map(|own| {
        let links = fields[own].member.rules.links.iter();
        let mut links = links.filter(|link| holds(link.when, cx));
        links.find_map(|link| match link.kind {
            LinkKind::Requires => {
                let is_lost = link.others.iter().any(|i| fields[*i].is_lost);
                (is_lost && !link.others.iter().any(present)).then_some(own)
            }
            LinkKind::Excludes => link.others.iter().copied().find(present),
        })
    })
}

/// The way from the document to a value.
#[derive(Clone, Copy)]
enum Path<'a> {
    Document,
    Field(&'a Self, &'static str),
    /// One of several values of a field.
    Number(&'a Self, usize),
}

impl Path<'_> {
    /// The path of a value of the field `member`, which is at this path.
    fn of_value(&self, member: &Member, number: usize) -> Path<'_> {
        match member.holds {
            Holds::Many => Path::Number(self, number),
            _ => *self,
        }
    }
}

impl fmt::Display for Path<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Document => Ok(()),
            Self::Field(Self::Document, name) => f.write_str(name),
            Self::Field(above, name) => write!(f, "{above}.{name}"),
            Self::Number(above, number) => write!(f, "{above}[{number}]"),
        }
    }
}

fn is_within(path: &str, outer: &str) -> bool {
    path.strip_prefix(outer)
        .is_some_and(|rest| rest.starts_with(['.', '[']))
}
