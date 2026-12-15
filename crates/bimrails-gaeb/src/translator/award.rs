//! XML boundary for the X83 and X84 projections.
use super::{Node, error, observe, scalar};
use crate::{
    BidRow, Diagnostic, Document, PositionNumber,
    award::{self, Award, Layout, Markup, Position},
    rules::numbering::{CategoryNumbers, Level, Mask, Part, Sequence},
};
use std::collections::HashSet;

pub(super) fn child<'a>(parent: Node<'a, 'a>, name: &str) -> Option<Node<'a, 'a>> {
    let ns = parent.tag_name().namespace()?;
    parent.children().find(|n| n.has_tag_name((ns, name)))
}

pub(super) fn text(parent: Node<'_, '_>, name: &str) -> Option<String> {
    child(parent, name).and_then(scalar)
}

fn required<'a>(parent: Node<'a, 'a>, name: &str) -> Result<Node<'a, 'a>, Diagnostic> {
    child(parent, name).ok_or_else(|| error(parent, "gaeb.missing", &format!("missing {name}")))
}

fn level(node: Node<'_, '_>) -> Option<Level> {
    Some(Level {
        part: match text(node, "Type")?.as_str() {
            "Lot" => Part::Lot,
            "BoQLevel" => Part::Category,
            "Item" => Part::Item,
            "Index" => Part::Index,
            _ => return None,
        },
        width: text(node, "Length")?.trim().parse().ok()?,
        numeric: text(node, "Num").as_deref() == Some("Yes"),
        right_aligned: text(node, "Alignment").as_deref() == Some("right"),
    })
}

// tgRNoPart and tgRNoIndex derive from xs:token. The source stays untouched.
fn token(s: &str) -> &str {
    s.trim_matches([' ', '\n', '\r', '\t'])
}

fn numbers(bill: Node<'_, '_>, ns: &str, mask: &mut Mask) {
    let mut pending = vec![(bill, 0, bill.range().start)];
    let mut groups = CategoryNumbers::default();
    let mut path = Vec::new();
    let mut sequence = Sequence::new(&mask.levels);
    while let Some((parent, depth, scope)) = pending.pop() {
        if depth != 0 {
            let level = &mask.levels[depth - 1];
            let number = parent.attribute("RNoPart").map(token);
            path.truncate(depth - 1);
            path.push(number.unwrap_or_default());
            if let Some(number) = number {
                mask.categories
                    .push(groups.observe(scope, level, parent.range().start, number));
            }
        }
        let Some(body) = child(parent, "BoQBody") else {
            continue;
        };
        if let Some(sequence) = sequence.as_mut()
            && let Some(list) = child(body, "Itemlist")
        {
            for node in list
                .children()
                .filter(|n| n.has_tag_name((ns, "Item")) || n.has_tag_name((ns, "MarkupItem")))
            {
                if let Some(number) = node.attribute("RNoPart") {
                    mask.positions.push(sequence.observe(
                        node.range().start,
                        &path,
                        token(number),
                        node.attribute("RNoIndex").map(token),
                    ));
                }
            }
        }
        if mask
            .levels
            .get(depth)
            .is_some_and(|l| matches!(l.part, Part::Lot | Part::Category))
        {
            pending.extend(
                body.children()
                    .rev()
                    .filter(|n| n.has_tag_name((ns, "BoQCtgy")))
                    .map(|n| (n, depth + 1, body.range().start)),
            );
        }
    }
}

pub(super) fn masks(root: Node<'_, '_>, ns: &str) -> Vec<Mask> {
    root.children()
        .filter(|n| n.has_tag_name((ns, "Award")))
        .flat_map(|award| award.children().filter(|n| n.has_tag_name((ns, "BoQ"))))
        .filter_map(|bill| {
            let info = child(bill, "BoQInfo")?;
            let levels = info
                .children()
                .filter(|n| n.has_tag_name((ns, "BoQBkdn")))
                .map(level)
                .collect::<Option<Vec<_>>>()?;
            if levels.is_empty() {
                return None;
            }
            let mut mask = Mask {
                offset: info.range().start,
                categories: Vec::new(),
                positions: Vec::new(),
                levels,
            };
            numbers(bill, ns, &mut mask);
            Some(mask)
        })
        .collect()
}

