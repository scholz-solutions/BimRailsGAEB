mod redefine;
mod references;

use crate::{Diagnostic, Document};
use libxml::{
    bindings::xmlParserErrors_XML_SCHEMAP_SRC_REDEFINE as REDEFINE,
    error::StructuredError,
    parser::{Parser, ParserOptions, XmlParseFailure},
    schemas::{SchemaParserContext, SchemaValidationContext},
};
use std::{
    path::Path,
    sync::{Arc, mpsc},
    thread,
};

type Request = (Arc<[u8]>, mpsc::Sender<Vec<Diagnostic>>);

/// A compiled, reusable XSD 1.0 schema. Validation never follows instance hints.
///
/// The compiled schema lives on a validator thread of the process that
/// compiled it. A child created by `fork` inherits the schema but not that
/// thread, so validating there reports `xsd.forked` instead of waiting
/// forever; compile a new schema in the child. Starting the child's libxml2
/// state from a copy taken mid-operation is unsafe, so the thread is not
/// restarted automatically.
#[derive(Clone, Debug)]
pub struct Schema {
    requests: mpsc::SyncSender<Request>,
    process: u32,
}

impl Schema {
    /// Compile a trusted local GAEB schema with its companion files.
    ///
    /// # Errors
    /// Returns an error if loading the schema or starting the validator fails.
    pub fn compile(path: impl AsRef<Path>) -> std::io::Result<Self> {
        let path = path.as_ref().to_owned();
        // Report a missing or unreadable file as such; libxml2 only reports
        // a failed parse and prints the cause to standard error.
        if let Err(error) = std::fs::File::open(&path) {
            let message = format!("{}: {error}", path.display());
            return Err(std::io::Error::new(error.kind(), message));
        }
        let process = std::process::id();
        let (ready, result) = mpsc::channel();
        // libxml2's validation context is mutable and !Send. Keep it on its
        // owning thread even when callers share a compiled schema across threads.
        thread::Builder::new()
            .name("gaeb-xsd".into())
            .spawn(move || {
                let (mut context, idrefs) = match compile(&path) {
                    Ok(compiled) => compiled,
                    Err(error) => {
                        return drop(ready.send(Err(std::io::Error::new(
                            std::io::ErrorKind::InvalidData,
                            error,
                        ))));
                    }
                };
                let (send, receive) = mpsc::sync_channel(0);
                let _ = ready.send(Ok(Self {
                    requests: send,
                    process,
                }));
                for (bytes, reply) in receive {
                    let issues = match validate(&mut context, &bytes) {
                        Ok(xml) => references::unresolved(&xml, &bytes, &idrefs),
                        Err(mut issues) => {
                            locate(&mut context, &bytes, &mut issues);
                            issues
                        }
                    };
                    let _ = reply.send(issues);
                }
            })?;
        result
            .recv()
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::BrokenPipe, e))?
    }

    /// Check XSD constraints separately from GAEB identity and business rules.
    #[must_use]
    pub fn validate(&self, document: &Document) -> Vec<Diagnostic> {
        crate::SchemaValidator::validate(self, document)
    }

    /// Confirm that the validator thread belongs to the current process.
    ///
    /// # Errors
    /// Returns `xsd.forked`, without a location, in a child process created
    /// by `fork` after the schema was compiled.
    pub fn available(&self) -> Result<(), crate::Error> {
        if self.process == std::process::id() {
            Ok(())
        } else {
            Err(Diagnostic::unlocated(
                "xsd.forked",
                "schema compiled before fork; compile a new schema in this process",
            )
            .into())
        }
    }
}

impl crate::SchemaValidator for Schema {
    fn validate(&self, document: &Document) -> Vec<Diagnostic> {
        let Some(bytes) = document.validation_source() else {
            return document.diagnostics().to_vec();
        };
        if let Err(error) = self.available() {
            return vec![error.diagnostic];
        }
        let (send, receive) = mpsc::channel();
        let _ = self.requests.send((bytes, send));
        receive
            .recv()
            .unwrap_or_else(|_| vec![failure("validator unavailable")])
    }
}

fn compile(path: &Path) -> Result<(SchemaValidationContext, Vec<String>), String> {
    let name = path.to_str().ok_or("schema path is not UTF-8")?;
    let mut parser = SchemaParserContext::try_from_file(name).map_err(messages)?;
    let context = match SchemaValidationContext::from_parser(&mut parser) {
        Err(errors)
            if errors
                .iter()
                .any(|e| i64::from(e.code) == i64::from(REDEFINE)) =>
        {
            parser = SchemaParserContext::try_from_buffer(redefine::expand(path, 8)?)
                .map_err(messages)?;
            SchemaValidationContext::from_parser(&mut parser).map_err(messages)?
        }
        other => other.map_err(messages)?,
    };
    let warnings = parser.drain_errors();
    if warnings.is_empty() {
        Ok((context, references::names(path)?))
    } else {
        Err(messages(warnings))
    }
}

fn messages(errors: Vec<StructuredError>) -> String {
    let lines: Vec<_> = errors.into_iter().filter_map(|e| e.message).collect();
    if lines.is_empty() {
        "could not compile XSD".into()
    } else {
        lines.join("\n")
    }
}

