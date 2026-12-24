//! What can go wrong when a document is read, written or transformed.

use std::fmt;

/// An error while reading, writing or transforming a GAEB document.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The document is not well-formed XML; the source says why.
    Read(Box<dyn std::error::Error + Send + Sync>),
    /// A required element or attribute is missing while reading.
    Missing(String),
    /// A value cannot be read.
    InvalidValue(String),
    /// The content cannot be written, or a transformation is not possible.
    Invalid {
        /// Where: when writing the path of the element or attribute, e.g.
        /// `GAEB/PrjInfo/NamePrj`, else that of the field, e.g. `project.name`.
        path: String,
        /// Why.
        reason: String,
    },
}

impl Error {
    pub(crate) fn invalid(name: &str, reason: impl Into<String>) -> Self {
        Self::Invalid {
            path: name.to_owned(),
            reason: reason.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(error) => write!(f, "XML error: {error}"),
            Self::Missing(name) => write!(f, "missing: {name}"),
            Self::InvalidValue(text) => write!(f, "invalid value: {text:?}"),
            Self::Invalid { path, reason } => write!(f, "{path}: {reason}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read(error) => Some(&**error),
            _ => None,
        }
    }
}
