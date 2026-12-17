//! Detached positions and categories, imported from XML or built for a profile.

use super::{Diagnostic, Node, container, error, token};
use crate::{
    Error, ItemData, Translated,
    central::Award,
    generated::central as c,
    model::{Lost, To},
};
use std::{fmt::Write, sync::Arc};

/// A detached GAEB category or position. The target profile is checked on insertion.
#[derive(Clone, Debug)]
pub struct BillEntry {
    id: String,
    name: String,
    namespace: Option<String>,
    parent: &'static str,
    xml: Arc<str>,
}

/// Why an entry does not fit where an edit puts it.
pub(super) struct Mismatch {
    pub(super) code: &'static str,
    pub(super) message: &'static str,
}

impl BillEntry {
    /// Import one UTF-8 entry, including extension fields.
    ///
    /// # Errors
    /// Requires a single position or category with an ID.
    pub fn read(bytes: &[u8]) -> Result<Self, crate::Error> {
        Self::parse(bytes, None).map_err(Into::into)
    }

    pub(super) fn parse(
        bytes: &[u8],
        identity: Option<(&str, &str, Option<&str>)>,
    ) -> Result<Self, Diagnostic> {
        let text = crate::xml::decode(bytes)?;
        let xml = crate::translator::parse_text(&text)?;
        let root = xml.root_element();
        let tag = root.tag_name();
        let src = xml.input_text();
        let parent = container(tag.name())
            .filter(|_| src.trim() == crate::translator::raw(root))
            .ok_or_else(|| {
                error(
                    root,
                    "edit.fragment",
                    "expected one GAEB position or category",
                )
            })?;
        let key = root
            .attribute_node("ID")
            .ok_or_else(|| error(root, "edit.id", "missing ID"))?;
        let mut text = src.trim().to_owned();
        let mut id = token(key.value());
        if let Some((new, part, index)) = identity {
            id = token(new);
            text = reidentify(root, id, part, index)?;
        }
        Ok(Self {
            id: id.into(),
            name: tag.name().into(),
            namespace: tag.namespace().map(str::to_owned),
            parent,
            xml: text.into(),
        })
    }

    /// The entry's XML and the element that holds it, if it can take the
    /// place of the element `name` with `id` or join the elements of `ns`.
    pub(super) fn for_target(
        &self,
        ns: &str,
        name: &str,
        id: Option<&str>,
        replace: bool,
    ) -> Result<(&str, &'static str), Mismatch> {
        if self.namespace.as_deref().is_some_and(|uri| uri != ns) {
            return Err(Mismatch {
                code: "edit.fragment",
                message: "entry belongs to a different namespace",
            });
        }
        if replace && (id != Some(self.id.as_str()) || name != self.name) {
            return Err(Mismatch {
                code: "edit.kind",
                message: "replacement must keep the ID and element kind",
            });
        }
        Ok((&self.xml, self.parent))
    }
}

// The start tag of an element as written: up to the first `>` outside quotes.
fn start_tag(text: &str) -> &str {
    let mut quote = None;
    for (i, c) in text.char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if c == q => quote = None,
            (None, '>') => return text.get(..i).unwrap_or(text),
            _ => {}
        }
    }
    text
}

