//! XSD 1.0 Part 1 §3.3.4, Validation Rule "Validation Root Valid (ID/IDREF)":
//! every `xs:IDREF` value must name an `xs:ID` in the same document.
//!
//! libxml2 records the `xs:ID` values while validating against a schema but
//! never resolves the `xs:IDREF` values (it only does so for DTDs), so a
//! dangling reference passes. This check closes that gap with libxml2's own
//! ID table, which holds exactly the attributes the schema types as `xs:ID`.
use crate::Diagnostic;
use libxml::{tree::Document as Xml, xpath::Context};
use roxmltree::{Document, Node, ParsingOptions};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::Path,
};

const XS: &str = "http://www.w3.org/2001/XMLSchema";

/// Attribute names that every declaration in the schema set types as `xs:IDREF`.
///
/// The GAEB schemas declare `xs:IDREF` only directly on unqualified
/// attributes, never on elements, through derived types or as `xs:IDREFS`.
/// A name that is also declared with another type is left out, so the check
/// never reports a value whose type it cannot tell from the name.
pub(super) fn names(path: &Path) -> Result<Vec<String>, String> {
    let mut typed: BTreeMap<String, bool> = BTreeMap::new();
    let mut pending = vec![path.to_owned()];
    let mut seen = Vec::new();
    while let Some(file) = pending.pop() {
        if seen.contains(&file) {
            continue;
        }
        let source = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
        // Trusted local schemas; a DTD in them is read but never fetched.
        let options = ParsingOptions {
            allow_dtd: true,
            ..ParsingOptions::default()
        };
        let xml = Document::parse_with_options(&source, options).map_err(|e| e.to_string())?;
        for node in xml.descendants().filter(Node::is_element) {
            if node.tag_name().namespace() != Some(XS) {
                continue;
            }
            match node.tag_name().name() {
                "include" | "import" | "redefine" => {
                    if let Some(location) = node.attribute("schemaLocation") {
                        pending.push(super::linked(&file, location));
                    }
                }
                "attribute" => {
                    if let Some(name) = node.attribute("name") {
                        let idref = node.attribute("type").is_some_and(|t| is_idref(node, t));
                        *typed.entry(name.to_owned()).or_insert(true) &= idref;
                    }
                }
                _ => {}
            }
        }
        seen.push(file);
    }
    Ok(typed
        .into_iter()
        .filter_map(|(name, idref)| idref.then_some(name))
        .collect())
}

fn is_idref(node: Node<'_, '_>, qname: &str) -> bool {
    let (prefix, local) = qname.split_once(':').unwrap_or(("", qname));
    local == "IDREF"
        && node.lookup_namespace_uri(Some(prefix).filter(|p| !p.is_empty())) == Some(XS)
}

/// Report every attribute of `names` whose value matches no `xs:ID`, at its element.
///
/// Call only after libxml2 accepted `xml`: then each value is an `NCName`
/// and the ID table is complete. A single `XPath` over all attributes would
/// exceed libxml2's limit of ten million nodes per node set in a bill of a
/// few hundred megabytes, so the values come from a scan of `bytes` and only
/// the lookups go to the ID table.
pub(super) fn unresolved(xml: &Xml, bytes: &[u8], names: &[String]) -> Vec<Diagnostic> {
    let Some(references) = references(bytes, names) else {
        return vec![failure()];
    };
    if references.is_empty() {
        return Vec::new();
    }
    let Ok(context) = Context::new(xml) else {
        return vec![failure()];
    };
    let Some(found) = resolved(&context, &references) else {
        return vec![failure()];
    };
    // Each dangling value is reported at every element that carries it, in
    // document order, once per element.
    let mut owners: HashMap<(&str, &str), Vec<usize>> = HashMap::new();
    for r in &references {
        owners
            .entry((r.name, r.value.as_str()))
            .or_default()
            .push(r.element);
    }
    let coordinates = crate::location::Coordinates::new(bytes);
    let mut reported = HashSet::new();
    let mut issues = Vec::new();
    for reference in &references {
        // XPath 1.0 §4.1: id() splits its argument at whitespace.
        if reference
            .value
            .split_whitespace()
            .any(|t| found.contains(t))
        {
            continue;
        }
        let Some(elements) = owners.remove(&(reference.name, reference.value.as_str())) else {
            continue;
        };
        let message = format!(
            "IDREF '{}' in attribute '{}' matches no xs:ID \
             (XSD 1.0 Part 1 §3.3.4 Validation Root Valid (ID/IDREF))",
            reference.value, reference.name
        );
        for element in elements {
            let (line, column) = coordinates.position(bytes, element);
            if reported.insert((line, column)) {
                issues.push(Diagnostic::new(
                    "xsd.validation",
                    message.clone(),
                    line,
                    column,
                ));
            }
        }
    }
    issues
}

