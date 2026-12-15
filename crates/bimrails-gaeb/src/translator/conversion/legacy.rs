use super::super::fields::child;
use super::{Edit, Node, Plan, Shape, path, scalar};

fn source<'a>(node: Node<'_, 'a>) -> &'a str {
    &node.document().input_text()[node.range()]
}

fn prefix<'a>(node: Node<'_, 'a>) -> &'a str {
    let name = source(node)
        .trim_start_matches('<')
        .split([' ', '\n', '\r', '\t', '/', '>'])
        .next()
        .unwrap_or_default();
    name.strip_suffix(node.tag_name().name())
        .unwrap_or_default()
}

// 3.1 Order tgPriceModification permits an empty Multiplicator.
// From 3.2 the optional block must carry a numeric modification.
pub(super) fn empty_modifier(node: Node<'_, '_>) -> bool {
    let Some(factor) = node.first_element_child() else {
        return false;
    };
    let ns = node.tag_name().namespace().unwrap_or_default();
    factor.has_tag_name((ns, "Multiplicator"))
        && !source(node).contains("xmlns")
        && node.attributes().len() == 0
        && factor.attributes().len() == 0
        && node.children().all(|n| n == factor || blank(n))
        && factor.children().all(blank)
}

// GAEB 3.1 §5.1, general tgDescription. X84 from 3.2 allows only
// CompleteText. Removing just OutlineText leaves an invalid empty Description.
pub(super) fn outline_only(node: Node<'_, '_>, from: Shape, to: Shape) -> bool {
    let ns = node.tag_name().namespace();
    node.attributes().len() == 0
        && child(node, "OutlineText").is_some()
        && to.required().any(|name| name == "CompleteText")
        && node.children().all(|n| {
            let tag = n.tag_name();
            blank(n)
                || (n.is_element()
                    && tag.namespace() == ns
                    && from.child(tag.name()).is_some()
                    && to.child(tag.name()).is_none())
        })
}

// Item rule 6 (3.3 §11.2.3, 3.4 §12.2.3): a single split covers the
// position. In 3.1/3.2 tgQtySplit cannot express an unassigned share.
pub(super) fn whole_quantity(item: Node<'_, '_>, split: Node<'_, '_>) -> bool {
    let Some(qty) = child(split, "Qty") else {
        return false;
    };
    let ns = item.tag_name().namespace().unwrap_or_default();
    if item.tag_name().name() != "Item"
        || split.attributes().len() != 0
        || qty.attributes().len() != 0
        || source(split).contains("xmlns")
        || !split.children().all(|n| n == qty || blank(n))
        || !qty.children().all(|n| n.is_text())
        || item
            .children()
            .any(|n| n != split && n.has_tag_name((ns, "QtySplit")))
    {
        return false;
    }
    let decimal = |node| scalar(node).and_then(|s| crate::Decimal::parse(&s));
    match (child(item, "Qty").and_then(decimal), decimal(qty)) {
        (Some(total), Some(part)) => total.value() == part.value(),
        _ => false,
    }
}

fn blank(node: Node<'_, '_>) -> bool {
    node.is_text() && node.text().is_some_and(|s| s.trim().is_empty())
}

