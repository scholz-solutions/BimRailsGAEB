//! Converts a document to another GAEB edition by editing its XML tree.
//! Content the target cannot express becomes a [`Loss`], and missing target
//! fields become open diagnostics.

use super::{
    Diagnostic, Document,
    fields::required,
    parse, scalar,
    shapes::{Edition, Shape},
    tree::{Place, Tree},
    version::{CurrencyFormat, FreeQuantity, Translator},
    written,
};
use crate::{Span, Version};
use roxmltree::Node;
use std::ops::Range;

/// Source bytes omitted or no longer distinguishable in the target edition.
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
    /// Irreversible changes in source order.
    pub losses: Vec<Loss>,
    /// Missing target fields or preserved incompatible content, located in the source.
    pub open: Vec<Diagnostic>,
}

impl Document {
    /// Change version, choosing the most recent release of the original phase.
    ///
    /// # Errors
    /// The input must be identifiable and the target must support this phase.
    pub fn convert(&self, version: Version) -> Result<Conversion, crate::Error> {
        self.change_edition(version, None).map_err(Into::into)
    }

    /// Select a specific target `VersDate`, e.g. for returning to an older release.
    ///
    /// # Errors
    /// The input must be identifiable and the release must support this phase.
    pub fn convert_release(
        &self,
        version: Version,
        release: &str,
    ) -> Result<Conversion, crate::Error> {
        self.change_edition(version, Some(release))
            .map_err(Into::into)
    }

    fn change_edition(
        &self,
        version: Version,
        release: Option<&str>,
    ) -> Result<Conversion, Diagnostic> {
        let profile = self.identified()?;
        let unavailable = || {
            Diagnostic::unlocated(
                "gaeb.unsupported",
                format!(
                    "X{} is unavailable in GAEB {version} ({})",
                    profile.phase.as_str(),
                    release.unwrap_or("latest")
                ),
            )
        };
        let target = version
            .edition(profile.phase.as_str(), release)
            .ok_or_else(unavailable)?;
        let xml = parse(self)?;
        let exchange = profile
            .version
            .translator()
            .exchange(self, xml.root_element())?;
        target
            .profile
            .version
            .translator()
            .write(&exchange, Tree::read(&xml), target)
    }
}

impl Document {
    /// A loss of the bytes in `range` of the UTF-8 text, located in the original input.
    pub(super) fn loss(&self, path: String, reason: String, range: Range<usize>) -> Loss {
        let offset = self.original_offset(range.start);
        let end = self.original_offset(range.end);
        Loss {
            path,
            reason,
            offset,
            original: self
                .as_bytes()
                .get(offset..end)
                .unwrap_or_default()
                .to_vec(),
        }
    }
}

impl Translator {
    fn write(
        &self,
        exchange: &Exchange<'_>,
        tree: Tree,
        target: Edition,
    ) -> Result<Conversion, Diagnostic> {
        let doc = exchange.document;
        let mut plan = Plan {
            doc,
            dialect: self,
            target,
            tree,
            losses: vec![],
            open: vec![],
        };
        plan.project(exchange)?;
        plan.identity(
            exchange.version.0,
            exchange.version.1,
            target.profile.version.as_str(),
        );
        plan.identity(exchange.date.0, exchange.date.1, target.date);
        plan.losses.sort_by_key(|loss| loss.offset);
        plan.open.sort_by_key(|d| (d.line, d.column));
        namespaces::translate(&mut plan.tree, exchange.namespace, target.profile.namespace);
        if doc.encoded.is_some() {
            for loss in &mut plan.losses {
                let end = doc.original_offset(loss.offset.saturating_add(loss.original.len()));
                loss.offset = doc.original_offset(loss.offset);
                loss.original = doc
                    .as_bytes()
                    .get(loss.offset..end)
                    .ok_or_else(|| Diagnostic::unlocated("xml.range", "invalid UTF-16 range"))?
                    .to_vec();
            }
        }
        Ok(Conversion {
            document: written(&plan.tree)?,
            losses: plan.losses,
            open: plan.open,
        })
    }
}

struct Plan<'a> {
    doc: &'a Document,
    dialect: &'a Translator,
    target: Edition,
    tree: Tree,
    losses: Vec<Loss>,
    open: Vec<Diagnostic>,
}

