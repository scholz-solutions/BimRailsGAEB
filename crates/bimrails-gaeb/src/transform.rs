//! Transformations, which make a new document out of an old one.
//!
//! | Transformation | Effect |
//! |---|---|
//! | [`Convert`] | changes the version or phase |
//! | [`TakeOverBid`] | copies the answers of a bid into the tender |
//! | [`Move`], [`Insert`], [`Remove`] | change the structure of the bill |
//! | [`Renumber`] | renumbers the entries in their current order |
//! | a closure | changes values, e.g. with [`Document::edit`] |
//!
//! They work on the model and never see XML. There is no converter per pair of
//! versions, because [`Convert`] uses the same annotations as reading and
//! writing.

mod bid;
mod convert;
mod structure;

use std::fmt;

pub use bid::TakeOverBid;
pub use convert::Convert;
pub use structure::{Insert, Move, Place, Remove, Renumber};

use crate::Error;
use crate::model::Document;

/// A step that makes a new document out of an old one.
///
/// Closures of the type `Fn(&mut Document)` are transformations. So are slices
/// of transformations, which are applied in order.
///
/// # Examples
///
/// Making an order out of a tender and a bid:
///
/// ```
/// use bimrails_gaeb::{
///     Convert, Creation, Document, Error, Phase, TakeOverBid, Transformation, Transformed,
/// };
///
/// fn order(tender: Document, bid: Document) -> Result<Transformed, Error> {
///     let set_date = |document: &mut Document| {
///         document.creation = Creation {
///             date: Some("2026-12-24".to_owned()),
///             ..Creation::default()
///         };
///     };
///     let steps: [&dyn Transformation; 3] = [
///         &TakeOverBid::new(bid)?,
///         &Convert::to_phase(Phase::ContractAward),
///         &set_date,
///     ];
///     steps.apply(tender)
/// }
/// ```
pub trait Transformation {
    /// Transforms a document.
    ///
    /// # Errors
    ///
    /// If the document cannot be transformed at all. Content that has to be
    /// left out is not an error; it is listed in [`Transformed::losses`].
    fn apply(&self, document: Document) -> Result<Transformed, Error>;
}

/// The result of a [`Transformation`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct Transformed {
    /// The new document.
    pub document: Document,
    /// What was left out or replaced.
    pub losses: Vec<Loss>,
}

impl From<Document> for Transformed {
    /// A result without losses.
    fn from(document: Document) -> Self {
        Self {
            document,
            losses: Vec::new(),
        }
    }
}

/// Content that a [`Transformation`] left out or replaced.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Loss {
    /// The path of the value in the old document, e.g.
    /// `project.catalogue_assignments[1]`. Indices start at 0.
    pub path: String,
    /// The value it was replaced by, or `None` if it was left out.
    pub replacement: Option<String>,
}

impl fmt::Display for Loss {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.replacement {
            Some(text) => write!(f, "{}: replaced by {text:?}", self.path),
            None => write!(f, "{}: left out", self.path),
        }
    }
}

impl<F: Fn(&mut Document)> Transformation for F {
    fn apply(&self, mut document: Document) -> Result<Transformed, Error> {
        self(&mut document);
        Ok(document.into())
    }
}

impl Transformation for [&dyn Transformation] {
    fn apply(&self, document: Document) -> Result<Transformed, Error> {
        self.iter()
            .try_fold(document.into(), |mut done: Transformed, step| {
                let Transformed { document, losses } = step.apply(done.document)?;
                done.losses.extend(losses);
                Ok(Transformed { document, ..done })
            })
    }
}
