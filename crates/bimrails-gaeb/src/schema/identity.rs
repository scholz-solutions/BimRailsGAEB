//! Accept a document that libxml2 validated as a stream, without its tree.
//!
//! libxml2 validates the same XSD constraints with and without a tree, with
//! one exception: it records `xs:ID` values only on attribute nodes of a
//! tree. A stream therefore never reports a duplicate `xs:ID` (XSD 1.0
//! Part 2 §3.3.8, Validation Rule "ID"), and the IDREF supplement in
//! `references` has no ID table to look values up in.
//!
//! This module closes both gaps for the schemas where it can tell from the
//! element name alone which attributes are `xs:ID`. It never reports an
//! error: whenever a document might violate either rule, or the typing is
//! unclear, the caller validates on a tree and reports from there, so
//! diagnostics come from one place.
use quick_xml::{
    NsReader, XmlVersion,
    events::Event,
    name::{Namespace, ResolveResult},
};
use roxmltree::{Document, Node, ParsingOptions};
use std::{
    collections::{HashMap, HashSet, hash_map::Entry},
    path::{Path, PathBuf},
};

const XS: &str = "http://www.w3.org/2001/XMLSchema";
const XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";
const XML: &str = "http://www.w3.org/XML/1998/namespace";
// Nesting of derivations and attribute groups; deeper means unclear.
const DEPTH: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Id,
    Other,
    Unclear,
}

/// Which unqualified attributes of which elements the schema types as `xs:ID`.
#[derive(Debug)]
pub(super) struct Typing {
    namespace: String,
    // (element local name, attribute name) for the attribute names in `ids`.
    kinds: HashMap<(String, String), Kind>,
    ids: Vec<String>,
    idrefs: Vec<String>,
}

/// The typing of a schema set, or `None` where element names do not decide it.
///
/// `None` for redefinitions, wildcards in the target namespace, types derived
/// from `xs:ID`, `xs:ID` on elements, and qualified `xs:ID` attributes.
pub(super) fn typing(path: &Path, idrefs: &[String]) -> Option<Typing> {
    let sources = sources(path)?;
    let documents: Vec<Document<'_>> = sources
        .iter()
        .map(|s| Document::parse_with_options(s, trusted()).ok())
        .collect::<Option<_>>()?;
    let roots: Vec<Node<'_, '_>> = documents.iter().map(Document::root_element).collect();
    let namespace = roots.first()?.attribute("targetNamespace")?;
    let ids = identifiers(&roots, namespace)?;
    let own: Vec<Node<'_, '_>> = roots
        .iter()
        .copied()
        .filter(|r| r.attribute("targetNamespace") == Some(namespace))
        .collect();
    let schema = Schema {
        namespace,
        types: definitions(&own, "complexType")?,
        groups: definitions(&own, "attributeGroup")?,
        ids: &ids,
    };
    let mut kinds = HashMap::new();
    for root in &own {
        for node in root
            .descendants()
            .filter(|n| n.has_tag_name((XS, "element")))
        {
            // Only elements of the target namespace pass `accepts`.
            if let Some(element) = node.attribute("name")
                && qualified(*root, node, "elementFormDefault")
            {
                schema.declare(element, node, &mut kinds);
            }
        }
    }
    Some(Typing {
        namespace: namespace.to_owned(),
        kinds,
        ids,
        idrefs: idrefs.to_vec(),
    })
}

/// Names of unqualified `xs:ID` attributes, or `None` where names do not
/// decide the typing (see [`typing`]).
fn identifiers(roots: &[Node<'_, '_>], namespace: &str) -> Option<Vec<String>> {
    let mut ids: Vec<String> = Vec::new();
    for root in roots {
        let own = root.attribute("targetNamespace")? == namespace;
        for node in root
            .descendants()
            .filter(|n| n.tag_name().namespace() == Some(XS))
        {
            let name = node.tag_name().name();
            let wildcard = own && matches!(name, "any" | "anyAttribute");
            if name == "redefine" || wildcard || derives_id(node) {
                return None;
            }
            if name != "attribute" || !resolves(node, node.attribute("type"), XS, "ID") {
                continue;
            }
            if qualified(*root, node, "attributeFormDefault") {
                return None;
            }
            let attribute = node.attribute("name")?;
            if !ids.iter().any(|n| n == attribute) {
                ids.push(attribute.to_owned());
            }
        }
    }
    Some(ids)
}

/// XSD 1.0 Part 1 §3.2.2 and §3.3.2: global declarations are qualified,
/// local ones by `form` or the schema's default.
fn qualified(root: Node<'_, '_>, node: Node<'_, '_>, default: &str) -> bool {
    node.parent() == Some(root)
        || node.attribute("form") == Some("qualified")
        || (node.attribute("form").is_none() && root.attribute(default) == Some("qualified"))
}

