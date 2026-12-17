//! XSD 1.0 validation of GAEB documents with libxml2 on a dedicated thread.
//! Validation ignores instance schema hints and leaves GAEB
//! identity and business rules to other modules.

mod absent;
mod identity;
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
    path::{Path, PathBuf},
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
                let Compiled {
                    tree: mut context,
                    idrefs,
                    mut stream,
                } = match compile(&path) {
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
                    if stream
                        .as_mut()
                        .is_some_and(|(context, typing)| streamed(context, &bytes, typing))
                    {
                        let _ = reply.send(Vec::new());
                        continue;
                    }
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

struct Compiled {
    tree: SchemaValidationContext,
    idrefs: Vec<String>,
    // libxml2 2.9 keeps a stream's locator in its context after the stream
    // ends; a later tree validation reporting through it reads freed memory.
    // Streams therefore get a context of their own.
    stream: Option<(SchemaValidationContext, identity::Typing)>,
}

/// The file a `schemaLocation` of `file` names. The location is a URI
/// reference, so percent escapes such as `%20` are decoded as libxml2 does;
/// a location whose escapes do not decode to UTF-8 is kept as written.
fn linked(file: &Path, location: &str) -> PathBuf {
    let mut rest = location.as_bytes();
    let mut decoded = Vec::with_capacity(rest.len());
    while let Some((&first, tail)) = rest.split_first() {
        let escape = match tail {
            [high, low, ..] if first == b'%' => std::str::from_utf8(&[*high, *low])
                .ok()
                .and_then(|hex| u8::from_str_radix(hex, 16).ok()),
            _ => None,
        };
        if let (Some(byte), [_, _, after @ ..]) = (escape, tail) {
            decoded.push(byte);
            rest = after;
        } else {
            decoded.push(first);
            rest = tail;
        }
    }
    let location = String::from_utf8(decoded).unwrap_or_else(|_| location.to_owned());
    file.with_file_name(location)
}

fn compile(path: &Path) -> Result<Compiled, String> {
    let tree = context(path)?;
    let idrefs = references::names(path)?;
    let stream = match identity::typing(path, &idrefs) {
        Some(typing) => Some((context(path)?, typing)),
        None => None,
    };
    Ok(Compiled {
        tree,
        idrefs,
        stream,
    })
}

fn context(path: &Path) -> Result<SchemaValidationContext, String> {
    let name = path.to_str().ok_or("schema path is not UTF-8")?;
    let mut parser = match absent::file(path)? {
        Some(schema) => SchemaParserContext::try_from_document(&schema),
        None => SchemaParserContext::try_from_file(name),
    }
    .map_err(messages)?;
    let context = match SchemaValidationContext::from_parser(&mut parser) {
        Err(errors)
            if errors
                .iter()
                .any(|e| i64::from(e.code) == i64::from(REDEFINE)) =>
        {
            let source = redefine::expand(path, 8)?;
            parser = match absent::text(&source, path)? {
                Some(schema) => SchemaParserContext::try_from_document(&schema),
                None => SchemaParserContext::try_from_buffer(source),
            }
            .map_err(messages)?;
            SchemaValidationContext::from_parser(&mut parser).map_err(messages)?
        }
        other => other.map_err(messages)?,
    };
    let warnings = parser.drain_errors();
    if warnings.is_empty() {
        Ok(context)
    } else {
        Err(messages(warnings))
    }
}

/// Accept a valid document from a stream, without building libxml2's tree.
///
/// `false` leaves the decision to the tree: libxml2 then reports its own
/// diagnostics, so they do not depend on this path. The `libxml` crate
/// streams only from a path, so the bytes go to a private temporary file.
fn streamed(
    context: &mut SchemaValidationContext,
    bytes: &[u8],
    typing: &identity::Typing,
) -> bool {
    // The tree parser ignores the declared encoding of the UTF-8 bytes;
    // the stream would follow it.
    if !declares_utf8(bytes) {
        return false;
    }
    let Some(spool) = Spool::write(bytes) else {
        return false;
    };
    let Some(path) = spool.0.to_str() else {
        return false;
    };
    thread::scope(|scope| {
        let scan = thread::Builder::new()
            .name("gaeb-xsd-ids".into())
            .spawn_scoped(scope, || identity::accepts(bytes, typing));
        let valid = context.validate_file(path).is_ok();
        let unique = match scan {
            Ok(handle) => handle.join().unwrap_or(false),
            Err(_) => identity::accepts(bytes, typing),
        };
        valid && unique
    })
}

/// Whether the XML declaration, if any, names UTF-8 or no encoding.
fn declares_utf8(bytes: &[u8]) -> bool {
    let xml = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    if !xml.starts_with(b"<?xml") {
        return true;
    }
    let Some(end) = xml.windows(2).position(|w| w == b"?>") else {
        return false;
    };
    let Ok(declaration) = std::str::from_utf8(xml.get(..end).unwrap_or_default()) else {
        return false;
    };
    let Some((_, rest)) = declaration.split_once("encoding") else {
        return true;
    };
    let value = rest
        .trim_start_matches([' ', '\t', '\r', '\n', '='])
        .trim_start_matches(['"', '\'']);
    value
        .split(['"', '\''])
        .next()
        .is_some_and(|name| name.eq_ignore_ascii_case("UTF-8"))
}

/// A temporary file readable only by its owner, removed on drop.
struct Spool(std::path::PathBuf);

impl Spool {
    fn write(bytes: &[u8]) -> Option<Self> {
        use std::io::Write;
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        for _ in 0..16 {
            let name = format!(
                "bimrails-gaeb-{}-{}.xml",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            let path = std::env::temp_dir().join(name);
            let mut options = std::fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
            match options.open(&path) {
                Ok(mut file) => {
                    let spool = Self(path);
                    return file.write_all(bytes).ok().map(|()| spool);
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(_) => return None,
            }
        }
        None
    }
}

impl Drop for Spool {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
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
        compact: true,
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
fn reported(error: StructuredError, line: fn(std::ffi::c_int) -> Option<u32>) -> Diagnostic {
    let line = error.line.and_then(line);
    Diagnostic {
        line: line.and_then(std::num::NonZeroU32::new),
        column: line.and(
            error
                .col
                .and_then(|n| u32::try_from(n).ok())
                .and_then(std::num::NonZeroU32::new),
        ),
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
const LINE_LIMIT: u32 = 65_535;

fn node_line(line: std::ffi::c_int) -> Option<u32> {
    parser_line(line).filter(|&line| line < LINE_LIMIT)
}

fn parser_line(line: std::ffi::c_int) -> Option<u32> {
    u32::try_from(line).ok().filter(|&line| line > 0)
}

// The offset of the `>` or `/>` that ends the start tag of an element. Only
// whitespace follows the name or the last attribute value (XML 1.0 [40], [44]).
fn tag_end(bytes: &[u8], node: roxmltree::Node<'_, '_>) -> Option<usize> {
    let after = node
        .attributes()
        .map(|a| a.range_value().end.saturating_add(1))
        .max()
        .unwrap_or_else(|| node.range().start.saturating_add(1));
    let rest = bytes.get(after..)?;
    let close = rest.iter().position(|&b| b == b'>')?;
    let end = after.checked_add(close)?;
    Some(if bytes.get(end.checked_sub(1)?) == Some(&b'/') {
        end.saturating_sub(1)
    } else {
        end
    })
}

// libxml2 usually reports only the line, even for an entire LV on one line.
// XML 1.0 §3.1 permits whitespace after the element name. On error, map
// distinct start-tag lines in a second parse back to the original offsets.
// The marked copy has one line per start tag, so in documents with 65535 or
// more start tags later lines are unreliable (see `node_line`); those
// issues keep the line from the first parse, or no location at all.
// libxml2 reports the line of the element; the document is Canonical XML
// 2.0, which has few lines. Validating a copy with a line break in each start
// tag gives every element a line of its own, and its path names it.
fn locate(context: &mut SchemaValidationContext, bytes: &[u8], issues: &mut [Diagnostic]) {
    let Some(xml) = std::str::from_utf8(bytes)
        .ok()
        .and_then(|text| roxmltree::Document::parse(text).ok())
    else {
        return;
    };
    let mut elements = std::collections::HashMap::new();
    let mut marked = Vec::with_capacity(bytes.len());
    let mut start = 0;
    let mut line = 1_u32;
    for node in xml.descendants().filter(roxmltree::Node::is_element) {
        let Some(at) = tag_end(bytes, node) else {
            return;
        };
        let Some(part) = bytes.get(start..at) else {
            return;
        };
        line = line.saturating_add(
            u32::try_from(memchr::memchr_iter(b'\n', part).count()).unwrap_or(u32::MAX),
        );
        marked.extend_from_slice(part);
        marked.extend_from_slice(b" \n");
        start = at;
        // libxml2 stores the line at the end of the start tag, after the break.
        line = line.saturating_add(1);
        elements.insert(line, node.range().start);
    }
    let Some(rest) = bytes.get(start..) else {
        return;
    };
    marked.extend_from_slice(rest);
    let details = validate(context, &marked).err().unwrap_or_default();
    let mut found = Vec::new();
    for (index, (issue, detail)) in issues.iter_mut().zip(details).enumerate() {
        (issue.line, issue.column) = (None, None);
        if issue.message == detail.message
            && let Some(&offset) = detail.line.and_then(|line| elements.get(&line.get()))
        {
            found.push((index, offset));
        }
    }
    let places = crate::translator::located(
        bytes,
        found.iter().map(|&(_, offset)| (offset, "", String::new())),
    );
    for ((index, _), place) in found.into_iter().zip(places) {
        if let Some(issue) = issues.get_mut(index) {
            (issue.path, issue.oz) = (place.path, place.oz);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{linked, node_line};
    use std::path::Path;

    #[test]
    fn schema_locations_are_percent_decoded() {
        let file = Path::new("/schemas/types/probe.xsd");
        let named = |location| linked(file, location);
        assert_eq!(
            named("../files/X84%203.1.xsd"),
            Path::new("/schemas/types/../files/X84 3.1.xsd")
        );
        assert_eq!(named("plain.xsd"), Path::new("/schemas/types/plain.xsd"));
        assert_eq!(named("100%.xsd"), Path::new("/schemas/types/100%.xsd"));
        assert_eq!(named("bad%zz%2"), Path::new("/schemas/types/bad%zz%2"));
        assert_eq!(named("%C3%A4.xsd"), Path::new("/schemas/types/\u{e4}.xsd"));
        assert_eq!(named("%FF.xsd"), Path::new("/schemas/types/%FF.xsd"));
    }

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
