use super::{
    Diagnostic, Document,
    fields::required,
    parse,
    rewrite::{self, Edit},
    scalar,
    shapes::{Edition, Shape},
    version::Translator,
};
use roxmltree::Node;
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};

/// Source bytes omitted by the target translator.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct Loss {
    /// Element or attribute path in the source.
    pub path: String,
    /// Why the target cannot carry these bytes.
    pub reason: String,
    /// Offset in the original input.
    pub offset: usize,
    /// Exact fragment, including leading whitespace for attributes.
    pub original: Vec<u8>,
}

/// A translated document may still require input to satisfy its target XSD.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Conversion {
    /// Document in the requested edition.
    pub document: Document,
    /// Omitted fragments in source order.
    pub losses: Vec<Loss>,
    /// Missing target fields or preserved incompatible content, located in the source.
    pub open: Vec<Diagnostic>,
}

impl Document {
    /// Change version, choosing the most recent release of the original phase.
    ///
    /// # Errors
    /// The input must be identifiable and the target must support this phase.
    pub fn convert(&self, version: &str) -> Result<Conversion, Diagnostic> {
        self.change_edition(version, None)
    }

    /// Select a specific target `VersDate`, e.g. for returning to an older release.
    ///
    /// # Errors
    /// The input must be identifiable and the release must support this phase.
    pub fn convert_release(&self, version: &str, release: &str) -> Result<Conversion, Diagnostic> {
        self.change_edition(version, Some(release))
    }

    fn change_edition(
        &self,
        version: &str,
        release: Option<&str>,
    ) -> Result<Conversion, Diagnostic> {
        let profile = self.identified()?;
        let unavailable = || {
            self.at(
                0,
                "gaeb.unsupported",
                format!(
                    "X{} is unavailable in GAEB {version} ({})",
                    profile.phase,
                    release.unwrap_or("latest")
                ),
            )
        };
        let writer = Translator::find(version).ok_or_else(unavailable)?;
        writer.write(self, release, unavailable)
    }
}

impl Translator {
    fn write(
        &self,
        doc: &Document,
        release: Option<&str>,
        unavailable: impl Fn() -> Diagnostic,
    ) -> Result<Conversion, Diagnostic> {
        let source = doc
            .content
            .edition
            .ok_or_else(|| doc.at(0, "gaeb.unsupported", "unknown source edition".into()))?;
        let profile = source.profile;
        let target = self
            .edition(profile.phase, release)
            .ok_or_else(unavailable)?;
        let xml = parse(doc)?;
        let root = xml.root_element();
        let info = required(root, "GAEBInfo")?;
        let date = required(info, "VersDate")?;
        let mut plan = Plan {
            doc,
            source,
            target,
            quantities: doc
                .content
                .items()
                .filter(|item| item.facts.free_quantity || item.facts.has_whole_split())
                .map(|item| (item.offset, &item.facts))
                .collect(),
            edits: vec![],
            fragments: vec![],
            losses: vec![],
            open: vec![],
        };
        plan.project(root)?;
        plan.identity(
            required(info, "Version")?,
            profile.version,
            target.profile.version,
        )?;
        plan.identity(date, source.date, target.date)?;
        plan.losses.sort_by_key(|loss| loss.offset);
        plan.open.sort_by_key(|d| (d.line, d.column));
        let mut edits = plan.edits;
        edits.extend(plan.fragments.iter().map(|(range, value)| Edit {
            range: range.clone(),
            value,
        }));
        namespaces::translate(
            doc,
            profile.namespace,
            target.profile.namespace,
            &plan.losses,
            &mut edits,
        )?;
        if doc.encoded.is_some() {
            for loss in &mut plan.losses {
                let end = doc.original_offset(loss.offset + loss.original.len());
                loss.offset = doc.original_offset(loss.offset);
                loss.original = doc.as_bytes()[loss.offset..end].to_vec();
            }
        }
        Ok(Conversion {
            document: rewrite::write(doc, edits)?,
            losses: plan.losses,
            open: plan.open,
        })
    }
}

