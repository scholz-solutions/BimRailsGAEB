//! X83 to X85 alternative and difference bids, and their check against the invitation by OZ.
use super::{Derivation, Input};
use crate::Phase;
use crate::{
    AlternativeData, At, Diagnostic, Document, IssueData,
    award::alternative::{self, Entry, Reference},
};

// GAEB 3.1 §§2.7.4.5, 2.8.2.12 and 3.2 §§4.4.5, 4.6.14 require the
// name but define no reference field. BIMRails uses an Award/AddText
// caption so the name remains human-readable and BoQInfo/Name stays intact.
const LABEL: &str = "Bezugsangebot";

pub(super) fn reference(award: &c::Award, version: crate::Version) -> Reference {
    let names = award
        .add_text
        .iter()
        .filter(|add| {
            add.outline_add_text.as_deref().is_some_and(|t| {
                cm::characters("OutlineAddText", c::Element::MLText(t)).trim() == LABEL
            })
        })
        .map(|add| match add.detail_add_text.as_deref() {
            Some(detail) => (
                At::of(detail.at),
                cm::characters("DetailAddText", c::Element::FText(detail)),
            ),
            None => (At::of(add.at), String::new()),
        })
        .collect();
    Reference {
        allowed: version.translator().difference_bids,
        names,
    }
}

impl crate::Translated<'_, crate::central::Award> {
    /// Prepare an X85 from an X83 with proposed new and modified items.
    ///
    /// # Errors
    /// Rejects inconsistent bid data, unknown item IDs and invalid statuses.
    pub fn prepare_alternative(
        &self,
        data: &IssueData<'_>,
        offer: &AlternativeData,
    ) -> Result<Derivation, crate::Error> {
        self.source.transfer(
            crate::transition::ALTERNATIVE,
            data,
            Input::Alternative(offer),
        )
    }

    /// Check a full or named difference X85 against the original X83 by OZ.
    ///
    /// # Errors
    /// Requires identifiable X83 and X85 documents of the same version.
    pub fn check_alternative(&self, bid: &Document) -> Result<Vec<Diagnostic>, crate::Error> {
        self.source.alternative_issues(bid, None)
    }

    /// Check an X85 difference bid and the expected base offer name.
    ///
    /// # Errors
    /// Requires identifiable X83 and X85 documents of the same version.
    pub fn check_difference_bid(
        &self,
        bid: &Document,
        reference_name: &str,
    ) -> Result<Vec<Diagnostic>, crate::Error> {
        self.source.alternative_issues(bid, Some(reference_name))
    }
}

impl Document {
    fn alternative_issues(
        &self,
        bid: &Self,
        expected: Option<&str>,
    ) -> Result<Vec<Diagnostic>, crate::Error> {
        let source = &self.bid_model(Phase::X83)?;
        let target = bid.identified()?;
        if target.phase != crate::transition::ALTERNATIVE.target
            || self.identified()?.version != target.version
        {
            return Err(Diagnostic::unlocated(
                "gaeb.phase",
                "expected X83 and X85 of the same version",
            )
            .into());
        }
        let award = super::time::award_of(bid)?;
        let reply = &bid.bid_model(crate::transition::ALTERNATIVE.target)?;
        let entries: Vec<_> =
            derive::rows(award.boq.as_deref().and_then(|b| b.boq_body.as_deref()))
                .into_iter()
                .map(|(_, row)| entry(&row))
                .collect();
        let issues = bid.report(alternative::check(
            source,
            reply,
            &entries,
            &reference(award, target.version),
            expected,
            self.unparsed_change(source, bid, reply)?,
        ));
        Ok(Self::with_header(issues, bid, &[self]))
    }
}

fn entry(row: &derive::Row<'_>) -> Entry {
    let (node, origin, description) = match *row {
        derive::Row::Item(x) => (c::Element::Item(x), x.at, x.description.as_deref()),
        derive::Row::Markup(x) => (c::Element::MarkupItem(x), x.at, None),
    };
    let description = description.is_some_and(|d| {
        let mut found = false;
        cm::walk("Description", c::Element::Description(d), &mut |trail| {
            if let Some(&(name, element)) = trail.last() {
                found |=
                    matches!(name, "Text" | "OutlineText") || cm::text(element, "StLNo").is_some();
            }
        });
        found
    });
    let status = cm::text(node, "AlterBidStatus");
    Entry {
        status: status.map_or_else(|| "Identical".into(), str::to_owned),
        at: if status.is_some() {
            At::child(origin, "AlterBidStatus")
        } else {
            At::of(origin)
        },
        description,
        priced: ["UP", "IT", "Markup", "ITMarkup", "DiscountPcnt"]
            .iter()
            .any(|k| cm::has(node, k)),
    }
}

