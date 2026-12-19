//! Core library for reading and writing GAEB data.
//!
//! GAEB XML is read into a central model ([`GaebDocument`]) and written back
//! from it. The model follows the meaning of the data, not the structure of
//! the XSD.

#![forbid(unsafe_code)]

mod model;
mod read;
mod write;
mod xml;

use std::fmt;

pub use model::{
    BillOfQuantities, Category, Content, Creation, Decimal, GaebDocument, Item, Phase, Project,
    Version,
};
pub use read::read_str;
pub use write::write_string;

/// Returns the version of this crate.
///
/// ```
/// assert!(!bimrails_gaeb::version().is_empty());
/// ```
#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// An error while reading a GAEB document.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The XML parser reported an error.
    Xml(quick_xml::Error),
    /// The document is not well-formed XML.
    Malformed(&'static str),
    /// The GAEB version is missing or unknown.
    UnknownVersion(String),
    /// The exchange phase is missing or unknown.
    UnknownPhase(String),
    /// A number cannot be read.
    InvalidNumber(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Xml(error) => write!(f, "XML error: {error}"),
            Self::Malformed(reason) => write!(f, "malformed XML: {reason}"),
            Self::UnknownVersion(text) => write!(f, "unknown GAEB version: {text:?}"),
            Self::UnknownPhase(text) => write!(f, "unknown exchange phase: {text:?}"),
            Self::InvalidNumber(text) => write!(f, "invalid number: {text:?}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Xml(error) => Some(error),
            _ => None,
        }
    }
}

impl From<quick_xml::Error> for Error {
    fn from(error: quick_xml::Error) -> Self {
        Self::Xml(error)
    }
}

impl From<quick_xml::escape::EscapeError> for Error {
    fn from(error: quick_xml::escape::EscapeError) -> Self {
        Self::Xml(error.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_matches_package() {
        assert_eq!(version(), env!("CARGO_PKG_VERSION"));
    }
}
