use crate::{Diagnostic, Document};
use std::{convert::Infallible, path::Path};

/// XSD validation is unavailable until a replacement validator is integrated.
pub struct Schema(Infallible);

impl Schema {
    /// Compile a trusted local GAEB entry schema.
    ///
    /// # Errors
    /// Always returns an error while the library has no XSD validator.
    pub fn compile(_path: impl AsRef<Path>) -> Result<Self, String> {
        Err("XSD validation is currently unavailable".into())
    }

    /// Check a document against a compiled schema.
    #[must_use]
    pub fn validate(&self, _document: &Document) -> Vec<Diagnostic> {
        match self.0 {}
    }
}