// --- On the central model ----------------------------------------------------

use super::bid::{answers, bid_comments, span, sustainability, validate_discounts};
use super::derive::{self, Derive};
use crate::award::preparation::Plan;
use crate::generated::central as c;
use crate::generated::schemas::Xsd;
use crate::model::{self as cm, Origin};
use std::collections::HashMap;

// X85 tgItem still requires QU in 3.2–3.4.
fn item_requires_qu(target: Xsd) -> bool {
    let to = derive::probe(target, item_probe(c::Item::default()));
    to.missing.iter().any(|m| m.path.ends_with("/QU"))
}

fn item_probe(item: c::Item) -> c::Award {
    c::Award {
        boq: Some(Box::new(c::BoQ {
            boq_body: Some(Box::new(c::BoQBody {
                itemlist: Some(Box::new(c::Itemlist {
                    items: vec![c::ItemlistMember::Item(Box::new(item))],
                    ..Default::default()
                })),
                ..Default::default()
            })),
            ..Default::default()
        })),
        ..Default::default()
    }
}

fn caption_required(target: Xsd) -> bool {
    let item = c::Item {
        description: Some(Box::new(answers(
            &[("1".into(), "x".into())],
            None,
            false,
            false,
        ))),
        ..Default::default()
    };
    let to = derive::probe(target, item_probe(item));
    to.missing.iter().any(|m| m.path.ends_with("/ComplCaption"))
}

// GAEB tgTextComplement: the bidder's answer fills the requested gap.
fn fill_labels(description: Option<&mut c::Description>, texts: &[(String, String)]) {
    let Some(description) = description else {
        return;
    };
    cm::walk_mut(
        "Description",
        c::ElementMut::Description(description),
        &mut |_, element| {
            let c::ElementMut::TextComplement(gap) = element else {
                return;
            };
            if gap.kind.as_deref() != Some("Bidder") {
                return;
            }
            let label = gap.mark_lbl.as_ref().map(crate::Decimal::lexical);
            if let Some((_, value)) = texts.iter().find(|(k, _)| Some(k.as_str()) == label) {
                gap.compl_body = Some(Box::new(span(value)));
                gap.compl_body_dec = None;
                gap.compl_body_int = None;
            }
        },
    );
}

fn number(value: &bigdecimal::BigDecimal) -> Option<crate::Decimal> {
    crate::Decimal::parse(&value.to_plain_string())
}

// An amount the item states keeps its spelling when it is the computed one.
fn amount(
    source: &Document,
    at: Origin,
    key: &str,
    stated: &mut Option<crate::Decimal>,
    expected: Option<&bigdecimal::BigDecimal>,
) -> Result<(), Diagnostic> {
    if let Some(value) = expected {
        derive::representable(source, at, key, value)?;
    }
    let keep = expected.is_some() && stated.as_ref().map(crate::Decimal::value) == expected;
    if !keep {
        *stated = expected.and_then(number);
    }
    Ok(())
}

// GAEB 3.1–3.2 §4.6.14: the positions and categories that a difference bid
// leaves out, being neither priced, nor N/A, nor holding such a one.
fn unchanged(
    root: &c::Root,
    offer: &AlternativeData,
    plan: &Plan,
) -> std::collections::HashSet<Option<usize>> {
    let mut skipped = std::collections::HashSet::new();
    let mut groups = std::collections::HashSet::new();
    let (name, element) = root.element();
    cm::walk(name, element, &mut |trail| {
        let Some(&(_, element)) = trail.last() else {
            return;
        };
        let (id, at) = match element {
            c::Element::Item(i) => (i.id.as_deref(), i.at),
            c::Element::MarkupItem(i) => (i.id.as_deref(), i.at),
            c::Element::BoQCtgy(g) => {
                skipped.insert(g.at.offset());
                return;
            }
            _ => return,
        };
        let priced = at.offset().is_some_and(|o| plan.lines.contains_key(&o));
        if priced || offer.status(id.unwrap_or_default()) == "N/A" {
            groups.extend(trail.iter().filter_map(|&(_, outer)| match outer {
                c::Element::BoQCtgy(g) => Some(g.at.offset()),
                _ => None,
            }));
        } else {
            skipped.insert(at.offset());
        }
    });
    skipped.retain(|at| !groups.contains(at));
    skipped
}

// The AddText that names the reference bid of a difference bid.
fn reference_text(name: &str) -> c::AddText {
    let detail = c::FText {
        items: (!name.trim().is_empty())
            .then(|| {
                c::FTextMember::Span(Box::new(c::Span {
                    value: Some(name.to_owned()),
                    ..Default::default()
                }))
            })
            .into_iter()
            .collect(),
        ..Default::default()
    };
    c::AddText {
        outline_add_text: Some(Box::new(span(LABEL))),
        detail_add_text: Some(Box::new(detail)),
        ..Default::default()
    }
}

