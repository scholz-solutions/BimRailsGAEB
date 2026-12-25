//! Reads, edits and writes GAEB DA XML, the format in which the German
//! construction industry exchanges bills of quantities.
//!
//! [`Document::from_xml`] reads a file and [`Document::to_xml`] writes it. The same
//! types serve all versions (3.1 to 3.4) and the phases 31 (quantity determination), 50
//! to 52 (costs), 80 to 87 (bills of quantities), 89 and 89B (invoices), and 93, 94, 96
//! and 97 (trade). They are in the module [`model`].
//!
//! The library does not check documents against the GAEB schemas.
//!
//! # Examples
//!
//! Making a tender out of a cost estimate:
//!
//! ```
//! use bimrails_gaeb::{Document, Error, Phase};
//!
//! fn tender(cost_estimate: &[u8]) -> Result<String, Error> {
//!     let mut document = Document::from_xml(cost_estimate)?;
//!     document.convert(None, Some(Phase::RequestForBids))?;
//!     document.to_xml()
//! }
//! ```
//!
//! Making an order out of a tender and a bid:
//!
//! ```
//! use bimrails_gaeb::model::Project;
//! use bimrails_gaeb::{Document, Error, Loss, Phase};
//!
//! fn order(tender: &mut Document, bid: &Document) -> Result<Vec<Loss>, Error> {
//!     tender.take_over_bid(bid)?;
//!     tender.edit(|project: &mut Project| project.name = Some("New building".to_owned()));
//!     tender.convert(None, Some(Phase::ContractAward))
//! }
//! ```

#![forbid(unsafe_code)]

// Which module does what: see `docs/architecture.md`.

mod calc;
mod error;
pub mod model;
mod node;
mod rules;
mod takeoff;
mod transform;
mod xml;

pub use calc::{Amount, Computed};
pub use error::Error;
pub use model::{Document, Phase, Version};
pub use node::Part;
pub use transform::{Loss, Place};
