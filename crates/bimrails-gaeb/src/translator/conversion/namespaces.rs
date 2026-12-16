//! Replaces the source GAEB namespace URI with the target URI in declarations that are in use.
//! Unused aliases and declarations inside removed fragments stay unchanged (XML Namespaces §6.1).

use super::{Diagnostic, Document, Edit, Loss};
use quick_xml::{
    Reader, XmlVersion,
    events::{BytesStart, Event},
    name::{Prefix, PrefixDeclaration},
};
use std::{collections::HashMap, ops::Range};

// XML Namespaces §6.1. Only rewrite a declaration referenced in its scope.
// An idle alias may already denote the target namespace before conversion.
#[derive(Default)]
struct Scope {
    active: HashMap<String, Vec<Option<Range<usize>>>>,
    declared: Vec<(usize, String)>,
    used: Vec<Range<usize>>,
    depth: usize,
}

impl Scope {
    fn leave(&mut self) {
        while let Some((depth, name)) = self.declared.last() {
            if *depth != self.depth {
                break;
            }
            if let Some(stack) = self.active.get_mut(name) {
                stack.pop();
            }
            self.declared.pop();
        }
        self.depth = self.depth.saturating_sub(1);
    }

    fn reference(&mut self, prefix: &str) {
        if let Some(stack) = self.active.get_mut(prefix)
            && let Some(entry) = stack.last_mut()
            && let Some(range) = entry.take()
        {
            self.used.push(range);
        }
    }

    fn enter(&mut self, tag: &BytesStart<'_>, doc: &Document, old: &str) -> Result<(), Diagnostic> {
        self.depth = self.depth.saturating_add(1);
        let error = |message| Diagnostic::unlocated("xml.namespace", message);
        let mut prefixes = Vec::new();
        for attr in tag.attributes().with_checks(false) {
            let attr = attr.map_err(|e| error(e.to_string()))?;
            let value = || {
                attr.normalized_value(XmlVersion::Implicit1_0)
                    .map_err(|e| error(e.to_string()))
            };
            let Some(binding) = attr.key.as_namespace_binding() else {
                let Some(prefix) = attr.key.prefix() else {
                    continue;
                };
                prefixes.push(prefix.into_inner().to_owned());
                if attr.key.local_name().as_ref() == "type" {
                    // XSD 1.0 §2.6.1: xsi:type carries a QName, including a possible default namespace.
                    prefixes.push(
                        value()?
                            .trim()
                            .split_once(':')
                            .map_or("", |v| v.0)
                            .to_owned(),
                    );
                }
                continue;
            };
            let name = match binding {
                PrefixDeclaration::Default => "",
                PrefixDeclaration::Named(name) => name,
            };
            let range = if value()? == old {
                Some(
                    doc.xml_bytes()
                        .subslice_range(attr.value.as_bytes())
                        .ok_or_else(|| error("namespace outside source".into()))?
                        .into(),
                )
            } else {
                None
            };
            self.declared.push((self.depth, name.to_owned()));
            self.active.entry(name.to_owned()).or_default().push(range);
        }
        self.reference(tag.name().prefix().map_or("", Prefix::into_inner));
        for prefix in prefixes {
            self.reference(&prefix);
        }
        Ok(())
    }
}

pub(super) fn translate(
    doc: &Document,
    old: &str,
    new: &'static str,
    removed: &[Loss],
    edits: &mut Vec<Edit<'_>>,
) -> Result<(), Diagnostic> {
    if old == new {
        return Ok(());
    }
    let mut scope = Scope::default();
    let mut reader = Reader::from_reader(doc.xml_bytes());
    loop {
        match reader
            .read_event()
            .map_err(|e| Diagnostic::unlocated("xml.namespace", e.to_string()))?
        {
            Event::Start(tag) => scope.enter(&tag, doc, old)?,
            Event::Empty(tag) => {
                scope.enter(&tag, doc, old)?;
                scope.leave();
            }
            Event::End(_) => scope.leave(),
            Event::Eof => break,
            _ => {}
        }
    }
    for range in scope.used {
        let index = removed.partition_point(|loss| loss.offset <= range.start);
        if removed
            .get(..index)
            .and_then(|s| s.last())
            .is_none_or(|loss| range.start >= loss.offset.saturating_add(loss.original.len()))
        {
            edits.push(Edit { range, value: new });
        }
    }
    Ok(())
}
