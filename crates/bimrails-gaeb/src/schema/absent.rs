//! XSD 1.0 Part 1 §3.3.2, §3.7.2 and §3.10.2: an element, a group reference
//! or a wildcard with `maxOccurs="0"` corresponds to no component at all.
//! libxml2 keeps such a particle as an optional one, so a choice that holds
//! one accepts no content. The GAEB 3.1 X84 schemas mark every element the
//! phase omits this way, and leave `CompleteText` as the only choice of
//! `tgDescription`.
//!
//! libxml2 then reads the schema from a tree without a base URI, so the
//! locations of its imports become absolute paths.
use libxml::{
    parser::{Parser, ParserOptions},
    tree::{Document, Node},
};
use std::path::Path;

const XS: &str = "http://www.w3.org/2001/XMLSchema";
const PARTICLES: [&str; 3] = ["element", "group", "any"];
const LINKS: [&str; 3] = ["import", "include", "redefine"];

fn absent(occurs: Option<&str>) -> bool {
    occurs.map(str::trim) == Some("0")
}

/// Whether the schema text declares a particle that may not occur.
fn declares(source: &str) -> Result<bool, String> {
    let xml = roxmltree::Document::parse_with_options(
        source,
        roxmltree::ParsingOptions {
            allow_dtd: true,
            ..roxmltree::ParsingOptions::default()
        },
    )
    .map_err(|e| e.to_string())?;
    Ok(xml.descendants().any(|n| {
        n.tag_name().namespace() == Some(XS)
            && PARTICLES.contains(&n.tag_name().name())
            && absent(n.attribute("maxOccurs"))
    }))
}

fn collect(node: &Node, found: &mut Vec<Node>, links: &mut Vec<Node>) {
    for child in node.get_child_elements() {
        let schema = child.get_namespace().is_some_and(|ns| ns.get_href() == XS);
        let name = child.get_name();
        if schema
            && PARTICLES.contains(&name.as_str())
            && absent(child.get_property("maxOccurs").as_deref())
        {
            found.push(child);
            continue;
        }
        if schema && LINKS.contains(&name.as_str()) {
            links.push(child.clone());
        }
        collect(&child, found, links);
    }
}

fn pruned(document: Document, path: &Path) -> Result<Document, String> {
    let (mut found, mut links) = (Vec::new(), Vec::new());
    if let Some(root) = document.get_root_element() {
        collect(&root, &mut found, &mut links);
    }
    for mut node in found {
        node.unlink_node();
    }
    for mut link in links {
        if let Some(location) = link.get_property("schemaLocation") {
            let target =
                std::path::absolute(super::linked(path, &location)).map_err(|e| e.to_string())?;
            let target = target.to_str().ok_or("schema path is not UTF-8")?;
            link.set_property("schemaLocation", target)
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(document)
}

fn options() -> ParserOptions<'static> {
    ParserOptions {
        no_net: true,
        no_def_dtd: true,
        ..ParserOptions::default()
    }
}

/// The schema file without its absent particles; `None` if it has none.
pub(super) fn file(path: &Path) -> Result<Option<Document>, String> {
    let source = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    if !declares(&source)? {
        return Ok(None);
    }
    let name = path.to_str().ok_or("schema path is not UTF-8")?;
    let document = Parser::default()
        .parse_file_with_options(name, options())
        .map_err(|e| format!("{}: {e:?}", path.display()))?;
    pruned(document, path).map(Some)
}

/// The schema text of the file at `path` without its absent particles;
/// `None` if it has none.
pub(super) fn text(source: &str, path: &Path) -> Result<Option<Document>, String> {
    if !declares(source)? {
        return Ok(None);
    }
    let document = Parser::default()
        .parse_string_with_options(source, options())
        .map_err(|e| format!("{e:?}"))?;
    pruned(document, path).map(Some)
}

#[cfg(test)]
mod tests {
    use libxml::schemas::{SchemaParserContext, SchemaValidationContext};

    const SCHEMA: &str = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
        <xs:element name="Description">
            <xs:complexType>
                <xs:choice>
                    <xs:element name="CompleteText"/>
                    <xs:element name="OutlineText" minOccurs="0" maxOccurs="0"/>
                </xs:choice>
            </xs:complexType>
        </xs:element>
    </xs:schema>"#;

    fn valid(document: &str) -> bool {
        let schema = super::text(SCHEMA, std::path::Path::new("test.xsd"))
            .expect("schema parses")
            .expect("schema has an absent particle");
        let mut parser = SchemaParserContext::try_from_document(&schema).expect("parser context");
        let mut context =
            SchemaValidationContext::from_parser(&mut parser).expect("schema compiles");
        let instance = libxml::parser::Parser::default()
            .parse_string(document)
            .expect("instance parses");
        context.validate_document(&instance).is_ok()
    }

    #[test]
    fn a_choice_of_one_present_particle_requires_it() {
        assert!(!valid("<Description/>"));
        assert!(!valid("<Description><OutlineText/></Description>"));
        assert!(valid("<Description><CompleteText/></Description>"));
    }

    #[test]
    fn schemas_without_absent_particles_stay_as_they_are() {
        let schema = SCHEMA.replace(r#" maxOccurs="0""#, "");
        assert!(
            super::text(&schema, std::path::Path::new("test.xsd"))
                .expect("schema parses")
                .is_none()
        );
    }
}