struct Offered<'a> {
    source: &'a Document,
    data: &'a AlternativeData,
    plan: &'a Plan,
    qu: bool,
    caption: bool,
}

impl Offered<'_> {
    fn components(slots: [&mut Option<crate::Decimal>; 6], values: &[Option<crate::Decimal>]) {
        for (slot, value) in slots.into_iter().zip(values) {
            slot.clone_from(value);
        }
    }

    // The identifying parts of an item, its unit where the target requires
    // one, its subitems where it has priced ones, and its description where
    // the bid answers it.
    fn answers_only(&self, old: c::Item, subs: bool, texts: bool) -> c::Item {
        let mut new = c::Item {
            id: old.id,
            r_no_part: old.r_no_part,
            r_no_index: old.r_no_index,
            at: old.at,
            description: old.description.filter(|_| texts),
            ..Default::default()
        };
        if self.qu {
            new.qu = old.qu;
        }
        if subs {
            new.sum_descr = old.sum_descr;
            new.sub_descr = old.sub_descr;
            new.ref_r_no = old.ref_r_no;
            new.ref_descr = old.ref_descr;
        }
        new
    }

    // The offered quantity, price and texts of a subitem.
    fn subitem(&self, part: &mut c::SubDescr) {
        let Some(input) = part.at.offset().and_then(|o| self.plan.subitems.get(&o)) else {
            return;
        };
        if let Some(texts) = part
            .description
            .as_ref()
            .and_then(|d| d.at.offset())
            .and_then(|o| self.plan.descriptions.get(&o))
        {
            fill_labels(part.description.as_deref_mut(), texts);
        }
        if input.quantity.is_some() {
            part.qty.clone_from(&input.quantity);
        }
        part.up.clone_from(&input.price);
        Self::components(
            [
                &mut part.up_comp1,
                &mut part.up_comp2,
                &mut part.up_comp3,
                &mut part.up_comp4,
                &mut part.up_comp5,
                &mut part.up_comp6,
            ],
            &input.components,
        );
    }

    fn item(&self, item: &mut c::Item) -> Result<(), Diagnostic> {
        let kind = self
            .data
            .status(item.id.as_deref().unwrap_or_default())
            .to_owned();
        let offset = item.at.offset();
        let line = offset.and_then(|o| self.plan.lines.get(&o));
        let subs = item.sub_descr.iter().any(|s| {
            s.at.offset()
                .is_some_and(|o| self.plan.subitems.contains_key(&o))
        });
        // X85 tgItem: an identical or omitted item states only its answers.
        if matches!(kind.as_str(), "Identical" | "N/A") {
            let texts = line.is_some_and(|l| !l.texts.is_empty());
            *item = self.answers_only(std::mem::take(item), subs, texts);
        }
        item.qty_tbd = None;
        item.alter_bid_status = Some(kind.clone());
        let Some(line) = line else { return Ok(()) };
        let offer = &line.offer;
        if line.free {
            item.qty.clone_from(&offer.quantity);
        }
        item.up.clone_from(&offer.unit_price);
        Self::components(
            [
                &mut item.up_comp1,
                &mut item.up_comp2,
                &mut item.up_comp3,
                &mut item.up_comp4,
                &mut item.up_comp5,
                &mut item.up_comp6,
            ],
            &line.components,
        );
        item.discount_pcnt.clone_from(&line.discount);
        if !line.unit_only {
            amount(
                self.source,
                item.at,
                "IT",
                &mut item.it,
                offer.contribution.as_ref().map(|n| &n.0),
            )?;
        }
        for part in &mut item.sub_descr {
            self.subitem(part);
        }
        if let Some(entries) = offset.and_then(|o| self.plan.comments.get(&o)) {
            item.bid_comm = bid_comments(entries);
        }
        if offset.is_some_and(|o| self.plan.indicators.contains_key(&o)) {
            item.sustainability = sustainability(self.plan, item.at);
        }
        if matches!(kind.as_str(), "New" | "Modified") {
            fill_labels(item.description.as_deref_mut(), &line.texts);
        } else if !line.texts.is_empty() {
            let id = item.description.as_ref().and_then(|d| d.id.clone());
            item.description = Some(Box::new(answers(&line.texts, id, true, self.caption)));
        }
        Ok(())
    }

    fn markup(&self, item: &mut c::MarkupItem) -> Result<(), Diagnostic> {
        let kind = self
            .data
            .status(item.id.as_deref().unwrap_or_default())
            .to_owned();
        if matches!(kind.as_str(), "Identical" | "N/A") {
            let old = std::mem::take(item);
            *item = c::MarkupItem {
                id: old.id,
                r_no_part: old.r_no_part,
                r_no_index: old.r_no_index,
                at: old.at,
                markup_type: old.markup_type,
                description: old.description,
                markup_sub_qty: old.markup_sub_qty,
                ..Default::default()
            };
        }
        item.alter_bid_status = Some(kind);
        let Some(line) = item.at.offset().and_then(|o| self.plan.lines.get(&o)) else {
            return Ok(());
        };
        let offer = &line.offer;
        item.markup.clone_from(&offer.markup_percent);
        amount(
            self.source,
            item.at,
            "ITMarkup",
            &mut item.it_markup,
            line.base.as_ref(),
        )?;
        item.discount_pcnt.clone_from(&line.discount);
        if !line.unit_only {
            amount(
                self.source,
                item.at,
                "IT",
                &mut item.it,
                offer.contribution.as_ref().map(|n| &n.0),
            )?;
        }
        fill_labels(item.description.as_deref_mut(), &line.texts);
        Ok(())
    }
}