// Trusted local schemas; a DTD in them is read but never fetched.
fn trusted<'input>() -> ParsingOptions<'input> {
    ParsingOptions {
        allow_dtd: true,
        ..ParsingOptions::default()
    }
}

/// The schema file and everything it includes, imports or redefines.
fn sources(path: &Path) -> Option<Vec<String>> {
    let mut pending = vec![path.to_owned()];
    let mut seen: Vec<PathBuf> = Vec::new();
    let mut sources = Vec::new();
    while let Some(file) = pending.pop() {
        if seen.contains(&file) {
            continue;
        }
        let source = std::fs::read_to_string(&file).ok()?;
        let xml = Document::parse_with_options(&source, trusted()).ok()?;
        for node in xml.descendants().filter(|n| {
            n.tag_name().namespace() == Some(XS)
                && matches!(n.tag_name().name(), "include" | "import" | "redefine")
        }) {
            if let Some(location) = node.attribute("schemaLocation") {
                pending.push(super::linked(&file, location));
            }
        }
        seen.push(file);
        sources.push(source);
    }
    Some(sources)
}

/// Named top-level definitions; `None` if a name occurs twice.
fn definitions<'a, 'input>(
    roots: &[Node<'a, 'input>],
    kind: &str,
) -> Option<HashMap<&'a str, Node<'a, 'input>>> {
    let mut found = HashMap::new();
    for root in roots {
        for node in root.children().filter(|n| n.has_tag_name((XS, kind))) {
            if found.insert(node.attribute("name")?, node).is_some() {
                return None;
            }
        }
    }
    Some(found)
}

/// Whether a `QName` in `node`'s scope names `{namespace}local`.
fn resolves(node: Node<'_, '_>, qname: Option<&str>, namespace: &str, local: &str) -> bool {
    let Some(qname) = qname else {
        return false;
    };
    let (prefix, name) = qname.split_once(':').unwrap_or(("", qname));
    name == local
        && node.lookup_namespace_uri(Some(prefix).filter(|p| !p.is_empty())) == Some(namespace)
}

/// A simple type or element declaration derived from or typed as `xs:ID`.
fn derives_id(node: Node<'_, '_>) -> bool {
    let id = |value: Option<&str>| resolves(node, value, XS, "ID");
    match node.tag_name().name() {
        "restriction" | "extension" => id(node.attribute("base")),
        "list" => id(node.attribute("itemType")),
        "union" => node
            .attribute("memberTypes")
            .is_some_and(|types| types.split_whitespace().any(|t| id(Some(t)))),
        "element" => id(node.attribute("type")),
        _ => false,
    }
}

struct Schema<'a, 'input> {
    namespace: &'a str,
    types: HashMap<&'a str, Node<'a, 'input>>,
    groups: HashMap<&'a str, Node<'a, 'input>>,
    ids: &'a [String],
}

type Attributes<'a> = HashMap<&'a str, Kind>;

enum Definition<'a, 'input> {
    /// A built-in or simple type: no attributes.
    Builtin,
    Found(Node<'a, 'input>),
    Unclear,
}

impl<'a, 'input> Schema<'a, 'input> {
    /// Record the `ids` attributes of one declaration of `element`; a name
    /// declared with different kinds becomes unclear.
    fn declare(
        &self,
        element: &str,
        node: Node<'a, 'input>,
        kinds: &mut HashMap<(String, String), Kind>,
    ) {
        let attributes = self.element(node);
        for attribute in self.ids {
            let kind = match &attributes {
                Some(found) => match found.get(attribute.as_str()) {
                    Some(&kind) => kind,
                    None => continue,
                },
                None => Kind::Unclear,
            };
            match kinds.entry((element.to_owned(), attribute.clone())) {
                Entry::Vacant(slot) => {
                    slot.insert(kind);
                }
                Entry::Occupied(mut slot) if *slot.get() != kind => {
                    slot.insert(Kind::Unclear);
                }
                Entry::Occupied(_) => {}
            }
        }
    }

