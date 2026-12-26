//! Reads, edits and writes GAEB DA XML, the format in which the German
//! construction industry exchanges bills of quantities.
//!
//! [`Document::from_xml`] reads a file and [`Document::to_xml`] writes it. The same
//! types serve all versions (3.1 to 3.4) and the phases 31 (quantity determination), 50
//! to 52 (costs), 80 to 87 (bills of quantities), 83Z to 86ZE (time contracts), 89 and 89B
//! (invoices), and 93, 94, 96 and 97 (trade). They are in the module [`model`].
//!
//! [`Document::notices`] says what is missing or wrong for the version and phase.
//!
//! # Examples
//!
//! Making an order out of a tender and a bid:
//!
//! ```
//! use bimrails_gaeb::model::Creation;
//! use bimrails_gaeb::{Document, Error, Phase};
//!
//! fn order(tender: &[u8], bid: &[u8], today: &str) -> Result<String, Error> {
//!     let mut document = Document::from_xml(tender)?;
//!     document.take_over_bid(&Document::from_xml(bid)?)?;
//!     document.convert(None, Some(Phase::ContractAward))?;
//!     // GAEB requires the date and the name of the program that writes the file.
//!     document.creation = Creation {
//!         date: Some(today.to_owned()),
//!         software: Some("My program".to_owned()),
//!         ..Creation::default()
//!     };
//!     document.to_xml()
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
mod rules;
mod takeoff;
mod transform;
mod xml;

pub use calc::{Amount, Computed, Figure};
pub use error::Error;
pub use model::{Document, Phase, Version, edit, find_all};
pub use node::Part;
pub use notices::{Notice, NoticeKind};
pub use transform::Place;
