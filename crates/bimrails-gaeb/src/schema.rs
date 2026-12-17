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
    Err(errors
        .into_iter()
        .map(|e| reported(e, parser_line))
        .collect())
}

// The line libxml2 reports: the parser's own counter for a parse error, the
// line stored in the offending node for a validation error (see `locate`).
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

// libxml2 names the element of a validation error only by the line stored in
// its node, and the document is Canonical XML 2.0, which has few lines.
// Validating a copy with a line break in a start tag gives that element a
// line of its own. A node stores its line in 16 bits (include/libxml/tree.h,
// `xmlNode.line`), so a copy marks at most `WINDOW` elements; the copies
// together cover every element, however large the document is. Only an
// invalid document is validated again, once per window until every error has
// its element.
const WINDOW: usize = 60_000;

// One past the highest line a node can store.
const LINES: u32 = 65_535;

fn locate(context: &mut SchemaValidationContext, bytes: &[u8], issues: &mut [Diagnostic]) {
    // A line of the canonical text names no element.
    for issue in issues.iter_mut() {
        (issue.line, issue.column) = (None, None);
    }
    let Some(xml) = std::str::from_utf8(bytes)
        .ok()
        .and_then(|text| roxmltree::Document::parse(text).ok())
    else {
        return;
    };
    let Some(marks) = Marks::of(bytes, &xml) else {
        return;
    };
    let index = crate::locations::Locations::of(&xml);
    let mut open: Vec<usize> = (0..issues.len()).collect();
    for first in (0..marks.tags.len()).step_by(WINDOW) {
        if open.is_empty() {
            break;
        }
        let (marked, elements) = marks.window(bytes, first);
        let details = validate(context, &marked).err().unwrap_or_default();
        open.retain(|&n| {
            let (Some(issue), Some(detail)) = (issues.get_mut(n), details.get(n)) else {
                return true;
            };
            let Some(&offset) = detail
                .line
                .filter(|_| issue.message == detail.message)
                .and_then(|line| elements.get(&line.get()))
            else {
                return true;
            };
            if let Some(node) = index.element(offset.into()) {
                (issue.path, issue.oz) = (Some(index.path(node)), index.oz(node));
            }
            false
        });
    }
}

// Where the copies of a document differ from it.
struct Marks {
    // The end and the start of each start tag, in document order.
    tags: Vec<(usize, usize)>,
    // The line breaks in text. A copy writes them as character references,
    // so that they count no line.
    breaks: Vec<usize>,
    // The line breaks elsewhere, which stay and count.
    kept: Vec<usize>,
}

impl Marks {
    fn of(bytes: &[u8], xml: &roxmltree::Document<'_>) -> Option<Self> {
        let mut tags = Vec::new();
        let mut breaks = Vec::new();
        for node in xml.descendants() {
            if node.is_element() {
                tags.push((tag_end(bytes, node)?, node.range().start));
            } else if node.is_text() {
                let range = node.range();
                let text = bytes.get(range.clone())?;
                breaks.extend(
                    memchr::memchr_iter(b'\n', text).map(|at| range.start.saturating_add(at)),
                );
            }
        }
        let kept = memchr::memchr_iter(b'\n', bytes)
            .filter(|at| breaks.binary_search(at).is_err())
            .collect();
        Some(Self { tags, breaks, kept })
    }

    // The copy that marks the elements from `first` on, and the element
    // starts by the lines their nodes store.
    fn window(
        &self,
        bytes: &[u8],
        first: usize,
    ) -> (Vec<u8>, std::collections::HashMap<u32, usize>) {
        // One element more is marked, so that the elements after the window
        // do not share the line of its last element.
        let marked = self.tags.iter().skip(first).take(WINDOW.saturating_add(1));
        let mut elements = std::collections::HashMap::new();
        let mut edits: Vec<(usize, Option<usize>)> =
            self.breaks.iter().map(|&at| (at, None)).collect();
        for (n, &(end, start)) in marked.enumerate() {
            edits.push((end, Some(start)));
            // libxml2 stores the line at the end of the start tag, after the break.
            let before = self.kept.partition_point(|&at| at < end);
            let line = u32::try_from(n.saturating_add(before).saturating_add(2)).unwrap_or(LINES);
            if n < WINDOW && line < LINES {
                elements.insert(line, start);
            }
        }
        edits.sort_unstable();
        let mut out = Vec::with_capacity(bytes.len().saturating_add(edits.len().saturating_mul(4)));
        let mut from = 0;
        for (at, tag) in edits {
            out.extend_from_slice(bytes.get(from..at).unwrap_or_default());
            if tag.is_some() {
                out.extend_from_slice(b" \n");
                from = at;
            } else {
                out.extend_from_slice(b"&#10;");
                from = at.saturating_add(1);
            }
        }
        out.extend_from_slice(bytes.get(from..).unwrap_or_default());
        (out, elements)
    }
}

#[cfg(test)]
mod tests {
    use super::linked;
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
}
