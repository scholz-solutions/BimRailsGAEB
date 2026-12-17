//! Bidder prices, texts and totals for X83 to X84, shared with the X85 route.
use crate::Phase;
use crate::{
    BidData, Bidder, Diagnostic,
    award::{
        Award,
        preparation::{Line, Plan},
    },
    pricing::Adjustment,
};

// X84/X85 tgItem, tgMarkupItem and tgTotals share the same DiscountPcnt
// facets, and tgMarkupItem states its Markup rate with them too.
pub(super) fn validate_discounts(
    source: &crate::translator::Document,
    award: &Award,
    data: &BidData,
) -> Result<(), Diagnostic> {
    let (digits, scale) = source.identified()?.version.translator().discount;
    if let Some((id, _)) = data.discounts.iter().find(|(_, d)| !d.fits(digits, scale))
        && let Some(row) = award
            .positions
            .iter()
            .find(|p| p.item.id.as_ref() == Some(id))
    {
        return Err(source.at(
            row.item.offset,
            "phase.discount",
            format!("DiscountPcnt outside GAEB tgDecimal_{digits}_{scale}"),
        ));
    }
    if let Some((id, _)) = data.markups.iter().find(|(_, m)| !m.fits(digits, scale))
        && let Some(row) = award
            .positions
            .iter()
            .find(|p| p.item.id.as_ref() == Some(id))
    {
        return Err(source.at(
            row.item.offset,
            "phase.markup",
            format!("Markup outside GAEB tgDecimal_{digits}_{scale}"),
        ));
    }
    for section in &award.sections {
        let Some(id) = &section.id else { continue };
        if data
            .section_discounts
            .get(id)
            .is_some_and(|rate| !rate.fits(digits, scale))
            || data.section_amounts.get(id).is_some_and(|d| !d.fits(13, 2))
        {
            return Err(source.at(section.offset, "phase.discount",
                format!("GAEB tgTotals requires DiscountPcnt tgDecimal_{digits}_{scale} or DiscountAmt tgDecimal_13_2")));
        }
    }
    Ok(())
}

// --- On the central model ----------------------------------------------------

use super::derive::{self, Derive};
use crate::generated::central as c;
use crate::model::{self as cm, Origin};
use crate::translator::Document;
use bigdecimal::BigDecimal;
use std::collections::HashMap;

fn number(value: &BigDecimal) -> Option<crate::Decimal> {
    crate::Decimal::parse(&value.to_plain_string())
}

pub(super) fn span(text: &str) -> c::MLText {
    c::MLText {
        items: vec![c::MLTextMember::Span(Box::new(c::Span {
            value: Some(text.to_owned()),
            ..Default::default()
        }))],
        ..Default::default()
    }
}

/// The bidder's text complements (tgTextComplement Kind=Bidder) as a description.
pub(super) fn answers(
    texts: &[(String, String)],
    id: Option<String>,
    marked: bool,
    wrappers: bool,
) -> c::Description {
    let items = texts
        .iter()
        .map(|(label, value)| {
            c::BoQTextMember::TextComplement(Box::new(c::TextComplement {
                mark_lbl: crate::Decimal::parse(label),
                kind: Some("Bidder".to_owned()),
                compl_caption: wrappers.then(Box::default),
                compl_body: Some(Box::new(span(value))),
                compl_tail: wrappers.then(Box::default),
                ..Default::default()
            }))
        })
        .collect();
    c::Description {
        id,
        complete_text: Some(Box::new(c::CompleteText {
            compl_tsb: marked.then(|| "Yes".to_owned()),
            detail_txt: Some(Box::new(c::BoQText {
                items,
                ..Default::default()
            })),
            ..Default::default()
        })),
        ..Default::default()
    }
}

pub(super) fn bid_comments(entries: &[String]) -> Vec<c::MLText> {
    entries.iter().map(|entry| span(entry)).collect()
}