impl Plan<'_> {
    // Order tgISOCur, 3.2 Lib change log 2013-04-26: mixed text was
    // introduced alongside @ISO. Only the attribute identifies an ISO code.
    pub(super) fn order_currency(&mut self, node: Node<'_, '_>, version: &str) {
        if version == "3.1" || self.target.profile.version != "3.1" {
            return;
        }
        let Some(value) = scalar(node) else {
            return;
        };
        if !value.is_empty() && node.attribute("ISO") != Some(value.as_str()) {
            self.open.push(self.doc.at(
                node.range().start,
                "gaeb.currency",
                format!(
                    "{} text has no matching ISO attribute in GAEB 3.1",
                    path(node)
                ),
            ));
            return;
        }
        let Some(end) = source(node).rfind("</") else {
            return;
        };
        // A text node can merge adjacent CDATA sections. Even an empty
        // CDATA section violates the 3.1 empty content model.
        for text in node.children().filter(Node::is_text) {
            let next = text
                .next_sibling()
                .map_or(node.range().start + end, |n| n.range().start);
            self.omit(path(node), text.range().start..next);
        }
    }

    // The 3.1 Order XSD spells these fields differently in tgOrder,
    // tgOrderItem and tgRefItems. Only replace the local names of the tags.
    pub(super) fn order_alias(
        &mut self,
        node: Node<'_, '_>,
        to: Shape,
    ) -> Option<(&'static str, Shape)> {
        if self.target.profile.family != "Order" {
            return None;
        }
        let name = node.tag_name().name();
        let alias = match name {
            "CostumerInfo" => "CustomerInfo",
            "CustomerInfo" => "CostumerInfo",
            "CustumerArtNo" => "CustomerArtNo",
            "CustomerArtNo" => "CustumerArtNo",
            "Costumer" => "Customer",
            "Customer" => "Costumer",
            "CostumerSubNo" => "CustomerSubNo",
            "CustomerSubNo" => "CostumerSubNo",
            _ => return None,
        };
        let target = to.child(alias)?;
        let offset = node.range().start + prefix(node).len();
        let mut rename = |start| {
            self.edits.push(Edit {
                range: start..start + name.len(),
                value: alias,
            });
        };
        rename(offset + 1);
        if !source(node).ends_with("/>")
            && let Some(i) = source(node).rfind("</")
        {
            rename(offset + i + 2);
        }
        Some((alias, target))
    }

    // tgAddress in 3.2+ requires Street and City around PCode; tgBank
    // in 3.1–3.3 requires both domestic fields even for an IBAN-only account.
    // All four are normalized strings with no minimum length.
    pub(super) fn complete_fields(
        &mut self,
        node: Node<'_, '_>,
        version: &str,
        kept: &mut Vec<&str>,
    ) {
        match (node.tag_name().name(), version, self.target.profile.version) {
            // Order tgPrjInfo/NamePrj is tgNormalizedString8 in 3.1, 60 from 3.2.
            ("NamePrj", _, "3.1")
                if self.target.profile.family == "Order"
                    && scalar(node).is_some_and(|s| s.chars().count() > 8) =>
            {
                self.open.push(self.doc.at(
                    node.range().start,
                    "gaeb.length",
                    format!("{} exceeds the GAEB 3.1 limit of 8 characters", path(node)),
                ));
            }
            ("Address", "3.1", "3.2" | "3.3" | "3.4") => {
                let Some(code) = child(node, "PCode") else {
                    return;
                };
                for (name, at) in [("Street", code.range().start), ("City", code.range().end)] {
                    if !kept.contains(&name) {
                        self.fragments
                            .push((at..at, format!("<{}{name}/>", prefix(node))));
                        kept.push(name);
                    }
                }
            }
            // Order tgSupplierInfo from 3.2 requires both identifiers,
            // each a normalized string without a minimum length.
            ("SupplierInfo", "3.1", "3.2" | "3.3" | "3.4")
                if self.target.profile.family == "Order"
                    && !kept.contains(&"TaxNo")
                    && !kept.contains(&"RegNo") =>
            {
                if let Some(address) = child(node, "Address") {
                    let at = address.range().end;
                    let p = prefix(node);
                    self.fragments
                        .push((at..at, format!("<{p}TaxNo/><{p}RegNo/>")));
                    kept.extend(["TaxNo", "RegNo"]);
                }
            }
            ("Bank", "3.4", "3.1" | "3.2" | "3.3")
                if !kept.contains(&"BRNo") && !kept.contains(&"AcctNo") =>
            {
                if let Some(label) = child(node, "LblBank") {
                    let at = label.range().end;
                    let p = prefix(node);
                    self.fragments
                        .push((at..at, format!("<{p}BRNo/><{p}AcctNo/>")));
                    kept.extend(["BRNo", "AcctNo"]);
                }
            }
            // 3.1 tgSubDescr chooses QtySpec or QtyTBD. In 3.2+ the
            // bidder must supply the free quantity (QtySpec = Yes).
            ("SubDescr", "3.1", "3.2" | "3.3" | "3.4")
                if kept.contains(&"QtyTBD") && !kept.contains(&"QtySpec") =>
            {
                if let Some(qty) =
                    child(node, "QtyTBD").filter(|&n| scalar(n).as_deref() == Some("Yes"))
                {
                    let at = qty.range().start;
                    let p = prefix(node);
                    self.fragments
                        .push((at..at, format!("<{p}QtySpec>Yes</{p}QtySpec>")));
                    kept.push("QtySpec");
                }
            }
            _ => {}
        }
    }

    // 3.1 tgDescription requires a text choice. AllTxt selects
    // tgCompleteText, whose DetailTxt accepts empty tgBoQText.
    pub(super) fn empty_description(&mut self, node: Node<'_, '_>) -> bool {
        let ns = node.tag_name().namespace().unwrap_or_default();
        if self.target.profile.version != "3.1"
            || node.tag_name().name() != "Description"
            || !node
                .children()
                .all(|n| n.is_comment() || n.is_pi() || blank(n))
            || node
                .ancestors()
                .find(|n| n.has_tag_name((ns, "BoQ")))
                .and_then(|n| n.children().find(|n| n.has_tag_name((ns, "BoQInfo"))))
                .and_then(|n| n.children().find(|n| n.has_tag_name((ns, "OutlCompl"))))
                .and_then(scalar)
                .as_deref()
                != Some("AllTxt")
        {
            return false;
        }
        let p = prefix(node);
        let mut contents = format!("<{p}CompleteText><{p}DetailTxt/></{p}CompleteText>");
        let range = node.range();
        let replacement = if source(node).ends_with("/>") {
            contents = format!(">{contents}</{p}Description>");
            range.end - 2..range.end
        } else if let Some(i) = source(node).rfind("</") {
            let at = range.start + i;
            at..at
        } else {
            return false;
        };
        self.fragments.push((replacement, contents));
        true
    }

    // 3.1 tgMastAgrInfo/MastAgrLbl is a scalar of at most 60 characters.
    // From 3.2 tgMLText permits a plain span but no direct text.
    pub(super) fn agreement_label(&mut self, node: Node<'_, '_>, version: &str) {
        let Some(first) = node.first_child() else {
            return;
        };
        let p = prefix(node);
        if version == "3.1"
            && node.first_element_child().is_none()
            && let Some(i) = source(node).rfind("</")
        {
            let start = first.range().start;
            let end = node.range().start + i;
            self.fragments.push((start..start, format!("<{p}span>")));
            self.fragments.push((end..end, format!("</{p}span>")));
        } else if self.target.profile.version == "3.1"
            && let Some(span) = node.first_element_child()
        {
            let ns = node.tag_name().namespace().unwrap_or_default();
            let open = format!("<{p}span>");
            let close = format!("</{p}span>");
            if node.children().count() == 1
                && span.has_tag_name((ns, "span"))
                && source(span).starts_with(&open)
                && source(span).ends_with(&close)
                && scalar(span).is_some_and(|s| s.chars().count() <= 60)
            {
                let r = span.range();
                self.edits.push(Edit {
                    range: r.start..r.start + open.len(),
                    value: "",
                });
                self.edits.push(Edit {
                    range: r.end - close.len()..r.end,
                    value: "",
                });
            } else {
                self.open.push(self.doc.at(
                    node.range().start,
                    "gaeb.required",
                    "MastAgrLbl requires plain text of at most 60 characters".into(),
                ));
            }
        }
    }
}
