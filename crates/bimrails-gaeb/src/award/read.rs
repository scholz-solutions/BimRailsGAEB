//! Reads the bill of an award document as its checks and calculations work
//! on it: the numbered positions with what the categories above them state,
//! the passages a bidder completes and the sections with their totals. All
//! of it borrows from the central model and lives for one operation.
use super::{
    Award, Declared, Header, Layout, Position, SubItem, bid_amounts,
    complements::{Anchor, Description, Passage},
};
use crate::{
    At, Diagnostic, Phase, Profile,
    bill::{
        MarkupReference, Portion,
        entry::{Entry, alternative, markup, position_number, token, whole, yes},
        section::{category_parts, component_labels, unselected},
    },
    generated::central::{self, Element},
    locations::Source,
    model::{Trail, walk},
};
use std::collections::HashSet;

pub(crate) fn sub_number(part: &central::SubDescr, src: Source<'_>) -> Result<u8, Diagnostic> {
    let Some(number) = &part.sub_d_no else {
        return Err(src.error(At::of(part.at), "gaeb.missing", "missing SubDNo"));
    };
    whole(Some(number))
        .filter(|n| (1..=99).contains(n))
        .ok_or_else(|| {
            src.error(
                At::child(part.at, "SubDNo"),
                "gaeb.number",
                "invalid tgSubDNo",
            )
        })
}

fn subitems<'a>(
    item: &'a central::Item,
    labels: [bool; 6],
    src: Source<'_>,
) -> Result<Vec<SubItem<'a>>, Diagnostic> {
    let mut parts = Vec::new();
    for part in &item.sub_descr {
        let number = sub_number(part, src)?;
        let breakdown = yes(part.up_bkdn.as_ref());
        // X84 tgSubDescr: UPComp fields are only possible with UP.
        let price_required = part.up_spec.as_deref().map_or(breakdown, |v| v == "Yes");
        parts.push(SubItem {
            offset: part.at.start(),
            number,
            unit: part.qu.as_deref(),
            description: part.description.as_deref().map_or_default(description),
            terms: part.terms(),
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

fn description(node: &central::Description) -> Description {
    let mut labels = Vec::new();
    walk("Description", Element::Description(node), &mut |trail| {
        if let Some((_, Element::TextComplement(c))) = trail.last()
            && c.kind.as_deref() == Some("Bidder")
            && let Some(label) = &c.mark_lbl
        {
            labels.push((label.lexical().to_owned(), c.at.start()));
        }
    });
    Description {
        id: node.id.clone(),
        offset: node.at.start(),
        labels,
    }
}

// GAEB 3.1 §2.7.4 and 3.2–3.4 §§4.4.3, 4.4.5: PerfNo identifies a
// performance across the bill. A remark precedes its scope without an OZ.
pub(crate) fn passage(
    trail: &Trail<'_>,
    profile: Profile,
    items: usize,
    groups: usize,
    src: Source<'_>,
) -> Result<Option<Passage>, Diagnostic> {
    let Some(&(_, element)) = trail.last() else {
        return Ok(None);
    };
    let (id, at, found, remark) = match element {
        Element::Remark(r) => (
            &r.id,
            r.at,
            r.description.iter().map(|d| &**d).collect::<Vec<_>>(),
            true,
        ),
        Element::PerfDescr(p) => (&p.id, p.at, p.description.iter().collect(), false),
        _ => return Ok(None),
    };
    let descriptions: Vec<_> = found
        .into_iter()
        .map(description)
        .filter(|d| profile.phase == Phase::X84 || d.id.is_some() || !d.labels.is_empty())
        .collect();
    if profile.phase == Phase::X83 && descriptions.is_empty() {
        return Ok(None);
    }
    let anchor = if let Element::PerfDescr(p) = element {
        let Some(number) = &p.perf_no else {
            return Err(src.error(At::of(p.at), "gaeb.missing", "missing PerfNo"));
        };
        Anchor::Performance(whole(Some(number)).ok_or_else(|| {
            src.error(At::child(p.at, "PerfNo"), "gaeb.number", "invalid tgPerfNo")
        })?)
    } else {
        let itemlist = trail
            .len()
            .checked_sub(2)
            .and_then(|i| trail.get(i))
            .is_some_and(|(name, _)| *name == "Itemlist");
        Anchor::Remark {
            categories: category_parts(trail, src)?,
            itemlist,
            before: if itemlist { items } else { groups },
        }
    };
    Ok(Some(Passage {
        id: id.as_deref().map_or_default(token).into(),
        offset: at.start(),
        anchor,
        descriptions,
        // DA84 (2009-12) drops Remark. X84 schemas and GAEB 2008-001 also allow its answer.
        optional: remark && profile.version.translator().bill.bid.optional_remarks,
    }))
}

pub(crate) fn references(
    item: &central::MarkupItem,
    src: Source<'_>,
) -> Result<Vec<MarkupReference>, Diagnostic> {
    item.markup_sub_qty
        .iter()
        .map(|n| {
            let id = n
                .ref_item
                .as_ref()
                .and_then(|r| r.id_ref.as_deref())
                .ok_or_else(|| src.error(At::of(n.at), "gaeb.missing", "missing RefItem/@IDRef"))?;
            Ok(MarkupReference {
                id: id.to_owned(),
                portion: n.sub_qty.clone().map(Portion::Quantity),
            })
        })
        .collect()
}

pub(crate) fn position<'a>(
    trail: &Trail<'a>,
    entry: Entry<'a>,
    src: Source<'_>,
) -> Result<Position<'a>, Diagnostic> {
    let number = position_number(trail, entry, src)?;
    let details = entry.description().map_or_default(description);
    let comments = entry
        .item()
        .into_iter()
        .flat_map(|i| &i.bid_comm)
        .map(|n| n.at.start())
        .collect();
    let markup_item = entry.markup();
    Ok(Position {
        entry,
        subitems: Vec::new(),
        number,
        terms: entry.terms(),
        required_components: [false; 6],
        references: match markup_item {
            Some(m) => references(m, src)?,
            None => Vec::new(),
        },
        markup: markup_item.map(|m| markup(m.markup_type.as_deref())),
        marked: entry.item().is_some_and(|i| yes(i.markup_it.as_ref())),
        percentage: markup_item.and_then(|m| m.markup.clone()),
        unit_only: entry.unit_only()
            || trail.iter().any(|(_, e)| match e {
                Element::BoQCtgy(c) => alternative(c.accepted.as_ref(), c.alnb_ser_no.as_ref()),
                _ => false,
            }),
        comments,
        description: details,
    })
}

fn projected_position<'a>(
    trail: &Trail<'a>,
    entry: Entry<'a>,
    profile: Profile,
    labels: [bool; 6],
    src: Source<'_>,
) -> Result<Position<'a>, Diagnostic> {
    let mut item = position(trail, entry, src)?;
    if let Some(source) = entry.item()
        && !source.sub_descr.is_empty()
        && matches!(profile.phase, Phase::X83 | Phase::X84 | Phase::X85)
    {
        item.subitems = subitems(source, labels, src)?;
    }
    Ok(item)
}

