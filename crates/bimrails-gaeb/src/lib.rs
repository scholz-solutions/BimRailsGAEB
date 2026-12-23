//! Reading and writing GAEB DA XML through a central model.

#![forbid(unsafe_code)]

mod model;
mod xml;

/// Version models and conversions generated from the annotations of the model.
#[allow(
    dead_code,
    non_snake_case,
    non_camel_case_types,
    unreachable_code,
    unused_parens,
    unused_variables,
    clippy::all,
    clippy::cognitive_complexity,
    clippy::pedantic,
    missing_docs,
    reason = "generated code"
)]
mod generated {
    include!(concat!(env!("OUT_DIR"), "/generated.rs"));
}

use std::fmt;

pub use model::*;

/// Returns the version of this crate.
///
/// ```
/// assert!(!bimrails_gaeb::version().is_empty());
/// ```
#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Reads a GAEB XML document of any version. Nothing but the version and the
/// phase is required; limits, element order and unknown content do not matter.
///
/// # Errors
///
/// If the text is not well-formed XML, or the version or phase is missing or unknown.
pub fn read_str(text: &str) -> Result<Document, Error> {
    generated::read_document(text)
}

/// Writes a document as GAEB XML in its version and phase, following
/// Canonical XML 1.0.
///
/// The output has no XML declaration and is UTF-8. Empty elements are
/// written as start and end tag. The namespace declaration comes first, and
/// the other attributes follow sorted, in double quotes. `&`, `<` and `>` are
/// escaped in text, and `&`, `<` and `"` in attributes. Line ends, and tabs
/// and line breaks in attribute values, are normalized when reading, as XML
/// requires.
///
/// # Deviations from Canonical XML 1.0
///
/// quick-xml escapes a few characters differently from Canonical XML 1.0.
/// Both forms mean the same, but Canonical XML allows only one of them.
/// These deviations stay until quick-xml fixes them:
///
/// | Where | Character | Canonical XML 1.0 | written |
/// |---|---|---|---|
/// | attribute value | greater-than sign `>` | `>` | `&gt;` |
/// | attribute value | tab | `&#x9;` | `&#9;` |
/// | attribute value | line feed | `&#xA;` | `&#10;` |
/// | attribute value and text | carriage return | `&#xD;` | `&#13;` |
///
/// See quick-xml issues [#163](https://github.com/tafia/quick-xml/issues/163)
/// (Canonical XML, closed without a change) and
/// [#890](https://github.com/tafia/quick-xml/issues/890).
///
/// When reading, white space around text and attribute values is removed, also
/// a no-break space. Only `span`, `Image`, `Style`, the row of a quantity
/// takeoff and, in version 3.1, `MastAgrLbl` keep it.
///
/// When reading, text made only of white space is lost in elements that
/// also have attributes: `span`, `Image`, `Style` and `Quantity`. A `span`
/// that separates two words is missing after reading, so the words are joined
/// when written. See quick-xml issue
/// [#896](https://github.com/tafia/quick-xml/issues/896) and pull request
/// [#897](https://github.com/tafia/quick-xml/pull/897).
///
/// # Errors
///
/// [`Error::Invalid`] at the first content that the XML schema of the version
/// and phase does not allow.
pub fn write_string(document: &Document) -> Result<String, Error> {
    let cx = xml::Ctx {
        version: document.version,
        phase: generated::code_Phase(&document.phase),
        ids: std::cell::RefCell::default(),
        refs: std::cell::RefCell::default(),
    };
    let namespace = match cx.version {
        Version::V3_1_2007 | Version::V3_1_2009 => {
            "http://www.gaeb.de/GAEB_DA_XML/200407".to_owned()
        }
        v => format!(
            "http://www.gaeb.de/GAEB_DA_XML/DA{}/{}",
            cx.phase,
            v.number()
        ),
    };
    generated::write_document(document, &cx, &namespace).map_err(|err| err.within("GAEB"))
}

/// An error while reading or writing a GAEB document.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The document is not well-formed XML.
    Read(quick_xml::DeError),
    /// The XML writer reported an error.
    Write(quick_xml::SeError),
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
            Self::Write(error) => write!(f, "XML error: {error}"),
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
            Self::Write(error) => Some(error),
            _ => None,
        }
    }
}

impl From<quick_xml::DeError> for Error {
    fn from(error: quick_xml::DeError) -> Self {
        Self::Read(error)
    }
}

impl From<quick_xml::SeError> for Error {
    fn from(error: quick_xml::SeError) -> Self {
        Self::Write(error)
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