/// An unqualified attribute of the `xs:IDREF` names, with its normalized value.
struct Reference<'a> {
    name: &'a str,
    value: String,
    /// Byte offset of the owning element's start tag.
    element: usize,
}

/// Every attribute of `names` in document order, or `None` if the scan fails.
fn references<'a>(bytes: &[u8], names: &'a [String]) -> Option<Vec<Reference<'a>>> {
    use quick_xml::{Reader, XmlVersion, events::Event};
    // Most bills hold no reference at all; a name absent from the bytes
    // cannot occur as an attribute either.
    let present: Vec<&'a String> = names
        .iter()
        .filter(|n| memchr::memmem::find(bytes, n.as_bytes()).is_some())
        .collect();
    let mut found = Vec::new();
    if present.is_empty() {
        return Some(found);
    }
    // quick-xml counts positions after a byte order mark.
    let xml = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let mark = bytes.len().checked_sub(xml.len())?;
    let mut reader = Reader::from_reader(xml);
    loop {
        let element = usize::try_from(reader.buffer_position())
            .ok()?
            .checked_add(mark)?;
        let tag = match reader.read_event().ok()? {
            Event::Start(tag) | Event::Empty(tag) => tag,
            Event::Eof => return Some(found),
            _ => continue,
        };
        for attribute in tag.attributes().with_checks(false) {
            let attribute = attribute.ok()?;
            if attribute.key.prefix().is_some() {
                continue;
            }
            let local = attribute.key.local_name();
            let Some(name) = present.iter().find(|n| n.as_str() == local.into_inner()) else {
                continue;
            };
            // XML 1.0 §3.3.3: libxml2 normalizes the value the same way.
            let value = attribute.normalized_value(XmlVersion::Implicit1_0).ok()?;
            found.push(Reference {
                name: name.as_str(),
                value: value.into_owned(),
                element,
            });
        }
    }
}

/// The tokens of `references` that name an `xs:ID`, looked up in batches.
///
/// XSD 1.0 allows at most one `xs:ID` attribute per element, so a batch of
/// distinct tokens is fully resolved when `id()` returns as many elements.
/// Otherwise each token of the batch is looked up alone.
fn resolved(context: &Context, references: &[Reference<'_>]) -> Option<HashSet<String>> {
    const BATCH: usize = 4096;
    let mut tokens: Vec<&str> = references
        .iter()
        .flat_map(|r| r.value.split_whitespace())
        .collect();
    tokens.sort_unstable();
    tokens.dedup();
    let count = |tokens: &[&str]| -> Option<usize> {
        // An NCName holds no apostrophe; libxml2 accepted the values as such.
        if tokens.iter().any(|t| t.contains('\'')) {
            return None;
        }
        let query = format!("id('{}')", tokens.join(" "));
        Some(context.evaluate(&query).ok()?.get_number_of_nodes())
    };
    let mut found = HashSet::new();
    for batch in tokens.chunks(BATCH) {
        if count(batch)? == batch.len() {
            found.extend(batch.iter().map(|t| (*t).to_owned()));
            continue;
        }
        for token in batch {
            if count(std::slice::from_ref(token))? > 0 {
                found.insert((*token).to_owned());
            }
        }
    }
    Some(found)
}

fn failure() -> Diagnostic {
    Diagnostic::unlocated("xsd.validation", "cannot resolve IDREF values")
}
