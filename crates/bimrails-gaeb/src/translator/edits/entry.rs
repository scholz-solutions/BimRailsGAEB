//! Detached positions and categories, imported from XML or built for a profile.

use super::{Diagnostic, Node, container, error, token};
use crate::xml::{Writer, Xml};
use crate::{
    Error, ItemData, Translated,
    central::Award,
    generated::central as c,
    model::{Lost, To},
};
use std::sync::Arc;

/// A detached GAEB category or position. The target profile is checked on insertion.
#[derive(Clone, Debug)]
pub struct BillEntry {
    id: String,
    name: String,
    namespace: Option<String>,
    parent: &'static str,
    xml: Arc<Xml>,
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
        let mut tree = Xml::of(root);
        let mut id = token(key.value());
        if let Some((new, part, index)) = identity {
            id = token(new);
            reidentify(&mut tree, root, id, part, index)?;
        }
        Ok(Self {
            id: id.into(),
            name: tag.name().into(),
            namespace: tag.namespace().map(str::to_owned),
            parent,
            xml: Arc::new(tree),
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
    ) -> Result<(&Xml, &'static str), Mismatch> {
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

/// The element as Canonical XML 2.0, with the namespace declarations it needs.
pub(super) fn written(node: Node<'_, '_>) -> String {
    let mut w = Writer::new("", None);
    w.xml(&Xml::of(node));
    w.finish()
}

// The element with a new ID and local OZ; the final index is kept, replaced
// or removed.
fn reidentify(
    tree: &mut Xml,
    root: Node<'_, '_>,
    id: &str,
    part: &str,
    index: Option<&str>,
) -> Result<(), Diagnostic> {
    let plain =
        |name: &crate::xml::Name, local: &str| name.namespace.is_none() && name.local == local;
    if !tree
        .attributes
        .iter()
        .any(|(name, _)| plain(name, "RNoPart"))
    {
        return Err(error(root, "edit.oz", "missing RNoPart"));
    }
    tree.attributes
        .retain(|(name, _)| index.is_some() || !plain(name, "RNoIndex"));
    let mut indexed = false;
    for (name, value) in &mut tree.attributes {
        if plain(name, "ID") && token(value) != id {
            id.clone_into(value);
        } else if plain(name, "RNoPart") {
            part.clone_into(value);
        } else if let Some(index) = index.filter(|_| plain(name, "RNoIndex")) {
            index.clone_into(value);
            indexed = true;
        }
    }
    if let Some(index) = index.filter(|_| !indexed) {
        tree.attributes.push((
            crate::xml::Name {
                namespace: None,
                prefix: None,
                local: "RNoIndex".to_owned(),
            },
            index.to_owned(),
        ));
    }
    Ok(())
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
        let mut root = c::Root::GAEB(c::GAEB {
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
        xsd.write(&mut root, &mut to, &mut w);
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
            written(node),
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
