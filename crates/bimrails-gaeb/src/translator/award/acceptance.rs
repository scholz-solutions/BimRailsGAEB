use super::{categories, child, position_number, project, required, totals::adjustment};
use crate::{
    Decimal, Diagnostic, Document,
    award::{
        Award,
        acceptance::{self, Entry, Fields, Record},
    },
    profiles::decimal_name,
    translator::{Node, parse, scalar},
};

fn content(node: Node<'_, '_>) -> String {
    if let Some(text) = scalar(node) {
        let amount = decimal_name(node.tag_name().name()).and_then(|_| Decimal::parse(&text));
        return amount.map_or(text, |v| v.value().normalized().to_plain_string());
    }
    node.descendants()
        .filter(Node::is_text)
        .filter(|n| !n.ancestors().any(bidder_body))
        .filter_map(|n| n.text())
        .filter(|s| !s.trim().is_empty())
        .collect()
}

fn bidder_body(node: Node<'_, '_>) -> bool {
    matches!(
        node.tag_name().name(),
        "ComplBody" | "ComplBodyDec" | "ComplBodyInt"
    ) && node.parent_element().and_then(|p| p.attribute("Kind")) == Some("Bidder")
}

fn fields(node: Node<'_, '_>) -> Fields {
    let mut result = Fields {
        offset: node.range().start,
        ..Fields::default()
    };
    for n in node
        .children()
        .filter(|n| n.is_element() && n.tag_name().namespace() == node.tag_name().namespace())
    {
        if matches!(n.tag_name().name(), "BoQBody" | "Totals" | "SubDescr") {
            continue;
        }
        let key = n.tag_name().name().to_owned();
        result.terms.insert(key, (n.range().start, content(n)));
    }
    result
}

fn party(award: Node<'_, '_>, key: &str) -> Fields {
    child(award, key)
        .and_then(|n| child(n, "Address"))
        .map_or_else(
            || Fields {
                offset: award.range().start,
                ..Fields::default()
            },
            fields,
        )
}

fn header(root: Node<'_, '_>, award: Node<'_, '_>, info: Node<'_, '_>) -> Fields {
    let mut result = Fields {
        offset: info.range().start,
        ..Fields::default()
    };
    for (parent, keys) in [
        (child(root, "PrjInfo"), "NamePrj PrjID LblPrj"),
        (child(award, "AwardInfo"), "Cur"),
        (Some(info), "Name LblBoQ"),
    ] {
        for name in keys.split_ascii_whitespace() {
            if let Some(n) = parent.and_then(|p| child(p, name)) {
                result
                    .terms
                    .insert(name.to_owned(), (n.range().start, content(n)));
            }
        }
    }
    for (i, node) in info
        .children()
        .filter(|n| n.tag_name().name() == "BoQBkdn")
        .enumerate()
    {
        for (key, value) in fields(node).terms {
            result.terms.insert(format!("BoQBkdn/{i}/{key}"), value);
        }
    }
    result
}

fn item(node: Node<'_, '_>) -> Fields {
    let mut result = fields(node);
    let ns = node.tag_name().namespace().unwrap_or_default();
    result.omitted = node.ancestors().any(|a| {
        a.has_tag_name((ns, "BoQCtgy"))
            && (super::alternative(a, "ALNBSerNo")
                || super::text(a, "NotApplBoQ").as_deref() == Some("Yes"))
    });
    result.parts = node
        .children()
        .filter(|n| n.has_tag_name((ns, "SubDescr")))
        .map(fields)
        .collect();
    for (i, part) in node
        .children()
        .filter(|n| n.has_tag_name((ns, "QtySplit")))
        .enumerate()
    {
        if let Some(q) = child(part, "Qty") {
            result
                .terms
                .insert(format!("QtySplit/{i}"), (q.range().start, content(q)));
        }
    }
    result.terms.insert(
        "kind".into(),
        (result.offset, node.tag_name().name().to_owned()),
    );
    for gap in node.descendants().filter(|n| {
        n.tag_name().name() == "TextComplement" && n.attribute("Kind") == Some("Bidder")
    }) {
        let Some(label) = gap.attribute("MarkLbl") else {
            continue;
        };
        let body = gap
            .children()
            .find(|&n| bidder_body(n))
            .map_or_default(|n| {
                n.descendants()
                    .filter(Node::is_text)
                    .filter_map(|s| s.text())
                    .filter(|s| !s.trim().is_empty())
                    .collect()
            });
        result
            .terms
            .insert(format!("Complement/{label}"), (gap.range().start, body));
    }
    result
}

fn record(root: Node<'_, '_>, ns: &str) -> Result<Record, Diagnostic> {
    let award = required(root, "Award")?;
    let bill = required(award, "BoQ")?;
    let info = required(bill, "BoQInfo")?;
    let mut record = Record {
        header: header(root, award, info),
        contractor: party(award, "CTR"),
        owner: party(award, "OWN"),
        items: vec![],
        groups: vec![],
        adjustments: vec![],
    };
    for node in bill
        .descendants()
        .filter(|n| n.tag_name().namespace() == Some(ns))
    {
        match node.tag_name().name() {
            "BoQInfo" | "BoQCtgy" => {
                let mut values = fields(node);
                let totals = child(node, "Totals");
                if let Some(t) = totals {
                    values.terms.extend(fields(t).terms);
                }
                record.groups.push(Entry {
                    key: categories(node, ns)?,
                    fields: values,
                });
                record
                    .adjustments
                    .push(totals.map(adjustment).transpose()?.flatten());
            }
            "Item" | "MarkupItem"
                if node
                    .parent_element()
                    .is_some_and(|p| p.has_tag_name((ns, "Itemlist"))) =>
            {
                record.items.push(Entry {
                    key: position_number(node, ns)?,
                    fields: item(node),
                });
            }
            _ => {}
        }
    }
    Ok(record)
}

fn ordered(doc: &Document) -> Result<Record, Diagnostic> {
    let profile = doc.identified()?;
    let xml = parse(doc)?;
    record(xml.root_element(), profile.namespace)
}

impl Document {
    /// Compare an X86 with this X83 and the selected X84 or full X85.
    /// Bid violations refer to the bid. Award violations refer to the X86.
    ///
    /// # Errors
    /// Requires identifiable phases of the same version and unambiguous OZs.
    pub fn check_award(&self, bid: &Self, contract: &Self) -> Result<Vec<Diagnostic>, Diagnostic> {
        let source = self.identified()?;
        let quote = bid.identified()?;
        let target = contract.identified()?;
        if source.phase != "83" || !matches!(quote.phase, "84" | "85") || target.phase != "86" {
            return Err(contract.at(
                0,
                "gaeb.phase",
                "expected invitation, offer and contract".into(),
            ));
        }
        if source.version != quote.version || source.version != target.version {
            return Err(contract.at(
                0,
                "award.version",
                "invitation, offer and contract must have the same version".into(),
            ));
        }
        let errors = self.check_selected(bid)?;
        if !errors.is_empty() {
            return Ok(errors);
        }
        let basis = self.contract_terms(bid)?;
        let source = basis.identified()?;
        let xml = parse(&basis)?;
        let root = xml.root_element();
        let mut terms: Award = project(root, source)?;
        let findings = acceptance::check(
            &mut terms,
            bid.bid_model(quote.phase)?,
            &record(root, source.namespace)?,
            &ordered(bid)?,
            &ordered(contract)?,
        );
        Ok(findings
            .into_iter()
            .map(|e| contract.at(e.offset, e.code, e.message))
            .collect())
    }
}
