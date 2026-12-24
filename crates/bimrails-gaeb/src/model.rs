//! The central model. It follows the meaning of the data; the `gaeb`
//! annotations say where each field lives in the XML of each version, and which
//! versions and phases have a place for it. Field order is the order in which
//! elements are written.
//!
//! One type stands for one meaning, in all versions, phases and places. Where
//! places differ, e.g. an item and a markup item, the differences are rules of
//! the fields, not further types.
//!
//! Types with a key are entities: the key identifies them in the document and
//! in the documents of the next phases. All others are value objects, which
//! only their content distinguishes. `docs/model` shows all of them in a
//! diagram.
//!
//! Fields of the type `Computed` follow from others; `calculation` says how.
//!
//! Values the schema restricts are kept as read: required data is `Option`,
//! numbers and dates are `String` and value lists have an `Other` variant.

mod award;
mod bill_of_quantities;
mod calculation;
mod catalogue;
mod document;
mod item;
mod party;
mod price;
mod project;
mod text;

use bimrails_gaeb_derive::Gaeb;

pub use award::*;
pub use bill_of_quantities::*;
pub use catalogue::*;
pub use document::*;
pub use item::*;
pub use party::*;
pub use price::*;
pub use project::*;
pub use text::*;

/// Yes or no; some flags know only yes, or are absent.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum YesNo {
    /// Yes.
    #[gaeb(value = "Yes")]
    Yes,
    /// No.
    #[gaeb(value = "No")]
    No,
    /// A value outside the schema.
    #[gaeb(other)]
    Other(String),
}
