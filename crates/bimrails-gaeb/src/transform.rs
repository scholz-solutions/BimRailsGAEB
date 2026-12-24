//! Transformations: what turns one document into another.
//!
//! | Transformation | does |
//! |---|---|
//! | [`Convert`] | takes the document to another version or phase |
//! | [`TakeOverBid`] | puts the answers of a bid into the tender |
//! | [`Move`], [`Insert`], [`Remove`] | change the structure of the bill |
//! | [`Renumber`] | numbers the entries by their order |
//! | a closure | changes values, e.g. with [`Document::edit`] |
//!
//! All of them work on the model, never on the XML. So a version needs no
//! conversion to each other version, only the annotations of the model that
//! reading and writing need anyway.

mod bid;
mod convert;
mod structure;
mod wording;

use std::fmt;

pub use bid::TakeOverBid;
pub use convert::Convert;
pub use structure::{Insert, Move, Place, Remove, Renumber};

use crate::Error;
use crate::model::Document;

/// A step that turns one document into another.
///
/// Closures that change a document are transformations, and so are lists of
/// transformations, which are applied one after the other.
///
/// # Examples
///
/// From the tender and a bid to the order:
///
/// ```
/// use bimrails_gaeb::{
///     Convert, Creation, Document, Error, Phase, TakeOverBid, Transformation, Transformed,
/// };
///
/// fn order(tender: Document, bid: Document) -> Result<Transformed, Error> {
///     let today = |document: &mut Document| {
///         document.creation = Creation {
///             date: Some("2026-12-24".to_owned()),
///             ..Creation::default()
///         };
///     };
///     let steps: [&dyn Transformation; 3] = [
///         &TakeOverBid::new(bid)?,
///         &Convert::to_phase(Phase::ContractAward),
///         &today,
///     ];
///     steps.apply(tender)
/// }
/// ```
pub trait Transformation {
    /// Transforms a document.
    ///
    /// # Errors
    ///
    /// If the transformation is not possible for this document at all. What
    /// only gets lost is no error, but in [`Transformed::losses`].
    fn apply(&self, document: Document) -> Result<Transformed, Error>;
}

/// The result of a [`Transformation`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct Transformed {
    /// The new document.
    pub document: Document,
    /// What the new document does not contain, in the order of the document.
    pub losses: Vec<Loss>,
}

impl From<Document> for Transformed {
    /// Without any losses.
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
    /// The fields down to the value in the document before, e.g.
    /// `project.catalogue_assignments[1]`; numbers start at 0.
    pub path: String,
    /// The value that is there instead; none if there is nothing.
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