    /// The `ids` attributes of an element declaration; `None` if unclear.
    fn element(&self, node: Node<'a, 'input>) -> Option<Attributes<'a>> {
        let mut found = Attributes::new();
        let inline = |name| node.children().find(|n| n.has_tag_name((XS, name)));
        if let Some(qname) = node.attribute("type") {
            let (prefix, local) = qname.split_once(':').unwrap_or(("", qname));
            match node.lookup_namespace_uri(Some(prefix).filter(|p| !p.is_empty())) {
                Some(XS) if local == "anyType" => self.anything(&mut found),
                Some(XS) => {}
                Some(namespace) if namespace == self.namespace => {
                    // A name without a complex type names a simple type.
                    if let Some(&definition) = self.types.get(local) {
                        self.visit(definition, &mut found, 0)?;
                    }
                }
                _ => return None,
            }
        } else if let Some(definition) = inline("complexType") {
            self.visit(definition, &mut found, 0)?;
        } else if inline("simpleType").is_some() {
        } else if node.attribute("substitutionGroup").is_some() {
            // The type of the group head; not followed here.
            return None;
        } else {
            // No type at all: xs:anyType, which admits any attribute.
            self.anything(&mut found);
        }
        Some(found)
    }

    // Attributes admitted by a wildcard are never assessed as `xs:ID`.
    fn anything(&self, found: &mut Attributes<'a>) {
        for name in self.ids {
            found.insert(name.as_str(), Kind::Other);
        }
    }

    fn visit(
        &self,
        node: Node<'a, 'input>,
        found: &mut Attributes<'a>,
        depth: usize,
    ) -> Option<()> {
        if depth > DEPTH {
            return None;
        }
        for child in node
            .children()
            .filter(|n| n.tag_name().namespace() == Some(XS))
        {
            match child.tag_name().name() {
                // Nested declarations have attributes of their own.
                "element" | "group" | "annotation" => {}
                "attribute" => {
                    let Some(name) = child.attribute("name") else {
                        continue;
                    };
                    let Some(name) = self.ids.iter().find(|n| *n == name) else {
                        continue;
                    };
                    if child.attribute("use") == Some("prohibited") {
                        found.remove(name.as_str());
                    } else if resolves(child, child.attribute("type"), XS, "ID") {
                        found.insert(name.as_str(), Kind::Id);
                    } else {
                        found.insert(name.as_str(), Kind::Other);
                    }
                }
                "attributeGroup" => match self.named(child, child.attribute("ref"), &self.groups) {
                    Definition::Found(group) => {
                        self.visit(group, found, depth.saturating_add(1))?;
                    }
                    Definition::Builtin | Definition::Unclear => return None,
                },
                "extension" | "restriction" => {
                    // Attributes of the base type first, then those declared here.
                    match self.named(child, child.attribute("base"), &self.types) {
                        Definition::Found(base) => {
                            self.visit(base, found, depth.saturating_add(1))?;
                        }
                        Definition::Builtin => {}
                        Definition::Unclear => return None,
                    }
                    self.visit(child, found, depth.saturating_add(1))?;
                }
                _ => self.visit(child, found, depth.saturating_add(1))?,
            }
        }
        Some(())
    }

    /// The definition a `QName` names in `table`.
    fn named(
        &self,
        node: Node<'a, 'input>,
        qname: Option<&str>,
        table: &HashMap<&'a str, Node<'a, 'input>>,
    ) -> Definition<'a, 'input> {
        let Some(qname) = qname else {
            return Definition::Unclear;
        };
        let (prefix, local) = qname.split_once(':').unwrap_or(("", qname));
        match node.lookup_namespace_uri(Some(prefix).filter(|p| !p.is_empty())) {
            Some(XS) if local == "anyType" => Definition::Unclear,
            Some(XS) => Definition::Builtin,
            // A simple type of the target namespace carries no attributes.
            Some(namespace) if namespace == self.namespace => table
                .get(local)
                .copied()
                .map_or(Definition::Builtin, Definition::Found),
            _ => Definition::Unclear,
        }
    }
}

/// Add an `xs:ID` value to `ids`; `false` for a duplicate or unclear typing.
fn identify(
    typing: &Typing,
    element: &str,
    attribute: &str,
    value: &str,
    ids: &mut HashSet<String>,
) -> bool {
    match typing
        .kinds
        .get(&(element.to_owned(), attribute.to_owned()))
    {
        // libxml2 strips the value before adding it to the ID table.
        Some(Kind::Id) => ids.insert(value.trim_matches([' ', '\t', '\n', '\r']).to_owned()),
        Some(Kind::Other) => true,
        Some(Kind::Unclear) | None => false,
    }
}

/// Whether a document that libxml2 accepted as a stream holds unique
/// `xs:ID` values and only resolvable IDREFs, so a tree would accept it too.
///
/// `false` means "unknown", not "invalid".
pub(super) fn accepts(bytes: &[u8], typing: &Typing) -> bool {
    scan(bytes, typing).unwrap_or(false)
}