fn declared(entry: Entry<'_>) -> Declared {
    let at = entry.at();
    Declared {
        vat: entry.item().and_then(|i| i.vat.clone()),
        basis: entry
            .markup()
            .and_then(|m| Some((At::child(at, "ITMarkup"), m.it_markup.clone()?))),
        total: entry.total().map(|t| (At::child(at, "IT"), t.clone())),
    }
}

fn request_positions(labels: [bool; 6], entries: &[Entry<'_>], positions: &mut [Position]) {
    for (entry, item) in entries.iter().zip(positions) {
        if entry.item().is_some_and(|i| yes(i.up_bkdn.as_ref())) {
            item.required_components = labels;
        }
    }
}

// A bid names the positions of its request by OZ and their sub-descriptions
// by SubDNo, so a request has to use each once. A request that does not can
// still be read, checked and renumbered; only an answer to it is refused.
pub(crate) fn ambiguous(request: &Award<'_>) -> Option<(usize, &'static str)> {
    let mut seen = HashSet::with_capacity(request.positions.len());
    for position in &request.positions {
        if !seen.insert(&position.number) {
            return Some((
                position.offset(),
                "ambiguous OZ in request (GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1)",
            ));
        }
        let mut parts = HashSet::new();
        if let Some(part) = position.subitems.iter().find(|p| !parts.insert(p.number)) {
            return Some((
                part.offset,
                "ambiguous SubDNo within one item (GAEB 3.1 §2.7.4.2, 3.2–3.4 §4.4.2)",
            ));
        }
    }
    None
}

// PrjInfo/NamePrj, PrjInfo/LblPrj and BoQInfo/Name, or their nearest parent.
// One entry of the bill in document order.
enum Part<'a> {
    Category(&'a central::BoQCtgy, Vec<String>, bool),
    Position(Entry<'a>, Box<Result<Position<'a>, Diagnostic>>),
    Passage(Result<Option<Passage>, Diagnostic>),
}

// The categories, positions and passages of a bill in document order.
fn bill_parts<'a>(
    bill: &'a central::BoQ,
    profile: Profile,
    labels: [bool; 6],
    src: Source<'_>,
) -> Vec<Part<'a>> {
    let phase = profile.phase;
    let mut parts = Vec::new();
    let (mut items, mut groups) = (0usize, 0usize);
    walk("BoQ", Element::BoQ(bill), &mut |trail| match trail.last() {
        Some((_, Element::BoQCtgy(category))) => {
            groups = groups.saturating_add(1);
            parts.push(match category_parts(trail, src) {
                Ok(path) => Part::Category(category, path, unselected(trail)),
                Err(e) => Part::Passage(Err(e)),
            });
        }
        Some((name, Element::Remark(_) | Element::PerfDescr(_)))
            if matches!(phase, Phase::X83 | Phase::X84)
                && trail
                    .len()
                    .checked_sub(2)
                    .and_then(|i| trail.get(i))
                    .is_some_and(|(p, _)| matches!(*p, "BoQBody" | "Itemlist"))
                && matches!(*name, "Remark" | "PerfDescr") =>
        {
            parts.push(Part::Passage(passage(trail, profile, items, groups, src)));
        }
        _ => {
            if let Some(entry) = Entry::of(trail) {
                items = items.saturating_add(1);
                parts.push(Part::Position(
                    entry,
                    Box::new(projected_position(trail, entry, profile, labels, src)),
                ));
            }
        }
    });
    parts
}

