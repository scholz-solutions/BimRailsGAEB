//! XML boundary for the X83 and X84 projections.
use crate::Phase;
mod acceptance;
pub(in crate::translator) mod confirmation;
use super::{
    Source,
    boq::{
        self, Entry, Facts, category_parts, markup, observed, position_number, token, whole, yes,
    },
};
use crate::{
    At, BidRow, Diagnostic, Document,
    award::{
        self, Award, Layout, Position, SubItem, Term,
        complements::{Anchor, Description, Passage},
        time::Kind,
    },
    bill::{MarkupReference, Portion},
    generated::central::{self, Element},
    model::{Trail, walk},
};
use std::collections::HashSet;

// A decimal field of the XSDs is a number; any other field is text.
fn term(name: &str, value: String) -> Term {
    crate::generated::central::DECIMALS
        .iter()
        .any(|&(_, field)| field == name)
        .then(|| crate::Decimal::parse(&value))
        .flatten()
        .map_or(Term::Text(value), Term::Number)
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

fn indicators(item: &central::Item) -> Vec<award::sustainability::Entry> {
    item.sustainability
        .iter()
        .flat_map(|s| &s.indicator)
        .map(|n| award::sustainability::Entry {
            at: n.at.start(),
            key: n.key.clone().unwrap_or_default(),
            unit: n.uo_m.clone(),
            factor: n.conversion_factor.clone(),
            stages: n
                .stage
                .iter()
                .map(|s| (s.key.clone().unwrap_or_default(), s.at.start()))
                .collect(),
        })
        .collect()
}

fn sub_number(part: &central::SubDescr, src: Source<'_>) -> Result<u8, Diagnostic> {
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

fn subitems(
    item: &central::Item,
    labels: [bool; 6],
    src: Source<'_>,
) -> Result<Vec<SubItem>, Diagnostic> {
    let mut parts = Vec::new();
    for part in &item.sub_descr {
        let number = sub_number(part, src)?;
        let mut facts = part.facts();
        let breakdown = yes(part.up_bkdn.as_ref());
        // X84 tgSubDescr: UPComp fields are only possible with UP.
        let price_required = part.up_spec.as_deref().map_or(breakdown, |v| v == "Yes");
        parts.push(SubItem {
            offset: part.at.start(),
            number,
            unit: facts.lump_sum.unit.take(),
            description: part.description.as_deref().map_or_default(description),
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
fn passage(
    trail: &Trail<'_>,
    profile: crate::Profile,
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

pub(super) fn references(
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

fn position<'a>(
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
    let (provis, accepted) = entry.provisional();
    let markup_item = entry.markup();
    Ok(Position {
        entry,
        indicators: Vec::new(),
        subitems: Vec::new(),
        number,
        item: observed(entry, trail),
        required_components: [false; 6],
        references: match markup_item {
            Some(m) => references(m, src)?,
            None => Vec::new(),
        },
        markup: markup_item.map(|m| markup(m.markup_type.as_deref())),
        marked: entry.item().is_some_and(|i| yes(i.markup_it.as_ref())),
        percentage: markup_item.and_then(|m| m.markup.clone()),
        unit_only: match accepted.map(String::as_str) {
            Some("Yes") => false,
            Some("No") => true,
            _ => provis.map(String::as_str) == Some("WithoutTotal"),
        } || boq::alternative(entry.accepted(), entry.serial())
            || trail.iter().any(|(_, e)| match e {
                Element::BoQCtgy(c) => {
                    boq::alternative(c.accepted.as_ref(), c.alnb_ser_no.as_ref())
                }
                _ => false,
            }),
        comments,
        description: details,
    })
}

fn projected_position<'a>(
    trail: &Trail<'a>,
    entry: Entry<'a>,
    profile: crate::Profile,
    labels: [bool; 6],
    src: Source<'_>,
) -> Result<Position<'a>, Diagnostic> {
    let mut item = position(trail, entry, src)?;
    // X84 can omit quantities. Its amounts are checked against X83 by check_bid.
    if profile.phase != Phase::X84
        && let Some(amount) = entry.total()
    {
        item.item.total = Some(Box::new(crate::rules::ReportedTotal {
            offset: At::child(entry.at(), "IT"),
            amount: amount.clone(),
            unit_only: item.unit_only,
        }));
    }
    if let Some(source) = entry.item() {
        if item.item.facts.content.lead.parts
            && matches!(profile.phase, Phase::X83 | Phase::X84 | Phase::X85)
        {
            item.subitems = subitems(source, labels, src)?;
        }
        item.indicators = indicators(source);
    }
    Ok(item)
}

fn declared(entry: Entry<'_>) -> award::Declared {
    let at = entry.at();
    award::Declared {
        vat: entry.item().and_then(|i| i.vat.clone()),
        basis: entry
            .markup()
            .and_then(|m| Some((At::child(at, "ITMarkup"), m.it_markup.clone()?))),
        total: entry.total().map(|t| (At::child(at, "IT"), t.clone())),
    }
}

type OriginalLevels = Vec<Vec<(&'static str, String)>>;

// The breakdown as written, for masks that the projection cannot read.
fn original_breakdown(doc: &Document) -> Result<OriginalLevels, Diagnostic> {
    let info = doc
        .central()
        .and_then(central::Root::gaeb)
        .and_then(|g| g.award.as_deref())
        .and_then(|a| a.boq.as_deref())
        .and_then(|b| b.boq_info.as_deref())
        .ok_or_else(|| Diagnostic::unlocated("gaeb.missing", "missing Award/BoQ/BoQInfo"))?;
    Ok(info
        .boq_bkdn
        .iter()
        .map(|level| {
            [
                ("Type", level.type_.clone()),
                ("LblBoQBkdn", level.lbl_boq_bkdn.clone()),
                (
                    "Length",
                    level.length.as_ref().map(|l| l.lexical().to_owned()),
                ),
                ("Num", level.num.clone()),
                ("Alignment", level.alignment.clone()),
            ]
            .into_iter()
            .filter_map(|(name, value)| Some((name, value?)))
            .collect()
        })
        .collect())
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
fn ambiguous(request: &Award<'_>) -> Option<(usize, &'static str)> {
    let mut seen = HashSet::with_capacity(request.positions.len());
    for position in &request.positions {
        if !seen.insert(&position.number) {
            return Some((
                position.item.offset,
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
    profile: crate::Profile,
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
                Ok(path) => Part::Category(category, path, boq::unselected(trail)),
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
    sections: Vec<crate::award::bid_amounts::Section>,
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
        out.sections.push(totals::bid_section(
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
                out.sections.push(totals::bid_section(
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

pub(super) fn project<'a>(
    root: &'a central::GAEB,
    profile: crate::Profile,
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
    let labels = info.map_or([false; 6], super::structure::component_labels);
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
        header: award::Header {
            root: root.at,
            award: award.at,
            project,
            details,
            info,
        },
        breakdown: info.and_then(|i| super::numbering::breakdown(&i.boq_bkdn, profile)),
        categories: paths,
        passages,
        layout: Layout::from_positions(&positions, profile.rules()),
        positions,
        omitted: HashSet::new(),
        offset: info_at.start(),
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
    request: &Award<'_>,
    bid: &'a Document,
) -> Result<Award<'a>, Diagnostic> {
    let response = bid.bid_model(Phase::X84)?;
    if let Some(issue) = award::check_terms(
        request,
        &response,
        doc.unparsed_change(request, bid, &response)?,
    )
    .into_iter()
    .next()
    {
        return Err(bid.diagnostic(issue));
    }
    Ok(response)
}

impl crate::Translated<'_, crate::central::Award> {
    /// Compare an X84 with this X83. Diagnostics refer to the response.
    /// Check schema validity and single-document rules separately.
    ///
    /// # Errors
    /// Returns an error for an incompatible profile or an ambiguous source bill.
    pub fn check_bid(&self, bid: &Document) -> Result<Vec<Diagnostic>, crate::Error> {
        let request = &self.source.bid_model(Phase::X83)?;
        let response = &bid.bid_model(Phase::X84)?;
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
        let request = &self.source.bid_model(Phase::X83)?;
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

    pub(super) fn bid_model(&self, phase: Phase) -> Result<Award<'_>, Diagnostic> {
        if matches!(phase, Phase::X83 | Phase::X84 | Phase::X85)
            && self.profile().is_some_and(|p| p.phase == phase)
        {
            let model = self.award_model()?;
            if phase == Phase::X83
                && let Some((at, message)) = ambiguous(&model)
            {
                return Err(self.at(at, "gaeb.duplicate", message.into()));
            }
            return Ok(model);
        }
        Err(Diagnostic::unlocated(
            "gaeb.phase",
            format!("expected X{phase}"),
        ))
    }
}

pub(super) mod totals;

impl<'a> crate::Translated<'a, central::Award> {
    /// Project name, from `PrjInfo/NamePrj`.
    ///
    /// # Errors
    /// Returns the projection error of a bill that cannot be read.
    pub fn project(&self) -> Result<Option<&'a str>, crate::Error> {
        Ok(self.source.award_model()?.project())
    }

    /// Project identifier, from `PrjInfo/PrjID`.
    ///
    /// # Errors
    /// Returns the projection error of a bill that cannot be read.
    pub fn project_id(&self) -> Result<Option<&'a str>, crate::Error> {
        Ok(self.source.award_model()?.project_id())
    }

    /// Currency of the bill, from `AwardInfo/Cur`.
    ///
    /// # Errors
    /// Returns the projection error of a bill that cannot be read.
    pub fn currency(&self) -> Result<Option<&'a str>, crate::Error> {
        Ok(self.source.award_model()?.currency())
    }

    /// Name of the bill as supplied by the issuing party.
    ///
    /// # Errors
    /// Returns the projection error of a bill that cannot be read.
    pub fn name(&self) -> Result<Option<&'a str>, crate::Error> {
        Ok(self.source.award_model()?.name())
    }

    /// Declared quantities, unit prices and totals in bill order.
    ///
    /// # Errors
    /// Returns the projection error of a bill that cannot be read.
    pub fn lines(&self) -> Result<Vec<crate::Line<'a>>, crate::Error> {
        Ok(self.source.award_model()?.lines().collect())
    }

    /// Position numbers, including surcharges, in bill order.
    ///
    /// # Errors
    /// Returns the projection error of a bill that cannot be read.
    pub fn positions(&self) -> Result<Vec<crate::PositionNumber>, crate::Error> {
        Ok(self.source.award_model()?.positions().cloned().collect())
    }
}
