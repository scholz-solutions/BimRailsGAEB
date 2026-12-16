//! Reads invitation, bid and contract bills into records for the X86 award check.
//! The comparison itself lives in `crate::award::acceptance`.

use super::{categories, child, position_number, required, totals::adjustment};
use crate::{
    Diagnostic, Document, Profile,
    award::Term,
    award::acceptance::{self, Addition, Entry, Fields, Record},
    translator::{Node, parse, scalar},
};

fn content(node: Node<'_, '_>) -> Term {
    if let Some(text) = scalar(node) {
        let name = node.tag_name().name();
        if name == "SubDNo"
            && let Ok(n) = text.trim().parse::<u8>()
        {
            return Term::Text(n.to_string());
        }
        return super::term(name, text);
    }
    Term::Text(
        node.descendants()
            .filter(Node::is_text)
            .filter(|n| !n.ancestors().any(bidder))
            .filter_map(|n| n.text())
            .filter(|s| !s.trim().is_empty())
            .collect(),
    )
}

fn bidder(node: Node<'_, '_>) -> bool {
    node.tag_name().name() == "TextComplement" && node.attribute("Kind") == Some("Bidder")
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

fn body(node: Node<'_, '_>) -> String {
    node.descendants()
        .filter(Node::is_text)
        .filter_map(|s| s.text())
        .filter(|s| !s.trim().is_empty())
        .collect()
}

fn addition(gap: Node<'_, '_>) -> Addition {
    let value = |tag| child(gap, tag).map_or_default(body);
    Addition {
        surrounding: [value("ComplCaption"), value("ComplTail")],
        // GAEB 2008-001, PerfNo 1003: Empty in X84 and X86 has different placeholder text.
        answer: (!gap.has_attribute("Empty")).then(|| {
            [
                value("ComplBody"),
                value("ComplBodyDec"),
                value("ComplBodyInt"),
            ]
        }),
    }
}

fn detail(node: Node<'_, '_>) -> Fields {
    let mut result = fields(node);
    let Some(desc) = child(node, "Description") else {
        return result;
    };
    for gap in desc
        .descendants()
        .filter(|n| bidder(*n) && n.tag_name().namespace() == node.tag_name().namespace())
    {
        let Some(raw) = gap.attribute("MarkLbl") else {
            continue;
        };
        let (negative, digits) = crate::rules::text::label(raw);
        let sign = if negative { "-" } else { "" };
        result.gaps.insert(
            format!("{sign}{digits}"),
            (gap.range().start, addition(gap)),
        );
    }
    result
}

fn item(node: Node<'_, '_>) -> Result<Fields, Diagnostic> {
    let mut result = detail(node);
    let ns = node.tag_name().namespace().unwrap_or_default();
    result.omitted = node.ancestors().any(|a| {
        a.has_tag_name((ns, "BoQCtgy"))
            && (super::alternative(a, "ALNBSerNo")
                || super::text(a, "NotApplBoQ").as_deref() == Some("Yes"))
    });
    for part in node.children().filter(|n| n.has_tag_name((ns, "SubDescr"))) {
        result.parts.push(Entry {
            key: super::sub_number(part)?,
            fields: detail(part),
        });
    }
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
        (result.offset, Term::Text(node.tag_name().name().to_owned())),
    );
    Ok(result)
}

fn record(root: Node<'_, '_>, profile: Profile) -> Result<Record, Diagnostic> {
    let ns = profile.namespace;
    let award = required(root, "Award")?;
    let bill = required(award, "BoQ")?;
    let info = required(bill, "BoQInfo")?;
    let mut record = Record {
        header: header(root, award, info),
        contractor: party(award, "CTR"),
        owner: party(award, "OWN"),
        items: vec![],
        passages: vec![],
        additions: std::collections::HashMap::new(),
        groups: vec![],
        adjustments: vec![],
    };
    for node in bill
        .descendants()
        .filter(|n| n.tag_name().namespace() == Some(ns))
    {
        match node.tag_name().name() {
            "Remark" | "PerfDescr"
                if node
                    .parent_element()
                    .is_some_and(|p| matches!(p.tag_name().name(), "BoQBody" | "Itemlist")) =>
            {
                if profile.phase == "86"
                    && let Some(part) = super::passage(
                        node,
                        profile,
                        record.items.len(),
                        record.groups.len().saturating_sub(1),
                    )?
                {
                    record.passages.push(part);
                }
                for gap in node.descendants().filter(|n| {
                    n.has_tag_name((ns, "TextComplement")) && n.attribute("Kind") == Some("Bidder")
                }) {
                    record.additions.insert(gap.range().start, addition(gap));
                }
            }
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
                    fields: item(node)?,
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
    record(xml.root_element(), profile)
}

impl crate::Translated<'_, crate::Award> {
    /// Compare an X86 with this X83 and the selected X84 or full X85.
    /// Bid violations refer to the bid. Award violations refer to the X86.
    ///
    /// # Errors
    /// Requires identifiable phases of the same version and unambiguous OZs.
    pub fn check_award(
        &self,
        bid: &Document,
        contract: &Document,
    ) -> Result<Vec<Diagnostic>, crate::Error> {
        let source = self.source.identified()?;
        let quote = bid.identified()?;
        let target = contract.identified()?;
        if source.phase != "83"
            || !matches!(quote.phase.as_str(), "84" | "85")
            || target.phase != "86"
        {
            return Err(Diagnostic::unlocated(
                "gaeb.phase",
                "expected invitation, offer and contract",
            )
            .into());
        }
        if source.version != quote.version || source.version != target.version {
            return Err(Diagnostic::unlocated(
                "award.version",
                "invitation, offer and contract must have the same version",
            )
            .into());
        }
        let errors = self.source.check_selected(bid)?;
        if !errors.is_empty() {
            return Ok(errors);
        }
        let basis = self.source.contract_terms(bid)?;
        let findings = acceptance::check(
            crate::Translated::<crate::Award>::try_from(basis.as_ref())?.data,
            bid.bid_model(quote.phase.as_str())?,
            &ordered(&basis)?,
            &ordered(bid)?,
            &ordered(contract)?,
        );
        Ok(Document::with_header(
            contract.report(findings),
            contract,
            &[self.source, bid],
        ))
    }
}