fn part(node: Node<'_, '_>) -> Result<String, Diagnostic> {
    node.attribute("RNoPart")
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| error(node, "gaeb.missing", "missing RNoPart"))
}

pub(super) fn categories(node: Node<'_, '_>, ns: &str) -> Result<Vec<String>, Diagnostic> {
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

pub(super) fn position_number(node: Node<'_, '_>, ns: &str) -> Result<PositionNumber, Diagnostic> {
    Ok(PositionNumber {
        categories: categories(node, ns)?,
        item: part(node)?,
        index: node.attribute("RNoIndex").map(str::to_owned),
    })
}

fn position(node: Node<'_, '_>, ns: &str) -> Result<Position, Diagnostic> {
    let number = position_number(node, ns)?;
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
        item: observe(node, ns),
        required_components: [false; 6],
        references: if node.has_tag_name((ns, "MarkupItem")) {
            totals::references(node, ns)?
        } else {
            Vec::new()
        },
        markup: if node.has_tag_name((ns, "MarkupItem")) {
            Some(match text(node, "MarkupType").as_deref() {
                Some("AllInCat") => Markup::All,
                Some("IdentAsMark") => Markup::Marked,
                Some("ListInSubQty") => Markup::Listed,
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
    })
}

// GAEB 3.1 §2.8.2.1 allows gaps. NoUPComps counts labels, not the highest index.
pub(super) fn component_labels(info: Node<'_, '_>) -> [bool; 6] {
    [
        "LblUPComp1",
        "LblUPComp2",
        "LblUPComp3",
        "LblUPComp4",
        "LblUPComp5",
        "LblUPComp6",
    ]
    .map(|label| child(info, label).is_some())
}

pub(super) fn project(root: Node<'_, '_>, profile: crate::Profile) -> Result<Award, Diagnostic> {
    let phase = profile.phase;
    let ns = profile.namespace;
    let project = child(root, "PrjInfo");
    let award = required(root, "Award")?;
    let details = child(award, "AwardInfo");
    let key = details.and_then(|info| child(info, "BoQID"));
    let bill = required(award, "BoQ")?;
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
    let mut paths = Vec::new();
    let mut nodes = Vec::new();
    for node in bill.descendants() {
        if node.has_tag_name((ns, "BoQCtgy")) {
            paths.push(categories(node, ns)?);
        } else if (node.has_tag_name((ns, "Item")) || node.has_tag_name((ns, "MarkupItem")))
            && node
                .parent_element()
                .is_some_and(|n| n.has_tag_name((ns, "Itemlist")))
        {
            nodes.push(node);
        }
    }
    let mut positions = nodes
        .iter()
        .map(|&node| position(node, ns))
        .collect::<Result<Vec<_>, _>>()?;
    if phase == "83" {
        let mut seen = HashSet::with_capacity(positions.len());
        let labels = component_labels(info);
        for (node, item) in nodes.into_iter().zip(&mut positions) {
            if text(node, "UPBkdn").as_deref() == Some("Yes") {
                item.required_components = labels;
            }
            if !seen.insert(&item.number) {
                return Err(error(
                    node,
                    "gaeb.duplicate",
                    "ambiguous OZ in request (GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1)",
                ));
            }
        }
    }
    Ok(Award {
        project: project.and_then(|p| text(p, "NamePrj")),
        key: key.and_then(scalar),
        key_offset: key.or(details).unwrap_or(award).range().start,
        label: project.and_then(|p| text(p, "LblPrj")),
        bill: scalar(required(info, "Name")?).unwrap_or_default(),
        breakdown,
        categories: paths,
        layout: Layout::from_positions(&positions, phase == "83"),
        positions,
        offset: info.range().start,
        comments_allowed: project.and_then(|p| text(p, "BidCommPerm")).as_deref() == Some("Yes"),
    })
}

fn issues(request: &Award, response: &Award, doc: &Document) -> Vec<Diagnostic> {
    award::check_bid(request, response)
        .into_iter()
        .map(|issue| doc.at(issue.offset, issue.code, issue.message))
        .collect()
}

impl Document {
    pub(super) fn bid_model(&self, phase: &str) -> Result<&Award, Diagnostic> {
        if self.profile().is_some_and(|p| p.phase == phase)
            && let Some(result) = &self.content.bid
        {
            return result.as_ref().map_err(Clone::clone);
        }
        Err(self.at(0, "gaeb.phase", format!("expected X{phase}")))
    }

    /// Compare an X84 with this X83. Diagnostics refer to the response.
    /// Check schema validity and single-document rules separately.
    ///
    /// # Errors
    /// Returns an error for an incompatible profile or an ambiguous source bill.
    pub fn check_bid(&self, bid: &Self) -> Result<Vec<Diagnostic>, Diagnostic> {
        let request = self.bid_model("83")?;
        let response = bid.bid_model("84")?;
        Ok(issues(request, response, bid))
    }

    /// Compare item prices across X84 bids using this X83 as the basis.
    /// Columns follow input order. Category discounts and taxes are excluded.
    ///
    /// # Errors
    /// Returns the first mismatch or projection error. Use [`Self::check_bid`]
    /// to inspect all pair diagnostics before constructing the table.
    pub fn compare_bids(&self, bids: &[&Self]) -> Result<Vec<BidRow>, Diagnostic> {
        let request = self.bid_model("83")?;
        let mut responses = Vec::with_capacity(bids.len());
        for bid in bids {
            let response = bid.bid_model("84")?;
            if let Some(issue) = issues(request, response, bid).into_iter().next() {
                return Err(issue);
            }
            responses.push(response);
        }
        Ok(award::comparison(request, &responses))
    }
}

mod totals;

fn priced_bill(doc: &Document) -> Result<crate::reconcile::Bill, Diagnostic> {
    let profile = doc.identified()?;
    let ns = profile.namespace;
    let xml = super::parse(doc.as_bytes())?;
    let family = required(xml.root_element(), profile.family)?;
    let info = match profile.family {
        "Award" => "AwardInfo",
        "ElementalCosting" => "ECInfo",
        _ => {
            return Err(error(
                family,
                "bill.family",
                "expected Award or ElementalCosting",
            ));
        }
    };
    // GAEB 3.2 §4.6.17, 3.3–3.4 §4.6.18. PrjInfo/Cur is only informational.
    let currency = child(family, info).and_then(|i| text(i, "Cur"));
    let mut bills = family.children().filter(|n| n.has_tag_name((ns, "BoQ")));
    let bill = bills
        .next()
        .ok_or_else(|| error(family, "bill.missing", "expected a BoQ"))?;
    if let Some(extra) = bills.next() {
        return Err(error(extra, "bill.ambiguous", "expected a single BoQ"));
    }
    let mut items = vec![];
    for node in super::items(bill, ns) {
        let number = position_number(node, ns)?;
        let total = crate::pricing::item_total(&super::item_facts(node, ns));
        items.push((number, total, node.range().start));
    }
    Ok(crate::reconcile::Bill { currency, items })
}

impl Document {
    /// Match bill items by full OZ. Unmatched right-hand rows follow the left bill.
    ///
    /// # Errors
    /// Requires one bill per document, unique OZ and no conflicting currencies.
    pub fn reconcile_items(&self, other: &Self) -> Result<Vec<crate::Reconciliation>, Diagnostic> {
        use crate::reconcile::Fault;
        priced_bill(self)?
            .reconcile(priced_bill(other)?)
            .map_err(|issue| match issue {
                Fault::DuplicateLeft(at) => {
                    self.at(at, "bill.duplicate", "duplicate OZ in first bill".into())
                }
                Fault::DuplicateRight(at) => {
                    other.at(at, "bill.duplicate", "duplicate OZ in second bill".into())
                }
                Fault::Currency => other.at(0, "bill.currency", "different currencies".into()),
            })
    }
}
