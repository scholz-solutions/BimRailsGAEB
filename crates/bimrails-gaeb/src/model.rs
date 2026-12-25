//! The central model: one set of types for all versions and phases.
//!
//! The types follow the meaning of the data, not the structure of the XML. The
//! `gaeb` annotations say where a field is located in the XML of each version,
//! and which versions and phases allow it. Elements are written in the order of
//! the fields.
//!
//! Each meaning has one type. If its rules differ between places, for example
//! between a text in an item and one in an address, the fields carry
//! conditions; there is no second type.
//!
//! `docs/model` shows all types in a diagram and explains which of them are
//! entities and which are value objects.
//!
//! Fields of the type `Computed` are calculated; see `calculation`.
//!
//! Values are kept as they were read, even if the schema does not allow them.
//! That is why required data is `Option`, numbers and dates are `String`, and
//! value lists have a variant `Other`.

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