pub(super) fn path(node: Node<'_, '_>) -> String {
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
mod markup;
mod transfer;
use transfer::{Exchange, Meaning, Record};
mod namespaces;

impl Plan<'_> {
    fn omit(&mut self, node: Node<'_, '_>) {
        self.tree.detach(Tree::node(node));
        self.lost(path(node), node.range());
    }

    fn lost(&mut self, path: String, range: Range<usize>) {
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
            original: self.doc.xml_bytes().get(range).unwrap_or_default().to_vec(),
        });
    }

    // `range` covers the whole attribute specification in the source.
    fn remove_attribute(&mut self, node: Node<'_, '_>, name: &str, mut range: Range<usize>) {
        let data = self.doc.xml_bytes();
        let written = data
            .get(range.clone())
            .and_then(|raw| raw.split(|&b| b == b'=').next())
            .and_then(|raw| std::str::from_utf8(raw).ok())
            .unwrap_or_default()
            .trim_ascii();
        self.tree.remove_attribute(Tree::node(node), written);
        while let Some(prev) = range.start.checked_sub(1)
            && data.get(prev).is_some_and(u8::is_ascii_whitespace)
        {
            range.start = prev;
        }
        self.lost(format!("{}/{name}", path(node)), range);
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
            node.first_element_child()
                .map(|n| Place::Before(Tree::node(n)))
        } else {
            node.last_element_child()
                .map(|n| Place::After(Tree::node(n)))
        };
        if let Some(place) = boundary {
            let empty = self.tree.new_element(&markup::named_like(node, name));
            self.tree.attach(empty, place);
        }
    }

    fn required(&mut self, node: Node<'_, '_>, from: Shape, to: Shape, retained: &[&str]) {
        for name in to.missing(node, retained) {
            if name == "CompleteText|OutlineText"
                && !from.requires(name)
                && self.empty_description(node)
            {
                continue;
            }
            if node.tag_name().name() == "TextComplement"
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
                self.tree.set_attribute(Tree::node(node), "Type", "Unknown");
            } else {
                self.open.push(self.doc.at(
                    node.range().start,
                    "gaeb.required",
                    format!("missing {}/{name}", path(node)),
                ));
            }
        }
    }

    fn keep(
        &mut self,
        node: Node<'_, '_>,
        field: &Record<'_>,
        old: Shape,
        to: Shape,
    ) -> Option<Shape> {
        let child = field.spelling;
        let name = field.name;
        let target = if let Meaning::Customer(key) = field.meaning {
            let alias = self.dialect.order.tag(key);
            let shape = to.child(alias)?;
            if alias != name {
                self.order_alias(child, alias);
            }
            return Some(shape);
        } else {
            to.child(name)?
        };
        if name == "Description"
            && self.target.profile.phase == "84"
            && !to.requires(name)
            && markup::outline_only(child, old, target)
        {
            return None;
        }
        if name == "QtySplit"
            && target.requires("CtlgAssign")
            && !old.requires("CtlgAssign")
            && field.meaning == Meaning::WholeSplit
            && markup::plain_split(child)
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
            return Some(target);
        }
        // 3.1 §2.8.2.8 forbids a preset quantity in X83 for free
        // quantities. The X83 tgItem choice enforces it from 3.2.
        match field.meaning {
            Meaning::PresetFreeQuantity if self.dialect.bill.quantity == FreeQuantity::Separate => {
                return None;
            }
            Meaning::SubSpecification if self.dialect.bill.quantity == FreeQuantity::Choice => {
                return None;
            }
            Meaning::EmptyModifier if !self.dialect.order.untyped_factor => return None,
            Meaning::UnusedGroup if !self.dialect.bill.bid.empty_groups => return None,
            _ => {}
        }
        (!target.incompatible(old, || field.value.clone())).then_some(target)
    }

    // tgCtlgType: 3.3/3.4 accept user-defined types; 3.1/3.2 only
    // enumerate fixed categories, including "miscellaneous".
    fn catalogue_type(&mut self, node: Node<'_, '_>) {
        let content = node.first_child().map_or_default(|f| f.range().start)
            ..node.last_child().map_or_default(|l| l.range().end);
        self.tree.set_text(Tree::node(node), "miscellaneous");
        self.losses.push(Loss {
            path: path(node),
            reason: "tgCtlgType does not list this category, classified as miscellaneous".into(),
            offset: content.start,
            original: self
                .doc
                .xml_bytes()
                .get(content)
                .unwrap_or_default()
                .to_vec(),
        });
    }

    fn specialize(&mut self, record: &Record<'_>, mut to: Shape) -> Shape {
        if let Some((key, range)) = &record.refinement {
            if let Some(new) = to.child(key) {
                to = new;
            } else {
                self.remove_attribute(record.spelling, "@xsi:type", range.clone());
            }
        }
        to
    }

    fn project(&mut self, exchange: &Exchange<'_>) -> Result<(), Diagnostic> {
        let mut pending = vec![(exchange.root()?, self.target.root)];
        while let Some((record, to)) = pending.pop() {
            let node = record.spelling;
            let Some(from) = record.shape else { continue };
            let to = self.specialize(record, to);
            self.attributes(node, from, to);
            if let Some(limit) = to.max_length()
                && record
                    .value
                    .as_ref()
                    .is_some_and(|s| s.chars().count() > limit)
            {
                self.length(node.range().start, &path(node), limit);
            }
            if record.meaning == Meaning::LabelledCurrency && to.child("^tgISOCur").is_some() {
                self.order_currency(node);
            }
            if record.name == "MastAgrLbl"
                && from.child("span").is_some() != to.child("span").is_some()
            {
                self.agreement_label(node, to);
                continue;
            }
            let mut retained = Vec::new();
            for field in exchange.children(record) {
                let child = field.spelling;
                let name = field.name;
                let old = field.declared;
                if field.meaning == Meaning::Extension
                    || (old.is_none()
                        && to.child(name).is_none()
                        && exchange.namespace != self.target.profile.namespace)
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
                if let Some(new) = self.keep(node, field, old, to) {
                    pending.push((field, new));
                    retained.push(field.output_name(self.dialect));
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
                    && field.value.as_ref().is_some_and(|s| !s.trim().is_empty())
                {
                    self.catalogue_type(child);
                    retained.push(name);
                } else {
                    self.omit(child);
                }
            }
            self.free_quantity(record.free_quantity, node, &mut retained);
            self.required(node, from, to, &retained);
        }
        Ok(())
    }
}
