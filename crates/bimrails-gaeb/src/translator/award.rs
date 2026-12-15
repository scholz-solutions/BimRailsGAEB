//! XML boundary for the X83 and X84 projections.
mod acceptance;
pub(super) mod confirmation;
use super::{
    Node, error,
    fields::{categories, child, position_number, required, text, token},
    observe, scalar,
};
use crate::{
    BidRow, Diagnostic, Document,
    award::{
        self, Award, Layout, Position, SubItem, Term,
        complements::{Anchor, Description, Passage},
        time::Kind,
    },
    bill::Markup,
};
use std::collections::HashSet;

fn term(name: &str, value: String) -> Term {
    super::decimal_name(name)
        .and_then(|_| crate::Decimal::parse(&value))
        .map_or(Term::Text(value), Term::Number)
}

pub(super) fn has_lots(bill: Node<'_, '_>) -> bool {
    child(bill, "BoQInfo")
        .and_then(|n| child(n, "BoQBkdn"))
        .and_then(|level| text(level, "Type"))
        .as_deref()
        == Some("Lot")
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
            description: child(part, "Description").map_or_default(|d| description(d, ns)),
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
    // X84 can omit quantities. Its amounts are checked against X83 by check_bid.
    if profile.phase != "84"
        && let Some(field) = child(node, "IT")
        && let Some(amount) = scalar(field).as_deref().and_then(crate::Decimal::parse)
    {
        item.item.total = Some(Box::new(crate::rules::ReportedTotal {
            offset: field.range().start,
            amount,
            unit_only: item.unit_only,
        }));
    }
    if item.item.facts.content.lead.parts && matches!(profile.phase.as_str(), "83" | "84" | "85") {
        item.subitems = subitems(node, profile, labels)?;
    }
    if profile.version.translator().bill.indicators {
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
        optional: remark && profile.version.translator().bill.bid.optional_remarks,
    }))
}

fn position(node: Node<'_, '_>, ns: &str) -> Result<Position, Diagnostic> {
    let number = position_number(node, ns)?;
    let details = child(node, "Description").map_or_default(|d| description(d, ns));
    let comments = node
        .children()
        .filter(|n| n.has_tag_name((ns, "BidComm")))
        .map(|n| n.range().start)
        .collect();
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

type OriginalLevels = Vec<Vec<(String, String)>>;

fn original_breakdown(doc: &Document) -> Result<OriginalLevels, Diagnostic> {
    let xml = super::parse(doc)?;
    let ns = doc.identified()?.namespace;
    let group = required(xml.root_element(), "Award")?;
    let info = required(required(group, "BoQ")?, "BoQInfo")?;
    Ok(info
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
        .collect())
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

fn bill_nodes<'a>(
    award: Node<'a, 'a>,
    phase: &str,
) -> Result<(Node<'a, 'a>, Node<'a, 'a>), Diagnostic> {
    // GAEB 3.2 §8.4.3, 3.3/3.4 §8.1.3.2 permit invoices without a bill.
    if phase == "86" && child(award, "BoQ").is_none() {
        return Ok((award, award));
    }
    let bill = required(award, "BoQ")?;
    Ok((bill, required(bill, "BoQInfo")?))
}

// PrjInfo/NamePrj, PrjInfo/LblPrj and BoQInfo/Name, or their nearest parent.
fn names_offset(project: Option<Node<'_, '_>>, info: Node<'_, '_>) -> [usize; 3] {
    [
        project.and_then(|p| child(p, "NamePrj")).or(project),
        project.and_then(|p| child(p, "LblPrj")).or(project),
        child(info, "Name"),
    ]
    .map(|node| node.unwrap_or(info).range().start)
}

pub(super) fn project(root: Node<'_, '_>, profile: crate::Profile) -> Result<Award, Diagnostic> {
    let phase = profile.phase.as_str();
    let ns = profile.namespace;
    let project = child(root, "PrjInfo");
    let award = required(root, "Award")?;
    let details = child(award, "AwardInfo");
    let key = details.and_then(|info| child(info, "BoQID"));
    let project_id = project.and_then(|info| child(info, "PrjID"));
    let currency = details.and_then(|info| child(info, "Cur"));
    let (bill, info) = bill_nodes(award, phase)?;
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
            levels.push(sections.len());
            sections.push(totals::bid_section(
                node,
                nodes.len(),
                parent,
                parent.and_then(|i| sections.get(i)?.vat.as_ref()),
            ));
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
        // X84Z tgBoQInfo does not declare Name.
        bill: text(info, "Name"),
        names_offset: names_offset(project, info),
        breakdown: super::numbering::breakdown(info, profile),
        categories: paths,
        passages,
        layout: Layout::from_positions(&positions, profile.rules()),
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
    let (tail, mut issues) = super::parallel::both(
        || lines.check(middle..lines.len()),
        || lines.check(0..middle),
    );
    issues.merge(tail);
    issues
}

fn matching<'a>(
    doc: &Document,
    request: &Award,
    bid: &'a Document,
) -> Result<&'a Award, Diagnostic> {
    let response = bid.bid_model("84")?;
    if let Some(issue) = award::check_terms(
        request,
        response,
        doc.unparsed_change(request, bid, response)?,
    )
    .into_iter()
    .next()
    {
        return Err(bid.diagnostic(issue));
    }
    Ok(response)
}

impl crate::Translated<'_, crate::Award> {
    /// Compare an X84 with this X83. Diagnostics refer to the response.
    /// Check schema validity and single-document rules separately.
    ///
    /// # Errors
    /// Returns an error for an incompatible profile or an ambiguous source bill.
    pub fn check_bid(&self, bid: &Document) -> Result<Vec<Diagnostic>, crate::Error> {
        let request = self.source.bid_model("83")?;
        let response = bid.bid_model("84")?;
        let issues = bid.report(award::check_bid(
            request,
            response,
            self.source.unparsed_change(request, bid, response)?,
            check_prices,
        ));
        Ok(Document::with_header(issues, bid, &[self.source]))
    }

    /// Compare item prices across X84 bids using this X83 as the basis.
    /// Columns follow input order. Category discounts and taxes are excluded.
    ///
    /// # Errors
    /// Returns the first mismatch in the bid terms or a projection error.
    /// Prices are recalculated. Use [`Self::check_bid`] to check declared amounts.
    pub fn compare_bids(&self, bids: &[&Document]) -> Result<Vec<BidRow>, crate::Error> {
        let request = self.source.bid_model("83")?;
        let responses = bids
            .iter()
            .map(|bid| matching(self.source, request, bid))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(award::comparison(request, &responses))
    }
}

impl Document {
    // Even two unprojectable masks can differ in their source fields.
    pub(super) fn unparsed_change(
        &self,
        source: &Award,
        bid: &Self,
        response: &Award,
    ) -> Result<Option<bool>, Diagnostic> {
        if source.breakdown.is_some() && response.breakdown.is_some() {
            return Ok(None);
        }
        Ok(Some(original_breakdown(self)? != original_breakdown(bid)?))
    }

    pub(super) fn bid_model(&self, phase: &str) -> Result<&Award, Diagnostic> {
        if matches!(phase, "83" | "84" | "85") && self.profile().is_some_and(|p| p.phase == phase) {
            return Ok(crate::Translated::<Award>::try_from(self)?.data);
        }
        Err(Diagnostic::unlocated(
            "gaeb.phase",
            format!("expected X{phase}"),
        ))
    }
}

pub(super) mod totals;
