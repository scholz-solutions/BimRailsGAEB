//! The error type of the library.

use std::fmt;

/// An error while reading, writing or changing a GAEB document. Its text names the
/// place and the problem, e.g. `GAEB/PrjInfo/NamePrj: character '\u{0}' not allowed in
/// XML`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// The path of an element, attribute or field.
    path: String,
    reason: String,
}

impl Error {
    pub(crate) fn new(path: impl Into<String>, reason: impl Into<String>) -> Self {
        let (path, reason) = (path.into(), reason.into());
        Self { path, reason }
    }

    /// Puts the element `name` in front of the path.
    pub(crate) fn within(mut self, name: &str) -> Self {
        self.path = match (name, self.path.as_str()) {
            (_, "") => name.to_owned(),
            ("" | ".", _) => self.path,
            _ => format!("{name}/{}", self.path),
        };
        self
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.reason)
    }
}

impl std::error::Error for Error {}