/// The element's XML with the namespace declarations it inherits
/// (Namespaces in XML §6).
pub(super) fn fragment(node: Node<'_, '_>) -> String {
    let text = node
        .document()
        .input_text()
        .get(node.range())
        .unwrap_or_default();
    let tag = start_tag(text);
    let name_end = tag
        .find(|c: char| c.is_whitespace() || c == '/')
        .unwrap_or(tag.len());
    let mut declarations = String::new();
    for ns in node.namespaces() {
        let attribute = ns
            .name()
            .map_or_else(|| "xmlns".to_owned(), |p| format!("xmlns:{p}"));
        if ns.name() == Some("xml") || tag.contains(&format!("{attribute}=")) {
            continue;
        }
        let mut value = String::new();
        crate::xml::escape_attribute(&mut value, ns.uri());
        let _ = write!(declarations, r#" {attribute}="{value}""#);
    }
    let (name, rest) = text.split_at_checked(name_end).unwrap_or((text, ""));
    format!("{name}{declarations}{rest}")
}

// The element with a new ID and local OZ; the final index is kept, replaced
// or removed.
fn reidentify(
    root: Node<'_, '_>,
    id: &str,
    part: &str,
    index: Option<&str>,
) -> Result<String, Diagnostic> {
    let text = root.document().input_text();
    let part_attr = root
        .attributes()
        .find(|a| a.name() == "RNoPart" && a.namespace().is_none())
        .ok_or_else(|| error(root, "edit.oz", "missing RNoPart"))?;
    let quoted = |value: &str| {
        let mut out = String::new();
        crate::xml::escape_attribute(&mut out, value);
        out
    };
    // Replacements by byte range, applied from the end.
    let mut changes: Vec<(std::ops::Range<usize>, String)> = Vec::new();
    for attribute in root.attributes().filter(|a| a.namespace().is_none()) {
        match attribute.name() {
            "ID" if token(attribute.value()) != id => {
                changes.push((attribute.range_value(), quoted(id)));
            }
            "RNoPart" => changes.push((attribute.range_value(), quoted(part))),
            "RNoIndex" => {
                if let Some(index) = index {
                    changes.push((attribute.range_value(), quoted(index)));
                } else {
                    // The attribute and the space before it.
                    let range = attribute.range();
                    let before = text.get(..range.start).unwrap_or_default();
                    changes.push((before.trim_end().len()..range.end, String::new()));
                }
            }
            _ => {}
        }
    }
    let indexed = root
        .attributes()
        .any(|a| a.name() == "RNoIndex" && a.namespace().is_none());
    if let Some(index) = index
        && !indexed
    {
        let end = part_attr.range().end;
        changes.push((end..end, format!(r#" RNoIndex="{}""#, quoted(index))));
    }
    changes.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    let mut out = fragment(root);
    // The declarations `fragment` adds follow the name, before every attribute.
    let added = out.len().saturating_sub(root.range().len());
    let shift = |at: usize| at.saturating_sub(root.range().start).saturating_add(added);
    for (range, value) in changes {
        out.replace_range(shift(range.start)..shift(range.end), &value);
    }
    Ok(out)
}

impl Translated<'_, Award> {
    // BoQInfo, where an entry the bill cannot take is reported.
    fn bill_info(&self) -> crate::At {
        let info = self.data.boq.as_deref().and_then(|b| b.boq_info.as_deref());
        crate::At::of(info.map_or(self.data.at, |i| i.at))
    }

    fn entry_error(&self, message: &str) -> Error {
        self.source
            .at(self.bill_info(), "edit.entry", message.into())
            .into()
    }

    // The entry written with the bill's XSD: its XML, and what the XSD could
    // not hold, rejected and requires below it.
    fn write_entry(&self, part: super::Part) -> Result<(String, [Vec<Lost>; 3]), Error> {
        self.source.editable_namespace()?;
        let xsd = self
            .source
            .xsd
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no XSD for this document"))?;
        let mut body = c::BoQBody::default();
        let (name, below) = match part {
            super::Part::Category(group) => {
                body.items.push(c::BoQBodyMember::BoQCtgy(group));
                ("BoQCtgy", "/GAEB/Award/BoQ/BoQBody/BoQCtgy")
            }
            super::Part::Row(row) => {
                let name = row.name();
                body.itemlist = Some(Box::new(c::Itemlist {
                    items: vec![row],
                    ..c::Itemlist::default()
                }));
                (name, "/GAEB/Award/BoQ/BoQBody/Itemlist/")
            }
            super::Part::Framework(_) => {
                return Err(self.entry_error("entry unavailable in this profile"));
            }
        };
        let root = c::Root::GAEB(c::GAEB {
            award: Some(Box::new(c::Award {
                boq: Some(Box::new(c::BoQ {
                    boq_body: Some(Box::new(body)),
                    ..c::BoQ::default()
                })),
                ..c::Award::default()
            })),
            ..c::GAEB::default()
        });
        let mut to = To::new(xsd);
        let mut w = crate::xml::Writer::new(xsd.namespace(), None);
        xsd.write(&root, &mut to, &mut w);
        let text = w.finish();
        let xml = crate::translator::parse_text(&text)?;
        let node = xml
            .descendants()
            .find(|n| n.has_tag_name((xsd.namespace(), name)))
            .ok_or_else(|| self.entry_error("entry unavailable in this profile"))?;
        let own = |list: Vec<Lost>| -> Vec<Lost> {
            list.into_iter()
                .filter(|l| l.path.starts_with(below))
                .collect()
        };
        Ok((
            fragment(node),
            [own(to.lost), own(to.invalid), own(to.missing)],
        ))
    }

    // GAEB 3.1–3.4 tgRNoPart, tgRNoIndex and xs:ID: what the XSD rejects in
    // the identity of a new entry.
    fn identity_error(&self, name: &str, invalid: &[Lost]) -> Option<Error> {
        ["ID", "RNoPart", "RNoIndex"].into_iter().find_map(|attr| {
            invalid
                .iter()
                .any(|l| l.path.ends_with(&format!("/@{attr}")))
                .then(|| self.entry_error(&format!("invalid {attr} for {name}")))
        })
    }

    /// Create an ordinary position with a short description for this profile.
    ///
    /// # Errors
    /// Rejects unsupported fields, invalid identifiers, quantities or units.
    pub fn item(&self, data: ItemData<'_>) -> Result<BillEntry, Error> {
        let ItemData {
            id,
            number,
            index,
            quantity,
            unit,
            short_text,
        } = data;
        if !quantity.fits(11, 3)
            || crate::rules::digits::integer_digits(quantity)
                > crate::rules::digits::QUANTITY_DIGITS
        {
            return Err(self.entry_error("quantity exceeds GAEB §2.1.2 or tgDecimal_11_3"));
        }
        // GAEB 3.1–3.4 §2.1.2, tgItem/Qty, tgDescription and tgOutlTxt.
        let text = c::MLText {
            items: vec![c::MLTextMember::Span(Box::new(c::Span {
                value: Some(short_text.to_owned()),
                ..c::Span::default()
            }))],
            ..c::MLText::default()
        };
        let item = c::Item {
            id: Some(id.to_owned()),
            r_no_part: Some(number.to_owned()),
            r_no_index: index.map(str::to_owned),
            qty: Some(quantity.clone()),
            qu: Some(unit.to_owned()),
            description: Some(Box::new(c::Description {
                outline_text: Some(Box::new(c::OutlineText {
                    outl_txt: Some(Box::new(c::OutlTxt {
                        items: vec![c::OutlTxtMember::TextOutlTxt(Box::new(text))],
                        ..c::OutlTxt::default()
                    })),
                    ..c::OutlineText::default()
                })),
                ..c::Description::default()
            })),
            ..c::Item::default()
        };
        let (xml, [lost, invalid, _]) =
            self.write_entry(super::Part::Row(c::ItemlistMember::Item(Box::new(item))))?;
        if let Some(error) = self.identity_error("Item", &invalid) {
            return Err(error);
        }
        let at = |name: &str| {
            let field = format!("/{name}");
            move |l: &Lost| l.path.contains(&field)
        };
        if lost.iter().any(at("Qty")) || lost.iter().any(at("Description")) {
            return Err(
                self.entry_error("profile does not allow a quantity and a standalone short text")
            );
        }
        if lost.iter().chain(&invalid).any(at("QU")) {
            return Err(self.entry_error("unit is unavailable or too long for QU"));
        }
        if !lost.is_empty() {
            return Err(self.entry_error("entry unavailable in this profile"));
        }
        BillEntry::read(xml.as_bytes())
    }

    /// Create an empty category with its local OZ part and label.
    ///
    /// # Errors
    /// Rejects profiles requiring other inputs and invalid IDs or OZ parts.
    pub fn category(&self, id: &str, number: &str, label: &str) -> Result<BillEntry, Error> {
        let group = |totals: bool| c::BoQCtgy {
            id: Some(id.to_owned()),
            r_no_part: Some(number.to_owned()),
            lbl_tx: Some(Box::new(c::MLText {
                items: vec![c::MLTextMember::Span(Box::new(c::Span {
                    value: Some(label.to_owned()),
                    ..c::Span::default()
                }))],
                ..c::MLText::default()
            })),
            // tgBoQCtgy in X86/X87 requires the sum of the (initially empty) category.
            totals: totals.then(|| {
                Box::new(c::Totals {
                    total: crate::Decimal::parse("0.00"),
                    ..c::Totals::default()
                })
            }),
            ..c::BoQCtgy::default()
        };
        let (mut xml, [mut lost, mut invalid, mut missing]) =
            self.write_entry(super::Part::Category(Box::new(group(false))))?;
        if missing.iter().any(|m| m.path.ends_with("/Totals")) {
            (xml, [lost, invalid, missing]) =
                self.write_entry(super::Part::Category(Box::new(group(true))))?;
        }
        if let Some(error) = self.identity_error("BoQCtgy", &invalid) {
            return Err(error);
        }
        if !lost.is_empty() || !missing.is_empty() {
            return Err(self.entry_error("profile does not support an empty labelled category"));
        }
        BillEntry::read(xml.as_bytes())
    }
}
