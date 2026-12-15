use crate::{Diagnostic, Document, location::Locations, translator::parse};
use std::path::Path;
use xsd_schema::{
    SchemaSet, load_and_process_schema,
    types::validators::is_strict_xsd10_anyuri,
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
        let outcome = drive_quick_xml(document.xml_bytes(), &mut run, &self.0);
        let hints = !run.schema_location_hints().is_empty()
            || !run.no_namespace_schema_location_hints().is_empty();
        drop(run);
        let xml = if errors.is_empty() && !hints {
            None
        } else {
            parse(document).ok()
        };
        // XSD 1.0 Structures §§2.6.3, 4.3.2. With a fixed schema, hints
        // cannot load components. Their xs:anyURI values still need checking.
        let reported = errors.len();
        if xml.is_some() {
            errors
                .retain(|e| !matches!(e.constraint, "cvc-schema-location" | "sch-late-component"));
        }
        let lookup = errors.len() != reported;
        let mut locations = xml
            .as_ref()
            .filter(|_| !errors.is_empty())
            .map(Locations::new);
        let mut diagnostics: Vec<_> = errors
            .into_iter()
            .map(|e| {
                let (line, column) = e
                    .instance_path()
                    .and_then(|path| locations.as_mut()?.offset(path, e.constraint))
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
        if (hints || lookup)
            && let Some(xml) = &xml
        {
            check_hints(document, xml, &mut diagnostics);
        }
        let extra = match outcome {
            Err(e) => Some(e.to_string()),
            Ok(o) if diagnostics.is_empty() => match o.root_validity {
                Some(SchemaValidity::Valid) => None,
                Some(SchemaValidity::Invalid) if lookup => None,
                _ => Some("root not validated".into()),
            },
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

// XSD 1.0 Datatypes §3.2.17, RFC 2396 §§2.4.1, 3, 4.1.
fn valid_uri(uri: &str) -> bool {
    let uri = uri.trim_ascii();
    is_strict_xsd10_anyuri(uri)
        && !uri.split_once(':').is_some_and(|(head, tail)| {
            !head.contains(['/', '?', '#']) && matches!(tail, "" | "//")
        })
        && uri.matches('#').count() <= 1
        && uri.match_indices('%').all(|(i, _)| {
            uri.as_bytes()
                .get(i + 1..i + 3)
                .is_some_and(|pair| pair.iter().all(u8::is_ascii_hexdigit))
        })
}

fn check_hints(document: &Document, xml: &roxmltree::Document<'_>, errors: &mut Vec<Diagnostic>) {
    for attr in xml
        .descendants()
        .flat_map(|n| n.attributes())
        .filter(|a| a.namespace() == Some("http://www.w3.org/2001/XMLSchema-instance"))
    {
        let valid = match attr.name() {
            "schemaLocation" => attr.value().split_ascii_whitespace().all(valid_uri),
            "noNamespaceSchemaLocation" => valid_uri(attr.value()),
            _ => continue,
        };
        if !valid {
            let (line, column) = document.position(attr.range().start);
            errors.push(Diagnostic {
                code: "cvc-datatype-valid",
                message: format!("invalid xs:anyURI in xsi:{}", attr.name()),
                line,
                column,
            });
        }
    }
}