struct Assembled<'a> {
    paths: Vec<Vec<String>>,
    passages: Vec<Passage>,
    entries: Vec<Entry<'a>>,
    positions: Vec<Position<'a>>,
    sections: Vec<bid_amounts::Section>,
}

// Sections nest by category path; the first error of a part ends the projection.
fn assemble<'a>(
    bill: Option<&'a central::BoQ>,
    parts: Vec<Part<'a>>,
) -> Result<Assembled<'a>, Diagnostic> {
    let mut out = Assembled {
        paths: Vec::new(),
        passages: Vec::new(),
        entries: Vec::new(),
        positions: Vec::new(),
        sections: Vec::new(),
    };
    if let Some(bill) = bill {
        out.sections.push(bid_amounts::section(
            Element::BoQ(bill),
            0,
            None,
            None,
            false,
        ));
    }
    let mut levels = vec![0usize];
    for part in parts {
        match part {
            Part::Category(category, path, dropped) => {
                levels.truncate(path.len());
                let parent = levels.last().copied();
                levels.push(out.sections.len());
                let inherited = parent.and_then(|i| out.sections.get(i)?.vat.clone());
                out.sections.push(bid_amounts::section(
                    Element::BoQCtgy(category),
                    out.entries.len(),
                    parent,
                    inherited.as_ref(),
                    dropped,
                ));
                out.paths.push(path);
            }
            Part::Position(entry, position) => {
                out.entries.push(entry);
                out.positions.push((*position)?);
            }
            Part::Passage(passage) => out.passages.extend(passage?),
        }
    }
    Ok(out)
}

pub(crate) fn bill<'a>(
    root: &'a central::GAEB,
    profile: Profile,
    src: Source<'_>,
) -> Result<Award<'a>, Diagnostic> {
    let phase = profile.phase;
    let project = root.prj_info.as_deref();
    let award = root
        .award
        .as_deref()
        .ok_or_else(|| src.error(At::of(root.at), "gaeb.missing", "missing Award"))?;
    let details = award.award_info.as_deref();
    // GAEB 3.2 §8.4.3, 3.3/3.4 §8.1.3.2 permit invoices without a bill.
    let bill = match &award.boq {
        Some(bill) => Some(&**bill),
        None if phase == Phase::X86 => None,
        None => return Err(src.error(At::of(award.at), "gaeb.missing", "missing BoQ")),
    };
    let info = match bill {
        Some(b) => Some(
            b.boq_info
                .as_deref()
                .ok_or_else(|| src.error(At::of(b.at), "gaeb.missing", "missing BoQInfo"))?,
        ),
        None => None,
    };
    let labels = info.map_or([false; 6], component_labels);
    let parts = bill.map_or_else(Vec::new, |bill| bill_parts(bill, profile, labels, src));
    let Assembled {
        paths,
        passages,
        entries,
        mut positions,
        sections,
    } = assemble(bill, parts)?;
    let mut amounts = Vec::new();
    if phase == Phase::X83 {
        request_positions(labels, &entries, &mut positions);
    } else if phase == Phase::X84 {
        amounts = entries.iter().copied().map(declared).collect();
    }
    let info_at = info.map_or(award.at, |i| i.at);
    Ok(Award {
        amounts,
        sections,
        header: Header {
            root: root.at,
            award: award.at,
            project,
            details,
            info,
        },
        breakdown: info.and_then(|i| crate::rules::numbering::breakdown(&i.boq_bkdn, profile)),
        categories: paths,
        passages,
        layout: Layout::from_positions(&positions, profile.rules()),
        positions,
        omitted: HashSet::new(),
        offset: info_at.start(),
    })
}
