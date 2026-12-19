//! Reading and writing GAEB DA XML through a central model.

#![forbid(unsafe_code)]

mod model;
mod xml;

use std::fmt;

pub use model::{
    BillOfQuantities, Category, Content, Creation, Decimal, GaebDocument, Item, Phase, Project,
    Version,
};
use xml::{XmlNode, XmlText};

/// Returns the version of this crate.
///
/// ```
/// assert!(!bimrails_gaeb::version().is_empty());
/// ```
#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Reads a GAEB XML document. Element order does not matter and unknown
/// elements are skipped.
///
/// # Errors
///
/// If the text is not well-formed XML, or a required value is missing or invalid.
pub fn read_str(text: &str) -> Result<GaebDocument, Error> {
    let root = xml::parse(text)?;
    let version_text = root
        .children
        .iter()
        .find(|c| c.name == "GAEBInfo")
        .and_then(|info| info.children.iter().find(|c| c.name == "Version"))
        .map_or_default(|e| e.text.trim().to_owned());
    let version = Version::parse(&version_text).ok_or(Error::InvalidValue(version_text))?;
    GaebDocument::read(&root, version)
}

/// Writes a document as GAEB XML in its version, following Canonical XML 1.0.
#[must_use]
pub fn write_string(document: &GaebDocument) -> String {
    let mut root = xml::Element::new("GAEB");
    root.attributes
        .push(("xmlns".to_owned(), namespace(document)));
    document.write(&mut root, document.version);
    let mut out = String::new();
    xml::serialize(&root, &mut out);
    out
}

fn namespace(document: &GaebDocument) -> String {
    match document.version {
        Version::V3_1 => "http://www.gaeb.de/GAEB_DA_XML/200407".to_owned(),
        v => format!(
            "http://www.gaeb.de/GAEB_DA_XML/DA{}/{}",
            document.phase.text(),
            v.text()
        ),
    }
}

/// An error while reading a GAEB document.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The XML parser reported an error.
    Xml(quick_xml::Error),
    /// The document is not well-formed XML.
    Malformed(&'static str),
    /// A required element or attribute is missing.
    Missing(String),
    /// A value cannot be read.
    InvalidValue(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Xml(error) => write!(f, "XML error: {error}"),
            Self::Malformed(reason) => write!(f, "malformed XML: {reason}"),
            Self::Missing(name) => write!(f, "missing: {name}"),
            Self::InvalidValue(text) => write!(f, "invalid value: {text:?}"),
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
