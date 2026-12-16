//! Detached positions and categories, imported from XML or built for a profile.

use super::{Diagnostic, Node, container, error, escape, renumber, token};
use crate::{Award, Error, ItemData, Translated, translator::shapes::Shape};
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
        let xml = crate::translator::parse_bytes(bytes, None)?;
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
        let mut text = src.to_owned();
        let mut id = token(key.value());
        if let Some((new, part, index)) = identity {
            let mut changes = Vec::new();
            renumber(root, part, index, &mut changes)?;
            id = token(new);
            if id != token(key.value()) {
                changes.push((key.range_value(), escape(id).into_owned()));
            }
            changes.sort_by_key(|(r, _)| std::cmp::Reverse(r.start));
            for (range, value) in changes {
                if text.get(range.clone()).is_none() {
                    return Err(error(root, "edit.fragment", "invalid attribute range"));
                }
                text.replace_range(range, &value);
            }
        }
        Ok(Self {
            id: id.into(),
            name: tag.name().into(),
            namespace: tag.namespace().map(str::to_owned),
            parent,
            xml: text.into(),
        })
    }

    pub(super) fn for_target(
        &self,
        ns: &str,
        node: Node<'_, '_>,
        replace: bool,
    ) -> Result<(&str, &'static str), Diagnostic> {
        if self.namespace.as_deref().is_some_and(|uri| uri != ns) {
            return Err(error(
                node,
                "edit.fragment",
                "entry belongs to a different namespace",
            ));
        }
        if replace
            && (node.attribute("ID").map(token) != Some(&self.id)
                || node.tag_name().name() != self.name)
        {
            return Err(error(
                node,
                "edit.kind",
                "replacement must keep the ID and element kind",
            ));
        }
        Ok((&self.xml, self.parent))
    }
}

impl Translated<'_, Award> {
    // tgBoQBody permits either categories or an item list. The edition
    // supplies attribute restrictions and the sequence for each entry.
    fn start_entry(
        &self,
        id: &str,
        number: &str,
        index: Option<&str>,
        name: &str,
    ) -> Result<(Shape, String), Error> {
        let namespace = self.source.editable_namespace()?;
        let shape = self
            .source
            .content
            .edition
            .and_then(|e| e.root.at("Award/BoQ/BoQBody"))
            .and_then(|body| {
                if name == "Item" {
                    body.at("Itemlist/Item")
                } else {
                    body.child(name)
                }
            })
            .ok_or_else(|| self.entry_error("entry unavailable in this profile"))?;
        let mut xml = format!(r#"<{name} xmlns="{namespace}""#);
        for (attr, value) in [
            ("ID", Some(id)),
            ("RNoPart", Some(number)),
            ("RNoIndex", index),
        ] {
            if let Some(value) = value {
                if !shape
                    .child(&format!("@{attr}"))
                    .is_some_and(|ty| ty.accepts(value))
                {
                    return Err(self.entry_error(&format!("invalid {attr} for {name}")));
                }
                let _ = write!(xml, r#" {attr}="{}""#, escape(value));
            }
        }
        xml.push('>');
        Ok((shape, xml))
    }

    fn entry_error(&self, message: &str) -> Error {
        self.source
            .at(self.data.offset, "edit.entry", message.into())
            .into()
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
        let (shape, mut xml) = self.start_entry(id, number, index, "Item")?;
        // GAEB 3.1–3.4 §2.1.2, tgItem/Qty, tgDescription and tgOutlTxt.
        if shape.child("Qty").is_none()
            || shape
                .at("Description/OutlineText/OutlTxt/TextOutlTxt/span")
                .is_none()
        {
            return Err(
                self.entry_error("profile does not allow a quantity and a standalone short text")
            );
        }
        if !quantity.fits(11, 3)
            || crate::rules::digits::integer_digits(quantity)
                > crate::rules::digits::QUANTITY_DIGITS
        {
            return Err(self.entry_error("quantity exceeds GAEB §2.1.2 or tgDecimal_11_3"));
        }
        if !shape.child("QU").is_some_and(|ty| ty.accepts(unit)) {
            return Err(self.entry_error("unit is unavailable or too long for QU"));
        }
        for (tag, _) in shape.elements() {
            match tag {
                "Qty" => {
                    let _ = write!(xml, "<Qty>{quantity}</Qty>");
                }
                "QU" => {
                    let _ = write!(xml, "<QU>{}</QU>", escape(unit));
                }
                "Description" => {
                    xml.push_str("<Description><OutlineText><OutlTxt><TextOutlTxt><span>");
                    xml.push_str(&escape(short_text));
                    xml.push_str("</span></TextOutlTxt></OutlTxt></OutlineText></Description>");
                }
                _ => {}
            }
        }
        xml.push_str("</Item>");
        BillEntry::read(xml.as_bytes())
    }

    /// Create an empty category with its local OZ part and label.
    ///
    /// # Errors
    /// Rejects profiles requiring other inputs and invalid IDs or OZ parts.
    pub fn category(&self, id: &str, number: &str, label: &str) -> Result<BillEntry, Error> {
        let (shape, mut xml) = self.start_entry(id, number, None, "BoQCtgy")?;
        // tgBoQCtgy in X86/X87 requires the sum of the (initially empty) category.
        if shape.at("LblTx/span").is_none()
            || shape
                .required()
                .any(|k| !matches!(k, "@ID" | "@RNoPart" | "LblTx" | "Totals"))
        {
            return Err(self.entry_error("profile does not support an empty labelled category"));
        }
        let _ = write!(xml, "<LblTx><span>{}</span></LblTx>", escape(label));
        if shape.requires("Totals") {
            xml.push_str("<Totals><Total>0.00</Total></Totals>");
        }
        xml.push_str("</BoQCtgy>");
        BillEntry::read(xml.as_bytes())
    }
}
