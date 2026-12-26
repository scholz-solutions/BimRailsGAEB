//! The methods of [`Document`](crate::Document) that convert it, take over a bid or
//! change the structure of the bill.
//!
//! They work on the model and never see XML. There is no converter per pair of
//! versions, because `convert` uses the same annotations as reading and writing.

mod bid;
mod convert;
mod structure;

use std::fmt;

pub use structure::Place;

/// Content that [`Document::convert`](crate::Document::convert) left out or replaced.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Loss {
    /// The path of the value in the old document, e.g.
    /// `project.catalogue_assignments[1]`. Indices start at 0.
    pub path: String,
    /// The value it was replaced by, or `None` if it was left out. A discount that became
    /// a percentage ends with ` %`.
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