fn failure(message: &str) -> Diagnostic {
    Diagnostic::unlocated("xsd.validation", message)
}

// The parsed document on success keeps libxml2's ID table for `references`.
fn validate(
    context: &mut SchemaValidationContext,
    bytes: &[u8],
) -> Result<libxml::tree::Document, Vec<Diagnostic>> {
    let options = ParserOptions {
        no_net: true,
        recover: false,
        ignore_enc: true,
        ..ParserOptions::default()
    };
    // Keep libxml2's reason when it refuses input that roxmltree accepted.
    let xml = match Parser::default().parse_string_with_diagnostics(bytes, options) {
        Ok((xml, _warnings)) => xml,
        Err(XmlParseFailure::ParseFailed(errors)) if !errors.is_empty() => {
            return Err(errors
                .into_iter()
                .map(|e| reported(e, parser_line))
                .collect());
        }
        Err(error) => {
            return Err(vec![failure(&format!(
                "cannot parse XML for schema validation: {error}"
            ))]);
        }
    };
    let Err(errors) = context.validate_document(&xml) else {
        return Ok(xml);
    };
    if errors.is_empty() {
        return Err(vec![failure("XSD validation failed")]);
    }
    Err(errors.into_iter().map(|e| reported(e, node_line)).collect())
}

// Parser errors carry the parser's own `int` line counter; validation errors
// carry the line stored in the offending node (see `node_line`).
fn reported(error: StructuredError, line: fn(std::ffi::c_int) -> Option<usize>) -> Diagnostic {
    let line = error.line.and_then(line);
    Diagnostic {
        line,
        column: line.and(error.col.and_then(|n| n.try_into().ok()).filter(|&n| n > 0)),
        ..Diagnostic::unlocated(
            "xsd.validation",
            error
                .message
                .unwrap_or_else(|| format!("libxml2 error {}", error.code)),
        )
    }
}

// libxml2 stores a node's line as `unsigned short` and, without
// XML_PARSE_BIG_LINES, saturates it at 65535 (include/libxml/tree.h,
// `xmlNode.line`). The `libxml` crate 0.3 cannot set that option, so a
// reported line of 65535 or more may name any later line. Treat it as unknown
// rather than report a wrong location. Zero and negative lines are unknown too.
const LINE_LIMIT: usize = 65_535;

fn node_line(line: std::ffi::c_int) -> Option<usize> {
    parser_line(line).filter(|&line| line < LINE_LIMIT)
}

fn parser_line(line: std::ffi::c_int) -> Option<usize> {
    usize::try_from(line).ok().filter(|&line| line > 0)
}

// libxml2 usually reports only the line, even for an entire LV on one line.
// XML 1.0 §3.1 permits whitespace after the element name. On error, map
// distinct start-tag lines in a second parse back to the original offsets.
// The marked copy has one line per start tag, so in documents with 65535 or
// more start tags later lines are unreliable (see `node_line`); those
// issues keep the line from the first parse, or no location at all.
fn locate(context: &mut SchemaValidationContext, bytes: &[u8], issues: &mut [Diagnostic]) {
    use quick_xml::{Reader, events::Event};
    let mut reader = Reader::from_reader(bytes);
    let coordinates = crate::location::Coordinates::new(bytes);
    let mut positions = std::collections::HashMap::new();
    let mut marked = Vec::with_capacity(bytes.len());
    let mut start = 0;
    loop {
        let (tag, closing) = match reader.read_event() {
            Ok(Event::Start(tag)) => (tag, 1),
            Ok(Event::Empty(tag)) => (tag, 2),
            Ok(Event::Eof) => break,
            Err(_) => return,
            _ => continue,
        };
        let Ok(end) = usize::try_from(reader.buffer_position()) else {
            return;
        };
        let Some(at) = end.checked_sub(closing) else {
            return;
        };
        let Some(offset) = at.checked_sub(tag.as_ref().len().saturating_add(1)) else {
            return;
        };
        let Some(part) = bytes.get(start..at) else {
            return;
        };
        marked.extend_from_slice(part);
        marked.extend_from_slice(b" \n");
        start = at;
        let line = coordinates
            .position(bytes, end)
            .0
            .saturating_add(positions.len())
            .saturating_add(1);
        positions.insert(line, coordinates.position(bytes, offset));
    }
    let Some(rest) = bytes.get(start..) else {
        return;
    };
    marked.extend_from_slice(rest);
    let details = validate(context, &marked).err().unwrap_or_default();
    for (issue, detail) in issues.iter_mut().zip(details) {
        if issue.message == detail.message
            && let Some(&(line, column)) = detail.line.and_then(|line| positions.get(&line))
        {
            (issue.line, issue.column) = (Some(line), Some(column));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::node_line;

    #[test]
    fn saturated_libxml2_lines_are_unknown() {
        assert_eq!(node_line(0), None);
        assert_eq!(node_line(-1), None);
        assert_eq!(node_line(1), Some(1));
        assert_eq!(node_line(65_534), Some(65_534));
        assert_eq!(node_line(65_535), None);
        assert_eq!(node_line(70_001), None);
    }
}
