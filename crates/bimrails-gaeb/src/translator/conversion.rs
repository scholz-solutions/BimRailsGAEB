use super::{
    Diagnostic, Document, parse,
    rewrite::{self, Edit},
    scalar,
    shapes::{Edition, Shape},
};
use roxmltree::Node;
use std::{collections::HashSet, ops::Range};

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
        let target = Edition::find(version, profile.phase, release).ok_or_else(|| {
            self.at(
                0,
                "gaeb.unsupported",
                format!(
                    "X{} is unavailable in GAEB {version} ({})",
                    profile.phase,
                    release.unwrap_or("latest")
                ),
            )
        })?;
        let xml = parse(self)?;
        let root = xml.root_element();
        let header = |node: Node<'_, '_>, name: &str| node.has_tag_name((profile.namespace, name));
        let info = root
            .children()
            .find(|&n| header(n, "GAEBInfo"))
            .ok_or_else(|| self.at(0, "gaeb.missing", "missing GAEBInfo".into()))?;
        let member = |name| {
            info.children().find(|&n| header(n, name)).ok_or_else(|| {
                self.at(
                    info.range().start,
                    "gaeb.missing",
                    format!("missing GAEBInfo/{name}"),
                )
            })
        };
        let date = member("VersDate")?;
        let original = scalar(date);
        let source = Edition::find(profile.version, profile.phase, original.as_deref())
            .or_else(|| Edition::find(profile.version, profile.phase, None))
            .ok_or_else(|| self.at(0, "gaeb.unsupported", "unknown source edition".into()))?;
        let mut plan = Plan {
            doc: self,
            target,
            edits: vec![],
            fragments: vec![],
            losses: vec![],
            open: vec![],
        };
        plan.project(root, source)?;
        plan.losses.sort_by_key(|loss| loss.offset);
        plan.open.sort_by_key(|d| (d.line, d.column));
        let mut edits = plan.edits;
        edits.extend(plan.fragments.iter().map(|(range, value)| Edit {
            range: range.clone(),
            value,
        }));
        rewrite::namespaces(
            self,
            profile.namespace,
            target.profile.namespace,
            &plan.losses,
            &mut edits,
        )?;
        rewrite::scalar(self, member("Version")?, target.profile.version, &mut edits)?;
        rewrite::scalar(self, date, target.date, &mut edits)?;
        if self.encoded.is_some() {
            for loss in &mut plan.losses {
                let end = self.original_offset(loss.offset + loss.original.len());
                loss.offset = self.original_offset(loss.offset);
                loss.original = self.as_bytes()[loss.offset..end].to_vec();
            }
        }
        Ok(Conversion {
            document: rewrite::write(self, edits)?,
            losses: plan.losses,
            open: plan.open,
        })
    }
}

struct Plan<'a> {
    doc: &'a Document,
    target: Edition,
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

mod legacy;

// X84 tgLotGrp forbids RefLotNo in 3.2–3.4 and requires it in 3.1.
// A wage adjustment may reference the group. In that case retain the group
// and request the missing membership rather than break an IDREF.
fn unrepresentable_groups(
    root: Node<'_, '_>,
    source: Edition,
    target: Edition,
) -> HashSet<roxmltree::NodeId> {
    let profile = source.profile;
    if profile.phase != "84" || profile.version == "3.1" || target.profile.version != "3.1" {
        return HashSet::new();
    }
    let references: HashSet<_> = root
        .descendants()
        .filter_map(|n| n.attribute("IDRef"))
        .map(str::trim)
        .collect();
    root.descendants()
        .filter(|n| n.has_tag_name((profile.namespace, "LotGrp")))
        .filter(|n| {
            n.parent_element()
                .is_some_and(|parent| parent.has_tag_name((profile.namespace, "BoQ")))
        })
        .filter(|n| {
            n.attribute("ID")
                .is_some_and(|id| !references.contains(id.trim()))
        })
        .filter(|n| {
            !n.children()
                .any(|child| child.has_tag_name((profile.namespace, "RefLotNo")))
        })
        .map(|n| n.id())
        .collect()
}

