//! XSD 1.0 §4.2.2. The GAEB X50/X51 variants redefine types across three
//! schemas. libxml2 cannot look through the intermediate redefinitions.
use roxmltree::{Document, Node};
use std::path::Path;

const XS: &str = "http://www.w3.org/2001/XMLSchema";

fn elements<'a, 'input>(node: Node<'a, 'input>) -> impl Iterator<Item = Node<'a, 'input>> {
    node.children().filter(Node::is_element)
}

fn definitions(base: &str, link: Node<'_, '_>) -> Result<String, String> {
    let xml = Document::parse(base).map_err(|e| e.to_string())?;
    let root = xml.root_element();
    let mut renamed = Vec::new();
    let mut derived = String::new();
    for ty in elements(link).filter(|n| !n.has_tag_name((XS, "annotation"))) {
        let name = ty.attribute("name").ok_or("missing redefined type name")?;
        let original = elements(root)
            .find(|n| n.tag_name() == ty.tag_name() && n.attribute("name") == Some(name))
            .and_then(|n| n.attribute_node("name"))
            .ok_or_else(|| format!("missing base type {name}"))?;
        let reference = ty
            .descendants()
            .filter_map(|n| n.attribute_node("base"))
            .find(|a| a.value() == name)
            .ok_or_else(|| format!("missing base reference {name}"))?;
        // Only the derivation points to the old type. All other references,
        // including recursive references in the base, use the new type.
        let mut alias = format!("{name}_base");
        while elements(root).any(|n| n.attribute("name") == Some(&alias)) {
            alias.push('_');
        }
        renamed.push((original.range_value(), alias.clone()));
        let raw = ty.document().input_text();
        let range = reference.range_value();
        derived.push_str(
            raw.get(ty.range().start..range.start)
                .ok_or("invalid base reference")?,
        );
        derived.push_str(&alias);
        derived.push_str(
            raw.get(range.end..ty.range().end)
                .ok_or("invalid base reference")?,
        );
    }
    let body = root.first_child().ok_or("empty base schema")?.range().start;
    let end = root.last_child().ok_or("empty base schema")?.range().end;
    let mut result = String::new();
    let mut start = body;
    renamed.sort_by_key(|(r, _)| r.start);
    for (range, name) in renamed {
        result.push_str(base.get(start..range.start).ok_or("invalid redefinition")?);
        result.push_str(&name);
        start = range.end;
    }
    result.push_str(base.get(start..end).ok_or("invalid schema body")?);
    result.push_str(&derived);
    Ok(result)
}

pub(super) fn expand(path: &Path, depth: u8) -> Result<String, String> {
    if depth == 0 {
        return Err("cyclic or excessive XSD nesting".into());
    }
    let mut source = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let xml = Document::parse(&source).map_err(|e| e.to_string())?;
    let Some(link) = elements(xml.root_element())
        .find(|n| n.has_tag_name((XS, "redefine")) || n.has_tag_name((XS, "include")))
    else {
        return Ok(source);
    };
    let location = link
        .attribute("schemaLocation")
        .ok_or("missing schemaLocation")?;
    let base = expand(&path.with_file_name(location), depth.saturating_sub(1))?;
    let body = definitions(&base, link)?;
    source.replace_range(link.range(), &body);
    Ok(source)
}
