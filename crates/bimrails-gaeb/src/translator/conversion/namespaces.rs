//! Replaces the source GAEB namespace URI with the target URI in declarations that are in use.
//! Unused aliases stay unchanged (Namespaces in XML §6.1).

use crate::translator::tree::{Id, Tree};
use std::collections::HashSet;

// A declaration, by element and attribute name.
type Declaration = (Id, String);

// Namespaces in XML §6.1: a prefix refers to the innermost declaration in scope.
fn resolve(tree: &Tree, from: Id, prefix: Option<&str>) -> Option<Declaration> {
    let name = prefix.map_or_else(|| "xmlns".to_owned(), |p| format!("xmlns:{p}"));
    let mut current = Some(from);
    while let Some(node) = current {
        if tree.attribute(node, &name).is_some() {
            return Some((node, name));
        }
        current = tree.parent(node);
    }
    None
}

fn prefix(name: &str) -> Option<&str> {
    name.split_once(':').map(|(p, _)| p)
}

fn visit(tree: &Tree, node: Id, used: &mut HashSet<Declaration>) {
    let Some(element) = tree.element_ref(node) else {
        return;
    };
    let mut prefixes = vec![prefix(&element.name)];
    for (name, value) in &element.attributes {
        if name == "xmlns" || name.starts_with("xmlns:") {
            continue;
        }
        if let Some(p) = prefix(name) {
            prefixes.push(Some(p));
            // XSD 1.0 §2.6.1: xsi:type carries a QName, including a possible default namespace.
            if name.ends_with(":type") {
                prefixes.push(prefix(value.trim()));
            }
        }
    }
    for p in prefixes {
        if let Some(declaration) = resolve(tree, node, p) {
            used.insert(declaration);
        }
    }
    for child in tree.children(node) {
        visit(tree, child, used);
    }
}

pub(super) fn translate(tree: &mut Tree, old: &str, new: &'static str) {
    if old == new {
        return;
    }
    let mut used = HashSet::new();
    let root = tree.root();
    let elements: Vec<Id> = tree.children(root).collect();
    for node in elements {
        visit(tree, node, &mut used);
    }
    for (node, name) in used {
        if tree.attribute(node, &name) == Some(old) {
            tree.set_attribute(node, &name, new);
        }
    }
}
