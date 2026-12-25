//! Reads, edits and writes GAEB DA XML, the format in which the German
//! construction industry exchanges bills of quantities.
//!
//! [`read_str`] turns a file into a [`Document`] and [`write_string`] turns it
//! back into XML. The same types serve all versions (3.1 to 3.4) and the phases
//! 31 (quantity determination), 50 to 52 (costs), 80 to 87 (bills of quantities),
//! 89 and 89B (invoices), and 93, 94, 96 and 97 (trade).
//! [`Document::edit`] and [`Document::find`] reach values at any depth. A
//! [`Transformation`] such as [`Convert`] makes a new document out of an old one.
//!
//! The library does not check documents against the GAEB schemas.
//!
//! # Examples
//!
//! Making a tender out of a cost estimate:
//!
//! ```
//! use bimrails_gaeb::{
//!     Convert, Error, Phase, Transformation, Transformed, read_str, write_string,
//! };
//!
//! fn tender(cost_estimate: &str) -> Result<String, Error> {
//!     let estimate = read_str(cost_estimate)?;
//!     let convert = Convert::to_phase(Phase::RequestForBids);
//!     let Transformed { document, .. } = convert.apply(estimate)?;
//!     write_string(&document)
//! }
//! ```

#![forbid(unsafe_code)]

// Which module does what: see `docs/architecture.md`.

mod calc;
mod error;
mod model;
mod node;
mod rules;
mod takeoff;
mod transform;
mod xml;

pub use calc::{Amount, Computed};
pub use error::Error;
pub use model::*;
pub use node::Part;
pub use transform::{
    Convert, Insert, Loss, Move, Place, Remove, Renumber, TakeOverBid, Transformation, Transformed,
};
pub use xml::{read_str, write_string};

/// Returns the version of this crate.
#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