fn scan(bytes: &[u8], typing: &Typing) -> Option<bool> {
    let mut reader = NsReader::from_reader(bytes);
    let mut ids: HashSet<String> = HashSet::new();
    let mut references: Vec<String> = Vec::new();
    loop {
        let (namespace, tag) = match reader.read_resolved_event().ok()? {
            (namespace, Event::Start(tag) | Event::Empty(tag)) => (namespace, tag),
            (_, Event::Eof) => break,
            _ => continue,
        };
        // Only elements of the target namespace: other namespaces may hold
        // wildcard content that libxml2 does not assess.
        if namespace != ResolveResult::Bound(Namespace(typing.namespace.as_str())) {
            return Some(false);
        }
        let element = tag.local_name();
        for attribute in tag.attributes().with_checks(false) {
            let attribute = attribute.ok()?;
            if attribute.key.as_namespace_binding().is_some() {
                continue;
            }
            let (space, local) = reader.resolver().resolve_attribute(attribute.key);
            let local = local.into_inner();
            match space {
                ResolveResult::Unbound => {}
                // xsi:type may change the typing; xml:id is an ID in a tree.
                ResolveResult::Bound(Namespace(XSI)) if local == "type" => return Some(false),
                ResolveResult::Bound(Namespace(XML)) if local == "id" => return Some(false),
                ResolveResult::Bound(_) => continue,
                ResolveResult::Unknown(_) => return Some(false),
            }
            let is_id = typing.ids.iter().any(|n| n == local);
            let is_idref = typing.idrefs.iter().any(|n| n == local);
            if !is_id && !is_idref {
                continue;
            }
            // XML 1.0 §3.3.3, as libxml2 normalizes attribute values.
            let value = attribute.normalized_value(XmlVersion::Implicit1_0).ok()?;
            if is_id && !identify(typing, element.into_inner(), local, &value, &mut ids) {
                return Some(false);
            }
            if is_idref {
                references.push(value.into_owned());
            }
        }
    }
    // XPath 1.0 §4.1: `references` resolves a value if any token is an ID.
    Some(
        references
            .iter()
            .all(|r| r.split_whitespace().any(|t| ids.contains(t))),
    )
}

#[cfg(test)]
mod tests {
    use super::{accepts, typing};
    use std::path::PathBuf;

    const SCHEMA: &str = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"
        xmlns="urn:t" targetNamespace="urn:t" elementFormDefault="qualified">
      <xs:complexType name="tgItem">
        <xs:attribute name="ID" type="xs:ID"/>
      </xs:complexType>
      <xs:complexType name="tgGuid">
        <xs:attribute name="ID" type="xs:string"/>
      </xs:complexType>
      <xs:element name="Root">
        <xs:complexType>
          <xs:sequence>
            <xs:element name="Item" type="tgItem" maxOccurs="unbounded"/>
            <xs:element name="Info" type="tgGuid" minOccurs="0"/>
            <xs:element name="Ref" minOccurs="0" maxOccurs="unbounded">
              <xs:complexType><xs:attribute name="IDRef" type="xs:IDREF"/></xs:complexType>
            </xs:element>
          </xs:sequence>
        </xs:complexType>
      </xs:element>
    </xs:schema>"#;

    fn schema(name: &str, text: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "bimrails-gaeb-identity-{}-{name}.xsd",
            std::process::id()
        ));
        std::fs::write(&path, text).expect("temporary schema");
        path
    }

    fn accepted(text: &str) -> bool {
        let path = schema("names", SCHEMA);
        let typing = typing(&path, &["IDRef".to_owned()]).expect("typing by element name");
        let _ = std::fs::remove_file(path);
        accepts(text.as_bytes(), &typing)
    }

    #[test]
    fn ids_are_typed_by_element_name() {
        let doc = |body: &str| format!(r#"<Root xmlns="urn:t">{body}</Root>"#);
        assert!(accepted(&doc(
            r#"<Item ID="a"/><Item ID="b"/><Ref IDRef=" a "/>"#
        )));
        // The same value on an attribute that is not xs:ID is no duplicate.
        assert!(accepted(&doc(r#"<Item ID="a"/><Info ID="a"/>"#)));
        assert!(!accepted(&doc(r#"<Item ID="a"/><Item ID=" a"/>"#)));
        // A reference to a value that is no xs:ID does not resolve.
        assert!(!accepted(&doc(
            r#"<Item ID="a"/><Info ID="b"/><Ref IDRef="b"/>"#
        )));
        let typed = r#"<Item xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:type="tgItem" ID="a"/>"#;
        assert!(!accepted(&doc(typed)));
        assert!(!accepted(&doc(r#"<Item xml:id="a" ID="b"/>"#)));
        assert!(!accepted(
            r#"<Root xmlns="urn:t"><x:Item xmlns:x="urn:x" ID="a"/></Root>"#
        ));
    }

    #[test]
    fn unclear_schemas_have_no_typing() {
        for (name, change) in [
            ("any", r#"<xs:any processContents="lax"/></xs:sequence>"#),
            (
                "derived",
                r#"</xs:sequence><xs:attribute name="K"><xs:simpleType><xs:restriction base="xs:ID"/></xs:simpleType></xs:attribute>"#,
            ),
        ] {
            let text = SCHEMA.replacen("</xs:sequence>", change, 1);
            let path = schema(name, &text);
            assert!(typing(&path, &[]).is_none(), "{name}");
            let _ = std::fs::remove_file(path);
        }
    }
}
