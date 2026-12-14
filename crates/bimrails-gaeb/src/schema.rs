use crate::{Diagnostic, Document, location::Locations, translator::parse};
use std::path::Path;
use xsd_schema::{
    SchemaSet, load_and_process_schema,
    validation::{
        CollectingValidationSink, SchemaValidator, SchemaValidity, ValidationFlags, drive_quick_xml,
    },
};

/// Reusable XSD 1.0 validator. Schema compilation is an explicit I/O boundary.
pub struct Schema(SchemaSet);

impl Schema {
    /// Compile a trusted local GAEB entry schema and its sibling dependencies.
    /// Never select this path from an instance's schemaLocation.
    ///
    /// # Errors
    /// Returns an error for unreadable files, missing dependencies or schema errors.
    pub fn compile(path: impl AsRef<Path>) -> Result<Self, String> {
        let file = path.as_ref().canonicalize().map_err(|e| e.to_string())?;
        let source = std::fs::read(&file).map_err(|e| e.to_string())?;
        let mut set = SchemaSet::new();
        load_and_process_schema(
            &source,
            file.to_str().ok_or("schema path is not UTF-8")?,
            &mut set,
            None,
        )
        .map_err(|e| e.to_string())?;
        if let Some(failure) = set.directive_failures().first() {
            return Err(format!(
                "unresolved schema reference: {:?}",
                failure.schema_location()
            ));
        }
        Ok(Self(set))
    }

    /// Check only XSD validity. Header consistency is reported separately by
    /// [`Document::diagnostics`]. Does not load instance schema hints.
    #[must_use]
    pub fn validate(&self, document: &Document) -> Vec<Diagnostic> {
        if !document.well_formed {
            return document.diagnostics().to_vec();
        }
        let validator = SchemaValidator::new(&self.0, ValidationFlags::empty());
        let mut errors = Vec::new();
        let mut warnings = Vec::new();
        let mut run = validator.start_run(CollectingValidationSink {
            errors: &mut errors,
            warnings: &mut warnings,
        });
        let outcome = drive_quick_xml(document.as_bytes(), &mut run, &self.0);
        drop(run);
        let xml = if errors.is_empty() {
            None
        } else {
            parse(document.as_bytes()).ok()
        };
        let locations = xml.as_ref().map(Locations::new);
        let mut diagnostics: Vec<_> = errors
            .into_iter()
            .map(|e| {
                let (line, column) = e
                    .instance_path()
                    .and_then(|path| locations.as_ref()?.offset(path))
                    .map(|offset| document.position(offset))
                    .or_else(|| e.location.as_ref().map(|l| (l.line, l.column)))
                    .unwrap_or((1, 1));
                Diagnostic {
                    code: e.constraint,
                    message: e.to_string(),
                    line,
                    column,
                }
            })
            .collect();
        let extra = match outcome {
            Err(e) => Some(e.to_string()),
            Ok(o) if diagnostics.is_empty() && o.root_validity != Some(SchemaValidity::Valid) => {
                Some("root not validated".into())
            }
            _ => None,
        };
        if let Some(message) = extra {
            diagnostics.push(Diagnostic {
                code: "xsd.validation",
                message,
                line: 1,
                column: 1,
            });
        }
        diagnostics
    }
}