// X84 and X85 tgItem place Sustainability after the description and quantity data.
pub(super) fn sustainability(plan: &Plan, at: Origin) -> Option<Box<c::Sustainability>> {
    let values = at.offset().and_then(|o| plan.indicators.get(&o))?;
    if values.is_empty() {
        return None;
    }
    let indicator = values
        .iter()
        .map(|answer| {
            let data = &answer.data;
            c::SustainabilityIndicator {
                key: Some(answer.key.clone()),
                value_attr: data.value.as_ref().map(|v| v.lexical().to_owned()),
                uo_m: data.unit.clone(),
                conversion_factor: answer.factor.clone(),
                source: data.source.clone(),
                comment: data.comment.clone(),
                stage: data
                    .stages
                    .iter()
                    .map(|(key, value)| c::LifeCycleStage {
                        key: Some(key.clone()),
                        value_attr: Some(value.lexical().to_owned()),
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            }
        })
        .collect();
    Some(Box::new(c::Sustainability {
        indicator,
        ..Default::default()
    }))
}

fn components(slots: &[Option<crate::Decimal>]) -> [Option<crate::Decimal>; 6] {
    let mut out: [Option<crate::Decimal>; 6] = Default::default();
    for (slot, value) in out.iter_mut().zip(slots) {
        slot.clone_from(value);
    }
    out
}

fn planned<'p>(
    plan: &'p Plan,
    description: Option<&c::Description>,
) -> Option<&'p Vec<(String, String)>> {
    plan.descriptions.get(&description?.at.offset()?)
}

fn description_id(description: Option<&c::Description>) -> Option<String> {
    description.and_then(|d| d.id.clone())
}

/// The X84 content of an X83 item: the offer and the bidder's texts.
fn offered_item(
    source: &Document,
    item: &c::Item,
    line: &Line,
    plan: &Plan,
) -> Result<c::Item, Diagnostic> {
    let offer = &line.offer;
    let [c1, c2, c3, c4, c5, c6] = components(&line.components);
    let mut out = c::Item {
        id: item.id.clone(),
        r_no_part: item.r_no_part.clone(),
        r_no_index: item.r_no_index.clone(),
        at: item.at,
        not_offered: offer.not_offered.then(|| "Yes".to_owned()),
        qty: if line.free {
            offer.quantity.clone()
        } else {
            None
        },
        up: offer.unit_price.clone(),
        up_comp1: c1,
        up_comp2: c2,
        up_comp3: c3,
        up_comp4: c4,
        up_comp5: c5,
        up_comp6: c6,
        discount_pcnt: line.discount.clone(),
        ..Default::default()
    };
    if !line.unit_only
        && let Some(amount) = &offer.contribution
    {
        derive::representable(source, item.at, "IT", &amount.0)?;
        out.it = number(&amount.0);
    }
    let id = description_id(item.description.as_deref());
    if !line.texts.is_empty() || id.is_some() {
        out.description = Some(Box::new(answers(&line.texts, id, false, false)));
    }
    if let Some(entries) = item.at.offset().and_then(|o| plan.comments.get(&o)) {
        out.bid_comm = bid_comments(entries);
    }
    for part in &item.sub_descr {
        let Some(input) = part.at.offset().and_then(|o| plan.subitems.get(&o)) else {
            continue;
        };
        let Some(number) = part.sub_d_no.clone() else {
            continue;
        };
        let [c1, c2, c3, c4, c5, c6] = components(&input.components);
        let texts = planned(plan, part.description.as_deref());
        out.sub_descr.push(c::SubDescr {
            sub_d_no: Some(number),
            description: texts.map(|texts| {
                Box::new(answers(
                    texts,
                    description_id(part.description.as_deref()),
                    false,
                    false,
                ))
            }),
            qty: input.quantity.clone(),
            up: input.price.clone(),
            up_comp1: c1,
            up_comp2: c2,
            up_comp3: c3,
            up_comp4: c4,
            up_comp5: c5,
            up_comp6: c6,
            ..Default::default()
        });
    }
    out.sustainability = sustainability(plan, item.at);
    Ok(out)
}

fn offered_markup(
    source: &Document,
    item: &c::MarkupItem,
    line: &Line,
) -> Result<c::MarkupItem, Diagnostic> {
    let offer = &line.offer;
    let mut out = c::MarkupItem {
        id: item.id.clone(),
        r_no_part: item.r_no_part.clone(),
        r_no_index: item.r_no_index.clone(),
        at: item.at,
        markup: offer.markup_percent.clone(),
        discount_pcnt: line.discount.clone(),
        ..Default::default()
    };
    if let Some(base) = &line.base {
        derive::representable(source, item.at, "ITMarkup", base)?;
        out.it_markup = number(base);
    }
    if !line.unit_only
        && let Some(amount) = &offer.contribution
    {
        derive::representable(source, item.at, "IT", &amount.0)?;
        out.it = number(&amount.0);
    }
    let id = description_id(item.description.as_deref());
    if !line.texts.is_empty() || id.is_some() {
        out.description = Some(Box::new(answers(&line.texts, id, false, false)));
    }
    Ok(out)
}

