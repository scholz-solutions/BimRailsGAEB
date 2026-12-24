//! Import and export: documents as GAEB DA XML.
//!
//! Nothing here is about a certain type of the model: `#[derive(Gaeb)]` makes a
//! table of [`Binding`]s from the annotations of each type, which [`read`] and
//! [`write`] interpret. So one model serves all versions and phases, and what
//! differs is data.
//!
//! Reading takes elements by name in any order; writing follows the order of the
//! fields. Neither of them validates: a document may be incomplete, or have more
//! than its version and phase allow, while someone works on it.

pub(crate) mod binding;
pub(crate) mod read;
pub(crate) mod tree;
pub(crate) mod write;

pub use read::read_str;
pub use write::write_string;
