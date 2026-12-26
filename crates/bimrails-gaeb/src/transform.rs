//! The methods of [`Document`](crate::Document) that convert it, join it with another
//! one or change the structure of the bill.
//!
//! They work on the model and never see XML. There is no converter per pair of
//! versions, because `convert` uses the same annotations as reading and writing.

mod convert;
mod join;
mod structure;

pub use structure::Place;
