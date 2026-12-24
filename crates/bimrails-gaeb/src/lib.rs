//! Reading, writing and transforming GAEB DA XML through a central model.

#![forbid(unsafe_code)]

// Where to change what:
//
// - `model`: what GAEB data means, and by annotations where it is in the XML
//   and which rules apply to it.
// - `fields`: how values are found in and put into the XML by the annotations.
// - `parts`: how values within others are found and changed.
// - `transform`: what turns one document into another: a phase, a version, the
//   answers of a bid.
// - `rules`: which conditions and rules an annotation can state.
// - `datatypes`: which texts are dates, numbers, IBANs and so on.
// - `xml`: XML itself; knows nothing of GAEB.

mod datatypes;
mod fields;
mod model;
mod parts;
mod rules;
mod transform;
mod xml;

use std::fmt;

use fields::{Read, Write};
pub use model::*;
pub use parts::Part;
use rules::{Cx, Ids};
pub use transform::{Convert, Loss, TakeOverBid, Transformation, Transformed};
use xml::Element;

/// Returns the version of this crate.
#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Reads a GAEB XML document of any version. Nothing but the version and the
/// phase is required; limits and element order do not matter. Unknown elements
/// are ignored, and of an element that may occur once the first counts.
///
/// White space around texts is dropped, except in formatted text, images,
/// style sheets and rows of quantity takeoffs.
///
/// # Errors
///
/// If the text is not well-formed XML or nested too deeply, or the version or
/// phase is missing or unknown.
pub fn read_str(text: &str) -> Result<Document, Error> {
    let root = xml::parse(text)?;
    // Where fields are found depends on the version.
    let version = Version::of(&root)?;
    Document::read(&root, &Cx::new(version, "", &Ids::default()))
}

/// Writes a document as GAEB XML in its version and phase, following
/// Canonical XML 1.0.
///
/// The output has no XML declaration and is UTF-8. Empty elements are
/// written as start and end tag. The namespace declaration comes first, and
/// the other attributes follow sorted, in double quotes. `&`, `<`, `>` and
/// carriage returns are escaped in text, and `&`, `<`, `"`, tabs and line
/// breaks in attributes.
///
/// # Errors
///
/// [`Error::Invalid`] at the first content that the XML schema of the version
/// and phase does not allow.
pub fn write_string(document: &Document) -> Result<String, Error> {
    let phase = document.phase.code();
    let ids = Ids::default();
    let mut root = Element::new("GAEB");
    document
        .write(&mut root, &Cx::new(document.version, phase, &ids))
        .and_then(|()| ids.check(&root))
        .map_err(|error| error.within("GAEB"))?;
    Ok(xml::write(&root, &document.version.namespace(phase)))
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
    /// The content cannot be written as valid XML of the version and phase.
    Invalid {
        /// Path of the element or attribute, e.g. `GAEB/PrjInfo/NamePrj`.
        path: String,
        /// What the XML schema does not allow.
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
