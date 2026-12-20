//! The central model. It follows the meaning of the data; the `gaeb`
//! annotations say where each field lives in the XML of each version and what
//! the XML schema of each version and phase allows when writing. Field order is
//! the order in which elements are written.
//!
//! Values the schema restricts are kept as read: required data is `Option`,
//! numbers and dates are `String` and value lists have an `Other` variant.

mod award;
mod bill_of_quantities;
mod catalogue;
mod document;
mod item;
mod party;
mod project;
mod text;

use bimrails_gaeb_derive::Gaeb;

pub use award::*;
pub use bill_of_quantities::*;
pub use catalogue::*;
pub use document::*;
pub use item::*;
pub use party::*;
pub use project::*;
pub use text::*;

/// Yes or no.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum YesNo {
    /// Yes.
    #[gaeb(value = "Yes")]
    Yes,
    /// No.
    #[gaeb(value = "No")]
    No,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}

/// A flag that is either set or absent.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum Yes {
    /// Yes.
    #[gaeb(value = "Yes")]
    Yes,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}
