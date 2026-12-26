//! The types of the model: one set for all versions and kinds of documents.
//!
//! The types follow the meaning of the data, not the structure of the XML. Each
//! meaning has one type, no matter where in a document it occurs. What the version
//! and phase of a document do not allow is still accepted;
//! [`Document::notices`] finds it, and [`Document::convert`] leaves it out.
//!
//! Values are kept as they were read, even if the schema does not allow them.
//! That is why required data is `Option`, numbers and dates are `String`, and
//! value lists have a variant `Other`.
//!
//! Fields of the type [`Computed`](crate::Computed) are calculated by
//! [`Document::calculate`].

// `docs/architecture.md` explains the `gaeb` annotations; `docs/model` shows the entities
// and how they refer to each other.

mod award;
mod bill_of_quantities;
mod calculation;
mod catalogue;
mod cost;
mod document;
mod invoice;
mod item;
mod order;
mod party;
mod price;
mod text;

use bimrails_gaeb_derive::Gaeb;

pub use award::*;
pub use bill_of_quantities::*;
pub(crate) use calculation::markup_or;
pub use catalogue::*;
pub use cost::*;
pub use document::*;
pub use invoice::*;
pub use item::*;
pub use order::*;
pub use party::*;
pub use price::*;
pub use text::*;

/// Yes or no. Some flags allow only `Yes` and are absent otherwise.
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