/// The `Totals` of a bid section. GAEB 3.2–3.4 §2.1.2: amounts beyond
/// eleven integer digits are refused, since no valid bid can state them.
// The offered item and markup item of every priced line, by offset.
type Offers = (HashMap<usize, c::Item>, HashMap<usize, c::MarkupItem>);

fn offers(source: &Document, root: &c::Root, plan: &Plan) -> Result<Offers, Diagnostic> {
    let mut items = HashMap::new();
    let mut markups = HashMap::new();
    let mut failed = None;
    let (name, element) = root.element();
    cm::walk(name, element, &mut |trail| {
        let Some(&(_, element)) = trail.last() else {
            return;
        };
        let Some(offset) = element.at().offset() else {
            return;
        };
        let Some(line) = plan.lines.get(&offset).filter(|_| failed.is_none()) else {
            return;
        };
        let made = match element {
            c::Element::Item(item) => offered_item(source, item, line, plan).map(|i| {
                items.insert(offset, i);
            }),
            c::Element::MarkupItem(item) => offered_markup(source, item, line).map(|i| {
                markups.insert(offset, i);
            }),
            _ => Ok(()),
        };
        if let Err(e) = made {
            failed = Some(e);
        }
    });
    failed.map_or(Ok((items, markups)), Err)
}

// The totals of the bill and each category, by the offset of its element.
pub(super) fn totals_by_section(
    source: &Document,
    root: &c::Root,
    target: crate::generated::schemas::Xsd,
    plan: &Plan,
) -> Result<HashMap<usize, c::Totals>, Diagnostic> {
    let mut totals = HashMap::new();
    for section in derive::sections(root, source)? {
        let Some(offset) = section.at.offset() else {
            continue;
        };
        if let Some(t) = section_totals(source, target, section.at, plan, &section.path)? {
            totals.insert(offset, t);
        }
    }
    Ok(totals)
}

pub(super) fn section_totals(
    source: &Document,
    target: crate::generated::schemas::Xsd,
    at: Origin,
    plan: &Plan,
    path: &[String],
) -> Result<Option<c::Totals>, Diagnostic> {
    let Some(row) = plan.totals.get(path) else {
        return Ok(None);
    };
    derive::representable(source, at, "Total", &row.total)?;
    derive::representable(source, at, "TotAfterDisc", &row.net)?;
    let mut totals = c::Totals {
        total: number(&row.total),
        ..Default::default()
    };
    match &row.adjustment {
        Some(Adjustment::Percent(p)) => totals.discount_pcnt = Some(p.clone()),
        Some(Adjustment::Amount(a)) => totals.discount_amt = Some(a.clone()),
        _ => {}
    }
    if totals.discount_pcnt.is_some() || totals.discount_amt.is_some() {
        totals.tot_after_disc = number(&row.net);
    }
    if path.is_empty()
        && let Some(vat) = &plan.vat
    {
        derive::representable(source, at, "TotalGross", vat.gross.value())?;
        totals.vat = Some(vat.rate.clone());
        // GAEB 3.1 tgTotals has no separate VATAmount.
        if admits_vat_amount(target) {
            totals.vat_amount = Some(vat.amount.clone());
        }
        totals.total_gross = Some(vat.gross.clone());
    }
    Ok(Some(totals))
}

fn admits_vat_amount(target: crate::generated::schemas::Xsd) -> bool {
    let to = derive::probe(
        target,
        c::Award {
            boq: Some(Box::new(c::BoQ {
                boq_info: Some(Box::new(c::BoQInfo {
                    totals: Some(Box::new(c::Totals {
                        vat_amount: crate::Decimal::parse("0"),
                        ..Default::default()
                    })),
                    ..Default::default()
                })),
                ..Default::default()
            })),
            ..Default::default()
        },
    );
    !to.lost.iter().any(|l| l.path.ends_with("/VATAmount"))
}

fn address_requires(target: crate::generated::schemas::Xsd, name: &str) -> bool {
    let to = derive::probe(
        target,
        c::Award {
            ctr: Some(Box::new(c::CTR {
                address: Some(Box::default()),
                ..Default::default()
            })),
            ..Default::default()
        },
    );
    to.missing
        .iter()
        .any(|m| m.path.ends_with(&format!("/CTR/Address/{name}")))
}

