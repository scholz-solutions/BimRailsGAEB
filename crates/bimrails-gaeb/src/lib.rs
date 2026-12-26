//! Reads, edits and writes GAEB DA XML, the format in which the German
//! construction industry exchanges bills of quantities.
//!
//! [`Document::from_xml`] reads a file and [`Document::to_xml`] writes it. The same
//! types serve all versions (3.1 to 3.4) and all kinds of documents, from the cost
//! determination to the invoice: see [`DocumentKind`]. They are in the module [`model`].
//!
//! [`Document::notices`] says what is missing or wrong for the version and kind.
//!
//! A [`WorkPackage`] holds all documents about one bill of quantities, and creates the
//! next one from them.
//!
//! # Examples
//!
//! Making an order out of a tender and a bid:
//!
//! ```
//! use bimrails_gaeb::model::Creation;
//! use bimrails_gaeb::{Document, Error, WorkPackage};
//!
//! fn order(tender: &[u8], bid: &[u8], today: &str) -> Result<String, Error> {
//!     let mut package = WorkPackage::default();
//!     package.add(Document::from_xml(tender)?);
//!     let bid = package.add(Document::from_xml(bid)?);
//!     let (mut order, _changes) = package.create_order(&bid, None)?;
//!     // GAEB requires the date and the name of the program that writes the file.
//!     order.creation = Creation {
//!         date: Some(today.to_owned()),
//!         software: Some("My program".to_owned()),
//!         ..Creation::default()
//!     };
//!     order.to_xml()
//! }
//! ```

#![forbid(unsafe_code)]

// Which module does what: see `docs/architecture.md`.

mod calc;
mod error;
mod format;
pub mod model;
mod node;
mod notices;
mod package;
mod rules;
mod takeoff;
mod transform;
mod xml;

pub use calc::{Amount, Computed, Figure};
pub use error::Error;
pub use model::{Document, DocumentKind, Version, edit, find_all};
pub use node::Part;
pub use notices::{Notice, NoticeKind};
pub use package::{ComparedItem, Offer, OfferedPrice, PriceComparison, WorkPackage};
pub use transform::Place;