impl Document {
    // GAEB 3.1 §2.8.2.12, 3.2 §4.6.14, 3.3–3.4 §4.6.15: the X85 of an X83.
    pub(super) fn alternative(
        &self,
        route: &'static super::Transition,
        data: &IssueData<'_>,
        offer: &AlternativeData,
    ) -> Result<Derivation, Diagnostic> {
        let mut derive = Derive::new(self, route, data)?;
        derive.cover(&["CTR", "Totals"]);
        let version = self.identified()?.version;
        let root = self
            .central()
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?;
        if offer.reference_name.is_some() && !version.translator().difference_bids {
            return Err(self.at(
                crate::At::of(root.element().1.at()),
                "phase.transition",
                "GAEB 3.3/3.4 §4.6.15 requires a complete X85".into(),
            ));
        }
        let model = self.bid_model(Phase::X83)?;
        validate_discounts(self, &model, &offer.bid)?;
        let allowed = root
            .gaeb()
            .and_then(|g| g.prj_info.as_deref())
            .and_then(|p| p.alter_bid_perm.as_deref())
            .map(str::trim)
            == Some("Yes");
        let rules = crate::rules::RuleContext::new(route.target, version);
        let mut plan = offer
            .prepare(model, rules, allowed)
            .map_err(|i| self.diagnostic(i))?;
        derive
            .open
            .extend(self.report(std::mem::take(&mut plan.open)));
        // A difference bid states only the changed items and their groups.
        let skipped = if offer.reference_name.is_some() {
            unchanged(root, offer, &plan)
        } else {
            std::collections::HashSet::new()
        };
        let mut totals = super::bid::totals_by_section(self, root, derive.target, &plan)?;
        derive.transfer();
        derive.contractor(offer.bid.bidder.as_ref());
        if let Some(name) = &offer.reference_name
            && let c::Root::GAEB(gaeb) = &mut derive.model
            && let Some(award) = gaeb.award.as_deref_mut()
        {
            award.add_text.push(reference_text(name));
        }
        let work = Offered {
            source: self,
            data: offer,
            plan: &plan,
            qu: item_requires_qu(derive.target),
            caption: caption_required(derive.target),
        };
        work.apply(&mut derive.model, &skipped, &mut totals)?;
        derive.header(None, None)?;
        derive.award_phase()?;
        derive.finish()
    }
}

impl Offered<'_> {
    // Price every row, drop the skipped ones and state the totals.
    fn apply(
        &self,
        model: &mut c::Root,
        skipped: &std::collections::HashSet<Option<usize>>,
        totals: &mut HashMap<usize, c::Totals>,
    ) -> Result<(), Diagnostic> {
        let mut failed = None;
        let (name, element) = model.element_mut();
        cm::walk_mut(name, element, &mut |_, element| {
            element
                .reborrow()
                .retain(&mut |_, child| child.is_none_or(|e| !skipped.contains(&e.at().offset())));
            let offset = element.shared().at().offset();
            let done = match element {
                c::ElementMut::Item(item) => self.item(item),
                c::ElementMut::MarkupItem(item) => self.markup(item),
                c::ElementMut::BoQInfo(info) => {
                    info.totals = offset.and_then(|o| totals.remove(&o)).map(Box::new);
                    Ok(())
                }
                c::ElementMut::BoQCtgy(group) => {
                    group.totals = offset.and_then(|o| totals.remove(&o)).map(Box::new);
                    Ok(())
                }
                _ => Ok(()),
            };
            if let Err(e) = done
                && failed.is_none()
            {
                failed = Some(e);
            }
        });
        failed.map_or(Ok(()), Err)
    }
}