impl Derive<'_> {
    /// GAEB tgCTR: the bidder's address before the bill.
    pub(super) fn contractor(&mut self, bidder: Option<&Bidder>) {
        let c::Root::GAEB(gaeb) = &mut self.model else {
            return;
        };
        let Some(award) = gaeb.award.as_deref_mut() else {
            return;
        };
        let at = award.boq.as_ref().map_or(award.at, |b| b.at);
        let Some(input) = bidder else {
            let missing = self.source.at(
                crate::At::of(at),
                "phase.bidder",
                "missing CTR/Address".into(),
            );
            self.open.push(missing);
            return;
        };
        let mut address = c::Address::default();
        for (tag, value, slot) in [
            ("Name1", &input.name, &mut address.name1),
            ("Street", &input.street, &mut address.street),
            ("PCode", &input.postal_code, &mut address.p_code),
            ("City", &input.city, &mut address.city),
        ] {
            if !value.trim().is_empty() {
                *slot = Some(value.clone());
            } else if address_requires(self.target, tag) {
                let missing = self.source.at(
                    crate::At::of(at),
                    "phase.bidder",
                    format!("missing CTR/Address/{tag}"),
                );
                self.open.push(missing);
            }
        }
        award.ctr = Some(Box::new(c::CTR {
            address: Some(Box::new(address)),
            ..Default::default()
        }));
    }

    /// Replace each item with its offer and each text with the bidder's
    /// answers, and state the section totals. Texts without an answer go.
    pub(super) fn offer(&mut self, plan: &Plan) -> Result<(), Diagnostic> {
        let source = self.source;
        let root = source
            .central()
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?;
        let (mut items, mut markups) = offers(source, root, plan)?;
        let mut totals = totals_by_section(source, root, self.target, plan)?;
        let mut failed = None;
        let texts = |d: Option<&c::Description>| planned(plan, d).is_some();
        let (name, root) = self.model.element_mut();
        cm::walk_mut(name, root, &mut |_, element| {
            let perf = matches!(element.shared(), c::Element::PerfDescr(_));
            element.reborrow().retain(&mut |tag, child| match child {
                Some(c::Element::Remark(r)) => texts(r.description.as_deref()),
                Some(c::Element::PerfDescr(p)) => p.description.iter().any(|d| texts(Some(d))),
                Some(c::Element::Description(d)) if perf || tag != "Description" => texts(Some(d)),
                _ => true,
            });
            let offset = element.shared().at().offset();
            match element {
                c::ElementMut::Item(item) => {
                    if let Some(new) = offset.and_then(|o| items.remove(&o)) {
                        **item = new;
                    } else if failed.is_none() {
                        failed = Some(source.at(
                            crate::At::of(item.at),
                            "phase.item",
                            "missing item projection".into(),
                        ));
                    }
                }
                c::ElementMut::MarkupItem(item) => {
                    if let Some(new) = offset.and_then(|o| markups.remove(&o)) {
                        **item = new;
                    } else if failed.is_none() {
                        failed = Some(source.at(
                            crate::At::of(item.at),
                            "phase.item",
                            "missing item projection".into(),
                        ));
                    }
                }
                c::ElementMut::BoQInfo(info) => {
                    info.totals = offset.and_then(|o| totals.remove(&o)).map(Box::new);
                }
                c::ElementMut::BoQCtgy(category) => {
                    category.totals = offset.and_then(|o| totals.remove(&o)).map(Box::new);
                }
                c::ElementMut::Description(description) => {
                    if let Some(texts) = offset.and_then(|o| plan.descriptions.get(&o)) {
                        **description = answers(texts, description.id.clone(), false, false);
                    }
                }
                _ => {}
            }
        });
        failed.map_or(Ok(()), Err)
    }
}

impl Document {
    // GAEB 3.1 §4.3 and DA84, 3.2–3.4 §3.3: the X84 offer on an X83.
    pub(super) fn bid(
        &self,
        route: &'static super::Transition,
        data: &crate::IssueData<'_>,
        bid: &BidData,
    ) -> Result<super::Derivation, Diagnostic> {
        let mut derive = Derive::new(self, route, data)?;
        derive.cover(&["CTR", "Totals"]);
        let request = &self.bid_model(Phase::X83)?;
        if data.boq_id.is_some_and(|key| request.key() != Some(key)) {
            return Err(self.at(
                request.key_offset(),
                "phase.key",
                "the bidder cannot change BoQID (GAEB 3.2–3.4 §4.6.1)".into(),
            ));
        }
        validate_discounts(self, request, bid)?;
        let rules = crate::rules::RuleContext::new(route.target, self.identified()?.version);
        let mut plan = Plan::prepare(request, bid, rules).map_err(|i| self.diagnostic(i))?;
        derive
            .open
            .extend(self.report(std::mem::take(&mut plan.open)));
        derive.transfer();
        derive.contractor(bid.bidder.as_ref());
        derive.offer(&plan)?;
        derive.header(None, None)?;
        derive.award_phase()?;
        derive.finish()
    }
}
