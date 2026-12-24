//! Reading, writing and transforming GAEB DA XML through a central model.

#![forbid(unsafe_code)]

// Where to change what:
//
// Import (`xml::read`) -> model -> export (`xml::write`):
//
// - `model`: what GAEB data means, and by annotations which rules apply to it
//   and where it is in the XML. All that works on documents works on the model
//   and knows nothing of XML:
//   - `rules`: which conditions and rules an annotation can state.
//   - `node`: how values within others are found and changed.
//   - `calc`: building blocks for amounts: product, percentage, reduction, sum,
//     tax. `model::calculation` says which field is calculated from what.
//   - `transform`: what turns one document into another: a phase, a version, the
//     answers of a bid.
// - `xml`: how the annotations are read and written. It knows no field or type
//   of the model; the code between both is made by `#[derive(Gaeb)]`.
//
// What changes for the same reason is in one place, however long it is. Split by
// reasons for a change, not by size or by the order of steps.
//
// A hook (`layers`) checks that the model does not use `xml`.

mod calc;
mod error;
mod model;
mod node;
mod rules;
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
