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
//   - `parts`: how values within others are found and changed.
//   - `calc`: building blocks for amounts: product, percentage, reduction, sum,
//     tax. `model::calculation` says which field is calculated from what.
//   - `transform`: what turns one document into another: a phase, a version, the
//     answers of a bid.
// - `xml`: how the annotations are read and written. It knows no field or type
//   of the model; the code between both is made by `#[derive(Gaeb)]`.
//
// A hook (`layers`) checks that the model does not use `xml`.

mod calc;
mod model;
mod parts;
mod rules;
mod transform;
mod xml;

use std::fmt;

pub use calc::{Amount, Computed};
pub use model::*;
pub use parts::Part;
pub use transform::{
    Convert, Insert, Loss, Move, Place, Remove, Renumber, TakeOverBid, Transformation, Transformed,
};
pub use xml::{read_str, write_string};

/// Returns the version of this crate.
#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// An error while reading or writing a GAEB document.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The document is not well-formed XML.
    Read(quick_xml::Error),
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

    /// Puts the element `name` in front of the path of an [`Error::Invalid`].
    pub(crate) fn within(self, name: &str) -> Self {
        match self {
            Self::Invalid { path, reason } => Self::Invalid {
                path: if path.is_empty() {
                    name.to_owned()
                } else if name.is_empty() || name == "." {
                    path
                } else {
                    format!("{name}/{path}")
                },
                reason,
            },
            other => other,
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
            Self::Read(error) => Some(error),
            _ => None,
        }
    }
}

impl From<quick_xml::Error> for Error {
    fn from(error: quick_xml::Error) -> Self {
        Self::Read(error)
    }
}