impl Plan<'_> {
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
            if to
                .child(&name)
                .is_none_or(|new| new.incompatible(old, || Some(attr.value().to_owned())))
            {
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
        for name in to.required() {
            let found = match name.strip_prefix('@') {
                Some(attribute) => node.has_attribute(attribute),
                None => name.split('|').any(|n| retained.contains(&n)),
            };
            if found
                || (name == "CompleteText|OutlineText"
                    && !from.required().any(|n| n == name)
                    && self.empty_description(node))
            {
                continue;
            }
            if self.target.profile.version == "3.1"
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
        // GAEB 3.1 tgSubDescr: choice. From 3.2 tgSubDescr requires
        // QtySpec before QtyTBD. Keep the decision visible to the caller.
        if node.tag_name().name() == "SubDescr"
            && self.target.profile.version != "3.1"
            && retained.contains(&"QtyTBD")
            && !retained.contains(&"QtySpec")
        {
            self.open.push(self.doc.at(
                node.range().start,
                "gaeb.required",
                format!("missing {}/QtySpec before QtyTBD", path(node)),
            ));
        }
    }

    fn keep<'a>(
        &mut self,
        node: Node<'_, '_>,
        child: Node<'a, '_>,
        old: Shape,
        to: Shape,
        version: &str,
    ) -> Option<(&'a str, Shape)> {
        let name = child.tag_name().name();
        let Some(target) = to.child(name) else {
            return self.order_alias(child, to);
        };
        if name == "Description"
            && version == "3.1"
            && self.target.profile.phase == "84"
            && self.target.profile.version != "3.1"
            && !to.required().any(|n| n == name)
            && legacy::outline_only(child, old, target)
        {
            return None;
        }
        if name == "QtySplit"
            && target.required().any(|n| n == "CtlgAssign")
            && !old.required().any(|n| n == "CtlgAssign")
            && legacy::whole_quantity(node, child)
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
            && version == "3.1"
            && self.target.profile.version != "3.1"
            && self.target.profile.phase == "83"
            && node.tag_name().name() == "Item"
            && super::award::text(node, "QtyTBD").as_deref() == Some("Yes")
        {
            return None;
        }
        if name == "QtySpec"
            && node.tag_name().name() == "SubDescr"
            && self.target.profile.version == "3.1"
            && node.children().any(|n| {
                n.has_tag_name((node.tag_name().namespace().unwrap_or_default(), "QtyTBD"))
            })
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

    fn project(&mut self, root: Node<'_, '_>, source: Edition) -> Result<(), Diagnostic> {
        let namespace = source.profile.namespace;
        let groups = unrepresentable_groups(root, source, self.target);
        let mut pending = vec![(root, source.input_for(self.target), self.target.root)];
        while let Some((node, from, to)) = pending.pop() {
            let (from, to) = self.specialize(node, from, to);
            self.attributes(node, from, to);
            if node.tag_name().name() == "Cur" && to.child("^tgISOCur").is_some() {
                self.order_currency(node, source.profile.version);
            }
            if node.tag_name().name() == "MastAgrLbl"
                && (source.profile.version == "3.1") != (self.target.profile.version == "3.1")
            {
                self.agreement_label(node, source.profile.version);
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
                if (name == "LotGrp" && groups.contains(&child.id()))
                    || (name == "PriceModification"
                        && source.profile.version == "3.1"
                        && self.target.profile.version != "3.1"
                        && legacy::empty_modifier(child))
                {
                    self.omit(path(child), child.range());
                } else if let Some((name, new)) =
                    self.keep(node, child, old, to, source.profile.version)
                {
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
                    && matches!(self.target.profile.version, "3.1" | "3.2")
                    && scalar(child).is_some_and(|s| !s.trim().is_empty())
                {
                    self.catalogue_type(child)?;
                    retained.push(name);
                } else {
                    self.omit(path(child), child.range());
                }
            }
            self.complete_fields(node, source.profile.version, &mut retained);
            self.required(node, from, to, &retained);
        }
        Ok(())
    }
}
