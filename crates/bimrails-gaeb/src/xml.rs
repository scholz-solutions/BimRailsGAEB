//! Reading and writing documents as GAEB DA XML.
//!
//! Nothing here is specific to a type of the model. `#[derive(Gaeb)]` turns the
//! annotations of each type into a table of [`Binding`](binding::Binding)s, and
//! [`read`] and [`mod@write`] interpret these tables.
//!
//! Elements are read in any order and written in the order of the fields.
//! Neither direction validates: a document may be incomplete, or contain more
//! than its version and phase allow.

pub(crate) mod binding;
pub(crate) mod read;
pub(crate) mod tree;
pub(crate) mod write;

pub use read::read_str;
pub use write::write_string;
