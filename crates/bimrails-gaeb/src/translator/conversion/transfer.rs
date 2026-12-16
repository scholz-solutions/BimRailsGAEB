//! Reads a source document into the version-neutral `Exchange` tree for conversion.
//! Each record keeps its source node and declared shape, so invalid and unknown content survives.

use super::{
    CurrencyFormat, Diagnostic, Document, Node, Shape, Span, Translator, markup, required, scalar,
};
use crate::{
    Family,
    order::CustomerField,
    rules::ItemFacts,
    translator::{fields::child, shapes},
};
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Meaning {
    Common,
    Customer(CustomerField),
    LabelledCurrency,
    EmptyModifier,
    WholeSplit,
    PresetFreeQuantity,
    SubSpecification,
    UnusedGroup,
    Extension,
}

// Values are independent of the output profile. Spelling and source facets
// stay with the translator to preserve invalid and unrecognised content.
pub(super) struct Record<'a> {
    pub(super) name: &'a str,
    pub(super) meaning: Meaning,
    pub(super) value: Option<String>,
    pub(super) free_quantity: Option<usize>,
    pub(super) spelling: Node<'a, 'a>,
    pub(super) declared: Option<Shape>,
    pub(super) shape: Option<Shape>,
    pub(super) refinement: Option<(String, Range<usize>)>,
    children: Range<usize>,
}

impl<'a> Record<'a> {
    pub(super) fn output_name(&self, dialect: &Translator) -> &'a str {
        match self.meaning {
            Meaning::Customer(key) => dialect.order.tag(key),
            _ => self.name,
        }
    }

    fn read(node: Node<'a, 'a>, declared: Option<Shape>, meaning: Meaning) -> Self {
        let refinement = shapes::refinement(node).and_then(|name| {
            let key = format!("^{name}");
            let shape = declared?.child(&key)?;
            let range = node.attribute_node((shapes::XSI, "type"))?.range();
            Some((shape, (key, range)))
        });
        Self {
            spelling: node,
            name: node.tag_name().name(),
            meaning,
            declared,
            shape: refinement.as_ref().map(|(shape, _)| *shape).or(declared),
            refinement: refinement.map(|(_, detail)| detail),
            value: scalar(node),
            free_quantity: None,
            children: 0..0,
        }
    }
}

pub(super) struct Exchange<'a> {
    pub(super) document: &'a Document,
    pub(super) version: (Node<'a, 'a>, &'static str),
    pub(super) date: (Node<'a, 'a>, &'static str),
    pub(super) namespace: &'static str,
    members: Vec<Record<'a>>,
}

impl<'a> Exchange<'a> {
    pub(super) fn root(&self) -> Result<&Record<'a>, Diagnostic> {
        self.members
            .first()
            .ok_or_else(|| Diagnostic::unlocated("gaeb.missing", "missing root"))
    }
    pub(super) fn children(&self, record: &Record<'a>) -> &[Record<'a>] {
        self.members
            .get(record.children.clone())
            .unwrap_or_default()
    }
}

struct Facts<'a> {
    items: HashMap<Span, &'a ItemFacts>,
    unused: HashSet<Span>,
    profile: crate::Profile,
}

impl Translator {
    fn meaning(&self, facts: &Facts<'_>, parent: Node<'_, '_>, node: Node<'_, '_>) -> Meaning {
        let name = node.tag_name().name();
        if node.tag_name().namespace() != Some(facts.profile.namespace) {
            return Meaning::Extension;
        }
        if facts.profile.family == Family::Order {
            if let Some(key) = self.order.identify(name) {
                return Meaning::Customer(key);
            }
            if name == "Cur" && self.order.currency == CurrencyFormat::WithLabel {
                return Meaning::LabelledCurrency;
            }
            if name == "PriceModification"
                && self.order.untyped_factor
                && markup::empty_modifier(node)
            {
                return Meaning::EmptyModifier;
            }
        }
        let item = || facts.items.get(&Span(parent.range().start));
        match (parent.tag_name().name(), name) {
            ("Item", "QtySplit") if item().is_some_and(|f| f.has_whole_split()) => {
                Meaning::WholeSplit
            }
            ("Item", "Qty")
                if facts.profile.phase == "83"
                    && self.bill.quantity == super::FreeQuantity::Choice
                    && item().is_some_and(|f| f.free_quantity) =>
            {
                Meaning::PresetFreeQuantity
            }
            ("SubDescr", "QtySpec") if child(parent, "QtyTBD").is_some() => {
                Meaning::SubSpecification
            }
            ("BoQ", "LotGrp") if facts.unused.contains(&Span(node.range().start)) => {
                Meaning::UnusedGroup
            }
            _ => Meaning::Common,
        }
    }

    pub(super) fn exchange<'a>(
        &self,
        doc: &'a Document,
        root: Node<'a, 'a>,
    ) -> Result<Exchange<'a>, Diagnostic> {
        let source = doc
            .content
            .edition
            .ok_or_else(|| Diagnostic::unlocated("gaeb.unsupported", "unknown source edition"))?;
        let info = required(root, "GAEBInfo")?;
        let facts = Facts {
            profile: source.profile,
            items: doc
                .content
                .items()
                .filter(|item| item.facts.free_quantity || item.facts.has_whole_split())
                .map(|item| (Span(item.offset), &item.facts))
                .collect(),
            unused: doc
                .content
                .lots
                .iter()
                .filter(|g| self.bill.bid.empty_groups && g.can_omit())
                .map(|g| Span(g.offset))
                .collect(),
        };
        let mut members = vec![Record::read(root, Some(source.input), Meaning::Common)];
        // Breadth first keeps siblings contiguous, even in deeply nested bills.
        for index in 0.. {
            let Some(record) = members.get(index) else {
                break;
            };
            let Some(from) = record.shape else { continue };
            let parent = record.spelling;
            let start = members.len();
            for node in parent.children().filter(Node::is_element) {
                let meaning = self.meaning(&facts, parent, node);
                let declared = from
                    .child(node.tag_name().name())
                    .filter(|_| meaning != Meaning::Extension);
                members.push(Record::read(node, declared, meaning));
            }
            let end = members.len();
            if let Some(record) = members.get_mut(index) {
                record.children = start..end;
                // GAEB 3.1 tgSubDescr: QtyTBD=Yes implies a bidder-supplied QtySpec.
                if self.bill.quantity == super::FreeQuantity::Choice && record.name == "SubDescr" {
                    record.free_quantity = child(parent, "QtyTBD")
                        .filter(|n| scalar(*n).as_deref() == Some("Yes"))
                        .map(|n| n.range().start);
                }
            }
        }
        Ok(Exchange {
            document: doc,
            version: (required(info, "Version")?, source.profile.version.as_str()),
            date: (required(info, "VersDate")?, source.date),
            namespace: source.profile.namespace,
            members,
        })
    }
}
