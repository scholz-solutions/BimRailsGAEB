//! XML boundary for the X83 and X84 projections.
use super::{Node, error, item_facts, parse, scalar};
use crate::{
    BidRow, Diagnostic, Document, PositionNumber,
    award::{self, Award, Markup, Position},
};
use std::collections::HashSet;

fn child<'a>(parent: Node<'a, 'a>, name: &str) -> Option<Node<'a, 'a>> {
    let ns = parent.tag_name().namespace()?;
    parent.children().find(|n| n.has_tag_name((ns, name)))
}

fn text(parent: Node<'_, '_>, name: &str) -> Option<String> {
    child(parent, name).and_then(scalar)
}

fn required<'a>(parent: Node<'a, 'a>, name: &str) -> Result<Node<'a, 'a>, Diagnostic> {
    child(parent, name).ok_or_else(|| error(parent, "gaeb.missing", &format!("missing {name}")))
}

fn part(node: Node<'_, '_>) -> Result<String, Diagnostic> {
    node.attribute("RNoPart")
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| error(node, "gaeb.missing", "missing RNoPart"))
}

fn categories(node: Node<'_, '_>, ns: &str) -> Result<Vec<String>, Diagnostic> {
    let mut parts = node
        .ancestors()
        .filter(|n| n.has_tag_name((ns, "BoQCtgy")))
        .map(part)
        .collect::<Result<Vec<_>, _>>()?;
    parts.reverse();
    Ok(parts)
}

fn alternative(node: Node<'_, '_>, name: &str) -> bool {
    text(node, name).is_some_and(|s| {
        matches!(
            s.trim(),
            "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"
        )
    })
}

fn position(node: Node<'_, '_>, ns: &str) -> Result<Position, Diagnostic> {
    let number = PositionNumber {
        categories: categories(node, ns)?,
        item: part(node)?,
        index: node.attribute("RNoIndex").map(str::to_owned),
    };
    let mut complements = vec![];
    let mut comments = vec![];
    for element in node.descendants() {
        if element.has_tag_name((ns, "TextComplement"))
            && element.attribute("Kind") == Some("Bidder")
        {
            if let Some(label) = element.attribute("MarkLbl") {
                complements.push((label.to_owned(), element.range().start));
            }
        } else if element.has_tag_name((ns, "BidComm")) {
            comments.push(element.range().start);
        }
    }
    Ok(Position {
        number,
        facts: item_facts(node, ns),
        markup: if node.has_tag_name((ns, "MarkupItem")) {
            Some(match text(node, "MarkupType").as_deref() {
                Some("AllInCat") => Markup::All,
                Some("IdentAsMark") => Markup::Marked,
                _ => Markup::Other,
            })
        } else {
            None
        },
        marked: text(node, "MarkupIt").as_deref() == Some("Yes"),
        percentage: text(node, "Markup")
            .as_deref()
            .and_then(crate::Decimal::parse),
        unit_only: text(node, "Provis").as_deref() == Some("WithoutTotal")
            || alternative(node, "ALNSerNo")
            || node
                .ancestors()
                .any(|a| a.has_tag_name((ns, "BoQCtgy")) && alternative(a, "ALNBSerNo")),
        comments,
        complements,
        offset: node.range().start,
    })
}

fn project(doc: &Document, phase: &str) -> Result<Award, Diagnostic> {
    let xml = parse(doc.as_bytes())?;
    let root = xml.root_element();
    let profile = doc
        .profile()
        .filter(|p| p.phase == phase && p.family == "Award")
        .ok_or_else(|| error(root, "gaeb.phase", &format!("expected X{phase}")))?;
    let ns = profile.namespace;
    let project = required(root, "PrjInfo")?;
    let bill = required(required(root, "Award")?, "BoQ")?;
    let info = required(bill, "BoQInfo")?;
    let breakdown = info
        .children()
        .filter(|n| n.has_tag_name((ns, "BoQBkdn")))
        .map(|level| {
            level
                .children()
                .filter(|n| n.is_element() && n.tag_name().namespace() == Some(ns))
                .map(|n| {
                    (
                        n.tag_name().name().to_owned(),
                        scalar(n).unwrap_or_default(),
                    )
                })
                .collect()
        })
        .collect();
    let mut positions = Vec::new();
    let mut paths = Vec::new();
    let mut seen = HashSet::new();
    for node in bill.descendants() {
        if node.has_tag_name((ns, "BoQCtgy")) {
            paths.push(categories(node, ns)?);
        } else if (node.has_tag_name((ns, "Item")) || node.has_tag_name((ns, "MarkupItem")))
            && node
                .parent_element()
                .is_some_and(|n| n.has_tag_name((ns, "Itemlist")))
        {
            let item = position(node, ns)?;
            if phase == "83" && !seen.insert(item.number.clone()) {
                return Err(error(
                    node,
                    "gaeb.duplicate",
                    "ambiguous OZ in request (GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1)",
                ));
            }
            positions.push(item);
        }
    }
    Ok(Award {
        project: scalar(required(project, "NamePrj")?).unwrap_or_default(),
        label: text(project, "LblPrj"),
        bill: scalar(required(info, "Name")?).unwrap_or_default(),
        breakdown,
        categories: paths,
        positions,
        offset: info.range().start,
        comments_allowed: text(project, "BidCommPerm").as_deref() == Some("Yes"),
    })
}

fn issues(request: &Award, response: &Award, doc: &Document) -> Vec<Diagnostic> {
    let labels = doc
        .profile()
        .is_some_and(|p| matches!(p.version, "3.2" | "3.3" | "3.4"));
    award::check_bid(request, response, labels)
        .into_iter()
        .map(|issue| {
            let prefix = &doc.as_bytes()[..issue.offset];
            let line = prefix.split(|b| *b == b'\n').count();
            let column = prefix
                .rsplit(|b| *b == b'\n')
                .next()
                .and_then(|s| std::str::from_utf8(s).ok())
                .map_or(1, |s| s.chars().count() + 1);
            Diagnostic {
                code: issue.code,
                message: issue.message,
                line,
                column,
            }
        })
        .collect()
}

impl Document {
    /// Compare an X84 with this X83. Diagnostics refer to the response.
    /// Check schema validity and single-document rules separately.
    ///
    /// # Errors
    /// Returns an error for an incompatible profile or an ambiguous source bill.
    pub fn check_bid(&self, bid: &Self) -> Result<Vec<Diagnostic>, Diagnostic> {
        let request = project(self, "83")?;
        let response = project(bid, "84")?;
        Ok(issues(&request, &response, bid))
    }

    /// Compare item prices across X84 bids using this X83 as the basis.
    /// Columns follow input order. Category discounts and taxes are excluded.
    ///
    /// # Errors
    /// Returns the first mismatch or projection error. Use [`Self::check_bid`]
    /// to inspect all pair diagnostics before constructing the table.
    pub fn compare_bids(&self, bids: &[&Self]) -> Result<Vec<BidRow>, Diagnostic> {
        let request = project(self, "83")?;
        let mut responses = Vec::with_capacity(bids.len());
        for bid in bids {
            let response = project(bid, "84")?;
            if let Some(issue) = issues(&request, &response, bid).into_iter().next() {
                return Err(issue);
            }
            responses.push(response);
        }
        Ok(award::comparison(&request, &responses))
    }
}