struct Plan<'a> {
    doc: &'a Document,
    source: Edition,
    target: Edition,
    quantities: HashMap<usize, &'a crate::rules::ItemFacts>,
    edits: Vec<Edit<'static>>,
    fragments: Vec<(Range<usize>, String)>,
    losses: Vec<Loss>,
    open: Vec<Diagnostic>,
}

fn path(node: Node<'_, '_>) -> String {
    let parts: Vec<_> = node
        .ancestors()
        .filter(Node::is_element)
        .map(|n| n.tag_name().name())
        .collect();
    parts.into_iter().rev().fold(String::new(), |mut p, name| {
        p.push('/');
        p.push_str(name);
        p
    })
}

mod identity;
mod legacy;
mod namespaces;

impl Plan<'_> {
    fn omitted_groups(&self) -> HashSet<usize> {
        self.doc
            .content
            .lots
            .iter()
            .filter(|g| !self.source.legacy() && self.target.legacy() && g.can_omit())
            .map(|g| g.offset)
            .collect()
    }

    fn omit(&mut self, path: String, range: Range<usize>) {
        self.edits.push(Edit {
            range: range.clone(),
            value: "",
        });
        self.losses.push(Loss {
            reason: if path == "/GAEB/Order/InvoiceInfo" {
                "tgInvoiceInfo denotes the recipient address in 3.1 and invoice data in 3.2–3.4"
                    .into()
            } else {
                format!(
                    "not representable in GAEB {} ({}) X{}",
                    self.target.profile.version, self.target.date, self.target.profile.phase
                )
            },
            path,
            offset: range.start,
            original: self.doc.xml_bytes()[range].to_vec(),
        });
    }

    fn specialize(&mut self, node: Node<'_, '_>, from: Shape, to: Shape) -> (Shape, Shape) {
        let Some(name) = super::shapes::refinement(node) else {
            return (from, to);
        };
        let key = format!("^{name}");
        let Some(old) = from.child(&key) else {
            return (from, to);
        };
        if let Some(new) = to.child(&key) {
            return (old, new);
        }
        if let Some(attr) = node.attribute_node((super::shapes::XSI, "type")) {
            self.remove_attribute(node, "@xsi:type", attr.range());
        }
        (old, to)
    }

    fn remove_attribute(&mut self, node: Node<'_, '_>, name: &str, mut range: Range<usize>) {
        let data = self.doc.xml_bytes();
        while range.start > 0 && data[range.start - 1].is_ascii_whitespace() {
            range.start -= 1;
        }
        self.omit(format!("{}/{name}", path(node)), range);
    }

    fn length(&mut self, at: usize, field: &str, limit: usize) {
        self.open.push(self.doc.at(
            at,
            "gaeb.length",
            format!("{field} exceeds maxLength of {limit} characters"),
        ));
    }

    fn attributes(&mut self, node: Node<'_, '_>, from: Shape, to: Shape) {
        for attr in node.attributes() {
            let name = match attr.namespace() {
                None => format!("@{}", attr.name()),
                Some("http://www.w3.org/XML/1998/namespace") => format!("@xml:{}", attr.name()),
                _ => continue,
            };
            let Some(old) = from.child(&name) else {
                continue;
            };
            if let Some(new) = to.child(&name)
                && !new.incompatible(old, || Some(attr.value().to_owned()))
            {
                if let Some(limit) = new.max_length()
                    && attr.value().chars().count() > limit
                {
                    self.length(attr.range().start, &format!("{}/{name}", path(node)), limit);
                }
            } else {
                self.remove_attribute(node, &name, attr.range());
            }
        }
    }

    // 3.1 tgTextComplement outside X84 requires both wrappers, but tgMLText
    // permits zero children. From 3.2 the wrappers are optional.
    fn complement(&mut self, node: Node<'_, '_>, name: &str) {
        let boundary = if name == "ComplCaption" {
            node.first_element_child().map(|n| n.range().start)
        } else {
            node.last_element_child().map(|n| n.range().end)
        };
        if let Some(at) = boundary {
            let prefix = node
                .tag_name()
                .namespace()
                .and_then(|ns| node.lookup_prefix(ns));
            let empty = prefix.map_or_else(|| format!("<{name}/>"), |p| format!("<{p}:{name}/>"));
            self.fragments.push((at..at, empty));
        }
    }

    fn required(&mut self, node: Node<'_, '_>, from: Shape, to: Shape, retained: &[&str]) {
        for name in to.missing(node, retained) {
            if name == "CompleteText|OutlineText"
                && !from.required().any(|n| n == name)
                && self.empty_description(node)
            {
                continue;
            }
            if self.target.legacy()
                && node.tag_name().name() == "TextComplement"
                && retained.contains(&"ComplBody")
                && matches!(name, "ComplCaption" | "ComplTail")
            {
                self.complement(node, name);
            } else if name == "@Type"
                && from.child(name).is_none()
                && matches!(
                    node.tag_name().name().strip_prefix("LblUPComp"),
                    Some("1" | "2" | "3" | "4" | "5" | "6")
                )
            {
                // GAEB 3.2–3.4 tgLblUpComp/tgUpCompType: a legacy
                // component label carries no classification.
                let range = node.range();
                let start = range.start
                    + self.doc.xml_bytes()[range]
                        .iter()
                        .position(|&b| b.is_ascii_whitespace() || matches!(b, b'/' | b'>'))
                        .unwrap_or_default();
                self.edits.push(Edit {
                    range: start..start,
                    value: r#" Type="Unknown""#,
                });
            } else {
                self.open.push(self.doc.at(
                    node.range().start,
                    "gaeb.required",
                    format!("missing {}/{name}", path(node)),
                ));
            }
        }
    }

    fn keep<'a>(
        &mut self,
        node: Node<'_, '_>,
        child: Node<'a, '_>,
        old: Shape,
        to: Shape,
    ) -> Option<(&'a str, Shape)> {
        let name = child.tag_name().name();
        let Some(target) = to.child(name) else {
            return self.order_alias(child, to);
        };
        if name == "Description"
            && self.target.profile.phase == "84"
            && !to.required().any(|n| n == name)
            && legacy::outline_only(child, old, target)
        {
            return None;
        }
        let item = || self.quantities.get(&node.range().start);
        if name == "QtySplit"
            && target.required().any(|n| n == "CtlgAssign")
            && !old.required().any(|n| n == "CtlgAssign")
            && item().is_some_and(|item| item.has_whole_split())
            && legacy::plain_split(child)
        {
            return None;
        }
        // Order tgInvoiceInfo: no shared fields between the two meanings.
        if name == "InvoiceInfo"
            && node.tag_name().name() == "Order"
            && old.child("Address").is_some() != target.child("Address").is_some()
            && child.children().filter(Node::is_element).all(|n| {
                n.tag_name().namespace() == child.tag_name().namespace()
                    && old.child(n.tag_name().name()).is_some()
                    && target.child(n.tag_name().name()).is_none()
            })
        {
            return None;
        }
        if node.tag_name().name() == "GAEBInfo" && matches!(name, "Version" | "VersDate") {
            return Some((name, target));
        }
        // 3.1 §2.8.2.8 forbids a preset quantity in X83 for free
        // quantities. The X83 tgItem choice enforces it from 3.2.
        if name == "Qty"
            && self.source.legacy()
            && !self.target.legacy()
            && self.target.profile.phase == "83"
            && node.tag_name().name() == "Item"
            && item().is_some_and(|item| item.free_quantity)
        {
            return None;
        }
        if name == "QtySpec"
            && node.tag_name().name() == "SubDescr"
            && self.target.legacy()
            && super::fields::child(node, "QtyTBD").is_some()
        {
            return None;
        }
        (!target.incompatible(old, || scalar(child))).then_some((name, target))
    }

    // tgCtlgType: 3.3/3.4 accept user-defined types; 3.1/3.2 only
    // enumerate fixed categories, including "miscellaneous".
    fn catalogue_type(&mut self, node: Node<'_, '_>) -> Result<(), Diagnostic> {
        let start = self.edits.len();
        rewrite::scalar(self.doc, node, "miscellaneous", &mut self.edits)?;
        let changes = &self.edits[start..];
        if let (Some(first), Some(last)) = (changes.first(), changes.last()) {
            let range = first.range.start..last.range.end;
            self.losses.push(Loss {
                path: path(node),
                reason: "tgCtlgType does not list this category, classified as miscellaneous"
                    .into(),
                offset: range.start,
                original: self.doc.xml_bytes()[range].to_vec(),
            });
        }
        Ok(())
    }

    fn project(&mut self, root: Node<'_, '_>) -> Result<(), Diagnostic> {
        let source = self.source;
        let namespace = source.profile.namespace;
        let groups = self.omitted_groups();
        let mut pending = vec![(root, source.input_for(self.target), self.target.root)];
        while let Some((node, from, to)) = pending.pop() {
            let (from, to) = self.specialize(node, from, to);
            self.attributes(node, from, to);
            if let Some(limit) = to.max_length()
                && scalar(node).is_some_and(|s| s.chars().count() > limit)
            {
                self.length(node.range().start, &path(node), limit);
            }
            if node.tag_name().name() == "Cur" && to.child("^tgISOCur").is_some() {
                self.order_currency(node);
            }
            if node.tag_name().name() == "MastAgrLbl"
                && from.child("span").is_some() != to.child("span").is_some()
            {
                self.agreement_label(node, to);
                continue;
            }
            let mut retained = Vec::new();
            for child in node.children().filter(Node::is_element) {
                let name = child.tag_name().name();
                let old = from.child(name);
                if child.tag_name().namespace() != Some(namespace)
                    || (old.is_none()
                        && to.child(name).is_none()
                        && source.profile.version != self.target.profile.version)
                {
                    self.open.push(self.doc.at(
                        child.range().start,
                        "gaeb.extension",
                        format!(
                            "preserved extension {:?} at {}",
                            child.tag_name(),
                            path(child)
                        ),
                    ));
                    continue;
                }
                let Some(old) = old else {
                    retained.push(name);
                    continue;
                };
                if (name == "LotGrp" && groups.contains(&child.range().start))
                    || (name == "PriceModification"
                        && source.legacy()
                        && !self.target.legacy()
                        && legacy::empty_modifier(child))
                {
                    self.omit(path(child), child.range());
                } else if let Some((name, new)) = self.keep(node, child, old, to) {
                    pending.push((child, old, new));
                    retained.push(name);
                } else if name == "Multiplicator"
                    && node.tag_name().name() == "PriceModification"
                    && to.child(name).is_some()
                {
                    // Keep annotations and unknown data when the factor itself is unavailable.
                    self.open.push(self.doc.at(
                        child.range().start,
                        "gaeb.required",
                        format!("missing decimal value at {}", path(child)),
                    ));
                    retained.push(name);
                } else if name == "CtlgType"
                    && node.tag_name().name() == "Ctlg"
                    && to.child(name).is_some()
                    && scalar(child).is_some_and(|s| !s.trim().is_empty())
                {
                    self.catalogue_type(child)?;
                    retained.push(name);
                } else {
                    self.omit(path(child), child.range());
                }
            }
            self.free_quantity(node, &mut retained);
            self.required(node, from, to, &retained);
        }
        Ok(())
    }
}
