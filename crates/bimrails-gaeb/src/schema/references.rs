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
use std::{collections::BTreeMap, path::Path};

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
                        pending.push(file.with_file_name(location));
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
/// and the ID table is complete.
pub(super) fn unresolved(xml: &Xml, bytes: &[u8], names: &[String]) -> Vec<Diagnostic> {
    if names.is_empty() {
        return Vec::new();
    }
    let condition = names
        .iter()
        .map(|n| format!("local-name()='{n}'"))
        .collect::<Vec<_>>()
        .join(" or ");
    // XPath 1.0 §4.1: id() looks up the document's ID table.
    let query = format!("//@*[namespace-uri()='' and ({condition})][not(id(.))]");
    let Ok(mut context) = Context::new(xml) else {
        return vec![failure()];
    };
    let Ok(nodes) = context.findnodes(&query, None) else {
        return vec![failure()];
    };
    if nodes.is_empty() {
        return Vec::new();
    }
    let dangling: Vec<_> = nodes
        .iter()
        .map(|n| (n.get_name(), n.get_content()))
        .collect();
    let text = std::str::from_utf8(bytes).ok();
    let parsed = text.and_then(|t| Document::parse(t).ok());
    let mut issues = Vec::new();
    for (name, value) in &dangling {
        let message = format!(
            "IDREF '{value}' in attribute '{name}' matches no xs:ID \
             (XSD 1.0 Part 1 §3.3.4 Validation Root Valid (ID/IDREF))"
        );
        let owners: Vec<_> = parsed
            .iter()
            .flat_map(Document::descendants)
            .filter(|n| n.attribute(name.as_str()) == Some(value.as_str()))
            .map(|n| crate::location::prefix_at(bytes, n.range().start))
            .collect();
        if owners.is_empty() {
            issues.push(Diagnostic::unlocated("xsd.validation", message.clone()));
        }
        for (line, column) in owners {
            if !issues
                .iter()
                .any(|d: &Diagnostic| d.line == Some(line) && d.column == Some(column))
            {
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

fn failure() -> Diagnostic {
    Diagnostic::unlocated("xsd.validation", "cannot resolve IDREF values")
}
