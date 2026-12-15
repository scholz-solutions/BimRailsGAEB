//! XML boundary for the X83 and X84 projections.
mod acceptance;
pub(super) mod confirmation;
use super::{Node, error, observe, scalar};
use crate::{
    BidRow, Diagnostic, Document, PositionNumber,
    award::{
        self, Award, Layout, Markup, Position, SubItem,
        complements::{Anchor, Description, Passage},
        time::Kind,
    },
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

pub(super) fn required<'a>(parent: Node<'a, 'a>, name: &str) -> Result<Node<'a, 'a>, Diagnostic> {
    child(parent, name).ok_or_else(|| error(parent, "gaeb.missing", &format!("missing {name}")))
}

pub(super) fn has_lots(bill: Node<'_, '_>) -> bool {
    child(bill, "BoQInfo")
        .and_then(|n| child(n, "BoQBkdn"))
        .and_then(|level| text(level, "Type"))
        .as_deref()
        == Some("Lot")
}

pub(super) fn level(node: Node<'_, '_>) -> Option<Level> {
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

// tgRNoPart, tgRNoIndex and xs:ID derive from xs:token and exclude internal whitespace.
// XSD 1.0 Part 2 §§3.3.8, 4.3.6. The source stays untouched.
pub(super) fn token(s: &str) -> &str {
    s.trim_matches([' ', '\n', '\r', '\t'])
}

// X83Z–X86ZE tgMastAgrItems, GAEB 3.2–3.4 §§4.2.1, 5.2–5.3.
// The wrapper does not add a hierarchy level or start a new OZ sequence.
pub(super) fn framework_item(name: &str) -> Option<Kind> {
    match name {
        "MaterialItem" => Some(Kind::Material),
        "HourItem" => Some(Kind::Hour),
        "MarkupItemCTR" => Some(Kind::Markup),
        "MarkupItemOWN" => Some(Kind::OwnerMarkup),
        _ => None,
    }
}

fn numbered<'a>(list: Node<'a, 'a>, ns: &'a str) -> impl Iterator<Item = Node<'a, 'a>> {
    list.children().flat_map(move |node| {
        let item = node.has_tag_name((ns, "Item")) || node.has_tag_name((ns, "MarkupItem"));
        let extra = node.has_tag_name((ns, "MastAgrItems")).then(|| {
            node.children().filter(move |n| {
                n.tag_name().namespace() == Some(ns)
                    && framework_item(n.tag_name().name()).is_some()
            })
        });
        item.then_some(node)
            .into_iter()
            .chain(extra.into_iter().flatten())
    })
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
            for node in numbered(list, ns) {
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
        .map(token)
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

pub(super) fn alternative(node: Node<'_, '_>, name: &str) -> bool {
    // GAEB 3.1 §2.7.5.2, 3.2–3.4 §4.5.2 and tgAccepted.
    match text(node, "Accepted").as_deref() {
        Some("AltAccept") => return false,
        Some("BasReject") => return true,
        _ => {}
    }
    text(node, name).is_some_and(|s| {
        matches!(
            s.trim(),
            "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"
        )
    })
}

// GAEB 3.1 §2.7.5.2, 3.2–3.4 §4.5.2 and tgBoQCtgy/NotApplBoQ.
pub(super) fn unselected(node: Node<'_, '_>) -> bool {
    node.ancestors().any(|a| {
        a.has_tag_name((node.tag_name().namespace().unwrap_or_default(), "BoQCtgy"))
            && (alternative(a, "ALNBSerNo") || text(a, "NotApplBoQ").as_deref() == Some("Yes"))
    })
}

pub(super) fn position_number(node: Node<'_, '_>, ns: &str) -> Result<PositionNumber, Diagnostic> {
    Ok(PositionNumber {
        categories: categories(node, ns)?,
        item: part(node)?,
        index: node.attribute("RNoIndex").map(token).map(str::to_owned),
    })
}

pub(super) fn markup(node: Node<'_, '_>) -> Markup {
    match text(node, "MarkupType").as_deref() {
        Some("AllInCat") => Markup::All,
        Some("IdentAsMark") => Markup::Marked,
        Some("ListInSubQty") => Markup::Listed,
        _ => Markup::Other,
    }
}

pub(super) fn omitted_item_ids(group: Node<'_, '_>) -> impl Iterator<Item = String> {
    let ns = group.tag_name().namespace().unwrap_or_default();
    group
        .descendants()
        .filter(move |n| n.has_tag_name((ns, "Item")))
        .filter_map(|n| n.attribute("ID").map(str::to_owned))
}

fn indicators(node: Node<'_, '_>, ns: &str) -> Vec<award::sustainability::Entry> {
    let Some(group) = child(node, "Sustainability") else {
        return Vec::new();
    };
    group
        .children()
        .filter(|n| n.has_tag_name((ns, "Indicator")))
        .map(|n| award::sustainability::Entry {
            at: n.range().start,
            key: n.attribute("Key").unwrap_or_default().into(),
            unit: n.attribute("UoM").map(str::to_owned),
            factor: n.attribute("ConversionFactor").map(str::to_owned),
            stages: n
                .children()
                .filter(|s| s.has_tag_name((ns, "Stage")))
                .map(|s| {
                    (
                        s.attribute("Key").unwrap_or_default().into(),
                        s.range().start,
                    )
                })
                .collect(),
        })
        .collect()
}

fn sub_number(part: Node<'_, '_>) -> Result<u8, Diagnostic> {
    let n = required(part, "SubDNo")?;
    scalar(n)
        .and_then(|v| v.trim().parse().ok())
        .filter(|n| (1..=99).contains(n))
        .ok_or_else(|| error(n, "gaeb.number", "invalid tgSubDNo"))
}

fn subitems(
    node: Node<'_, '_>,
    profile: crate::Profile,
    labels: [bool; 6],
) -> Result<Vec<SubItem>, Diagnostic> {
    let ns = profile.namespace;
    let mut parts = Vec::new();
    let mut seen = HashSet::new();
    for part in node.children().filter(|n| n.has_tag_name((ns, "SubDescr"))) {
        let number = sub_number(part)?;
        if profile.phase == "83" && !seen.insert(number) {
            return Err(error(
                part,
                "gaeb.duplicate",
                "ambiguous SubDNo within one item (GAEB 3.1 §2.7.4.2, 3.2–3.4 §4.4.2)",
            ));
        }
        let mut facts = super::item_facts(part, ns);
        let breakdown = text(part, "UPBkdn").as_deref() == Some("Yes");
        // X84 tgSubDescr: UPComp fields are only possible with UP.
        let price_required = text(part, "UPSpec").map_or(breakdown, |v| v == "Yes");
        parts.push(SubItem {
            offset: part.range().start,
            number,
            unit: facts.lump_sum.unit.take(),
            facts,
            price_required,
            required_components: if price_required && breakdown {
                labels
            } else {
                [false; 6]
            },
            allowed_components: labels,
        });
    }
    Ok(parts)
}

fn projected_position(
    node: Node<'_, '_>,
    profile: crate::Profile,
    labels: [bool; 6],
) -> Result<Position, Diagnostic> {
    let mut item = position(node, profile.namespace)?;
    if item.item.facts.content.lead.parts && matches!(profile.phase, "83" | "84" | "85") {
        item.subitems = subitems(node, profile, labels)?;
    }
    if profile.version == "3.4" {
        item.indicators = indicators(node, profile.namespace);
    }
    Ok(item)
}

fn description(node: Node<'_, '_>, ns: &str) -> Description {
    let labels = node
        .descendants()
        .filter(|n| n.has_tag_name((ns, "TextComplement")) && n.attribute("Kind") == Some("Bidder"))
        .filter_map(|n| Some((n.attribute("MarkLbl")?.to_owned(), n.range().start)))
        .collect();
    Description {
        id: node.attribute("ID").map(str::to_owned),
        offset: node.range().start,
        labels,
    }
}

// GAEB 3.1 §2.7.4 and 3.2–3.4 §§4.4.3, 4.4.5: PerfNo identifies a
// performance across the bill. A remark precedes its scope without an OZ.
fn passage(
    node: Node<'_, '_>,
    profile: crate::Profile,
    items: usize,
    groups: usize,
) -> Result<Option<Passage>, Diagnostic> {
    let ns = profile.namespace;
    let descriptions: Vec<_> = node
        .children()
        .filter(|n| n.has_tag_name((ns, "Description")))
        .map(|n| description(n, ns))
        .filter(|d| profile.phase == "84" || d.id.is_some() || !d.labels.is_empty())
        .collect();
    if profile.phase == "83" && descriptions.is_empty() {
        return Ok(None);
    }
    let remark = node.has_tag_name((ns, "Remark"));
    let anchor = if remark {
        let itemlist = node
            .parent_element()
            .is_some_and(|p| p.has_tag_name((ns, "Itemlist")));
        Anchor::Remark {
            categories: categories(node, ns)?,
            itemlist,
            before: if itemlist { items } else { groups },
        }
    } else {
        let number = required(node, "PerfNo")?;
        Anchor::Performance(
            scalar(number)
                .and_then(|v| v.trim().parse().ok())
                .ok_or_else(|| error(number, "gaeb.number", "invalid tgPerfNo"))?,
        )
    };
    Ok(Some(Passage {
        id: node.attribute("ID").map_or_default(token).into(),
        offset: node.range().start,
        anchor,
        descriptions,
        // DA84 (2009-12) drops Remark. X84 schemas and GAEB 2008-001 also allow its answer.
        optional: remark && profile.version == "3.1",
    }))
}

fn position(node: Node<'_, '_>, ns: &str) -> Result<Position, Diagnostic> {
    let number = position_number(node, ns)?;
    let mut details = child(node, "Description").map_or_default(|d| description(d, ns));
    let mut comments = vec![];
    for element in node.children() {
        if element.has_tag_name((ns, "BidComm")) {
            comments.push(element.range().start);
        } else if element.has_tag_name((ns, "SubDescr")) {
            details.labels.extend(description(element, ns).labels);
        }
    }
    Ok(Position {
        indicators: Vec::new(),
        subitems: Vec::new(),
        number,
        item: observe(node, ns),
        required_components: [false; 6],
        references: if node.has_tag_name((ns, "MarkupItem")) {
            totals::references(node, ns)?
        } else {
            Vec::new()
        },
        markup: node.has_tag_name((ns, "MarkupItem")).then(|| markup(node)),
        marked: text(node, "MarkupIt").as_deref() == Some("Yes"),
        percentage: text(node, "Markup")
            .as_deref()
            .and_then(crate::Decimal::parse),
        unit_only: match text(node, "ProvisAccpt").as_deref() {
            Some("Yes") => false,
            Some("No") => true,
            _ => text(node, "Provis").as_deref() == Some("WithoutTotal"),
        } || alternative(node, "ALNSerNo")
            || node
                .ancestors()
                .any(|a| a.has_tag_name((ns, "BoQCtgy")) && alternative(a, "ALNBSerNo")),
        comments,
        description: details,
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

fn declared(node: Node<'_, '_>) -> award::Declared {
    let value = |tag| {
        let field = child(node, tag)?;
        Some((field.range().start, crate::Decimal::parse(&scalar(field)?)?))
    };
    award::Declared {
        vat: totals::number(node, "VAT").ok().flatten(),
        basis: value("ITMarkup"),
        total: value("IT"),
    }
}

fn breakdown(info: Node<'_, '_>, ns: &str) -> Vec<Vec<(String, String)>> {
    info.children()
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
        .collect()
}

fn request_positions(
    labels: [bool; 6],
    nodes: Vec<Node<'_, '_>>,
    positions: &mut [Position],
) -> Result<(), Diagnostic> {
    let mut seen = HashSet::with_capacity(positions.len());
    for (node, item) in nodes.into_iter().zip(positions) {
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
    Ok(())
}

pub(super) fn project(root: Node<'_, '_>, profile: crate::Profile) -> Result<Award, Diagnostic> {
    let phase = profile.phase;
    let ns = profile.namespace;
    let project = child(root, "PrjInfo");
    let award = required(root, "Award")?;
    let details = child(award, "AwardInfo");
    let key = details.and_then(|info| child(info, "BoQID"));
    let project_id = project.and_then(|info| child(info, "PrjID"));
    let currency = details.and_then(|info| child(info, "Cur"));
    let bill = required(award, "BoQ")?;
    let info = required(bill, "BoQInfo")?;
    let mut paths = Vec::new();
    let mut passages = Vec::new();
    let mut nodes = Vec::new();
    let mut sections = vec![totals::bid_section(bill, 0, None, None)];
    let mut levels = vec![0usize];
    for node in bill.descendants() {
        if node.has_tag_name((ns, "BoQCtgy")) {
            let path = categories(node, ns)?;
            levels.truncate(path.len());
            let parent = levels.last().copied();
            sections.push(totals::bid_section(
                node,
                nodes.len(),
                parent,
                parent.and_then(|i| sections[i].vat.as_ref()),
            ));
            levels.push(sections.len() - 1);
            paths.push(path);
        } else if (node.has_tag_name((ns, "Item")) || node.has_tag_name((ns, "MarkupItem")))
            && node
                .parent_element()
                .is_some_and(|n| n.has_tag_name((ns, "Itemlist")))
        {
            nodes.push(node);
        } else if matches!(phase, "83" | "84")
            && (node.has_tag_name((ns, "Remark")) || node.has_tag_name((ns, "PerfDescr")))
            && node
                .parent_element()
                .is_some_and(|p| matches!(p.tag_name().name(), "BoQBody" | "Itemlist"))
            && let Some(part) = passage(node, profile, nodes.len(), paths.len())?
        {
            passages.push(part);
        }
    }
    let labels = component_labels(info);
    let mut positions = nodes
        .iter()
        .map(|&node| projected_position(node, profile, labels))
        .collect::<Result<Vec<_>, _>>()?;
    let mut amounts = Vec::new();
    if phase == "83" {
        request_positions(labels, nodes, &mut positions)?;
    } else if phase == "84" {
        amounts = nodes.into_iter().map(declared).collect();
    }
    Ok(Award {
        amounts,
        sections,
        project: project.and_then(|p| text(p, "NamePrj")),
        project_id: project_id.and_then(scalar),
        project_offset: project_id.or(project).unwrap_or(root).range().start,
        currency: currency.and_then(scalar),
        currency_offset: currency.or(details).unwrap_or(award).range().start,
        key: key.and_then(scalar),
        key_offset: key.or(details).unwrap_or(award).range().start,
        label: project.and_then(|p| text(p, "LblPrj")),
        bill: scalar(required(info, "Name")?).unwrap_or_default(),
        breakdown: breakdown(info, ns),
        categories: paths,
        passages,
        layout: Layout::from_positions(&positions, profile),
        positions,
        omitted: HashSet::new(),
        offset: info.range().start,
        comment_permission: project
            .and_then(|p| child(p, "BidCommPerm"))
            .filter(|&n| scalar(n).as_deref() == Some("Yes"))
            .map(|n| n.range().start),
    })
}

fn check_prices(lines: &award::IndependentPrices<'_>) -> award::bid_amounts::Check {
    if lines.distinct() < 1024 {
        return lines.check(0..lines.len());
    }
    let middle = lines.len() / 2;
    std::thread::scope(|scope| {
        let second = || lines.check(middle..lines.len());
        let worker = std::thread::Builder::new().spawn_scoped(scope, second);
        let mut issues = lines.check(0..middle);
        let tail = match worker {
            Ok(thread) => thread.join().unwrap_or_else(|_| second()),
            Err(_) => second(),
        };
        issues.merge(tail);
        issues
    })
}

fn matching<'a>(request: &Award, bid: &'a Document) -> Result<&'a Award, Diagnostic> {
    let response = bid.bid_model("84")?;
    if let Some(issue) = award::check_terms(request, response).into_iter().next() {
        return Err(bid.at(issue.offset, issue.code, issue.message));
    }
    Ok(response)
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
        Ok(award::check_bid(request, response, check_prices)
            .into_iter()
            .map(|issue| bid.at(issue.offset, issue.code, issue.message))
            .collect())
    }

    /// Compare item prices across X84 bids using this X83 as the basis.
    /// Columns follow input order. Category discounts and taxes are excluded.
    ///
    /// # Errors
    /// Returns the first mismatch in the bid terms or a projection error.
    /// Prices are recalculated. Use [`Self::check_bid`] to check declared amounts.
    pub fn compare_bids(&self, bids: &[&Self]) -> Result<Vec<BidRow>, Diagnostic> {
        let request = self.bid_model("83")?;
        let responses = bids
            .iter()
            .map(|bid| matching(request, bid))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(award::comparison(request, &responses))
    }
}

pub(super) mod totals;
