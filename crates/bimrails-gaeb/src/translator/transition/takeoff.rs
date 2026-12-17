//! X31 quantity takeoff from measurements embedded in a bill (GAEB 3.2–3.4 §§7.1–7.3).
use super::{Derivation, Input};
use crate::{At, Diagnostic, IssueData};
use std::collections::HashSet;

impl<T: crate::TakeoffSource> crate::Translated<'_, T> {
    /// Extract X31 from embedded measurements. Supply the REB method only when
    /// absent in the source, e.g. `REB23003-2009`.
    ///
    /// # Errors
    /// Rejects incompatible phases, conflicting methods and unreadable bills.
    pub fn prepare_measurements(
        &self,
        issue: &IssueData<'_>,
        method: Option<&str>,
    ) -> Result<Derivation, crate::Error> {
        self.source
            .transfer(crate::transition::TAKEOFF, issue, Input::Takeoff(method))
    }
}

// --- On the central model ----------------------------------------------------

use super::derive::{Derive, steps};
use crate::generated::central as c;
use crate::generated::schemas::Xsd;
use crate::model::{self as cm, Lost, Origin};
use crate::translator::Document;

// X31 tgQtyDeterm takes the group's parties and bill, and nothing else.
const TAKEN: &[&str] = &["DP", "OWN", "CTR", "BoQ", "PrjInfo", "QtyDetermInfo"];

// GAEB 3.2 §7.4, 3.3–3.4 §7.5: one REB edition per document.
fn method<'a>(
    doc: &Document,
    header: &'a c::BoQInfo,
    supplied: Option<&'a str>,
    open: &mut Vec<Diagnostic>,
) -> Result<Option<&'a str>, Diagnostic> {
    let info = header.qty_determ_info.as_deref();
    let known = info.and_then(|n| n.method_description.as_deref());
    match known.or(supplied) {
        Some(m @ ("REB23003-1979" | "REB23003-2009")) if supplied.is_none_or(|v| v == m) => {
            Ok(Some(m))
        }
        Some(_) => Err(doc.at(
            At::of(info.map_or(header.at, |i| i.at)),
            "phase.method",
            "conflicting or unsupported REB method".into(),
        )),
        None => {
            open.push(doc.at(
                At::of(header.at),
                "phase.method",
                "missing MethodDescription (GAEB §7.2.1)".into(),
            ));
            Ok(None)
        }
    }
}

// The positions without embedded measurements and the categories without
// any: X31 leaves them out.
fn unmeasured(doc: &Document, bill: &c::BoQ, open: &mut Vec<Diagnostic>) -> HashSet<Option<usize>> {
    let mut keep = HashSet::new();
    let mut skipped = HashSet::new();
    let mut categories = Vec::new();
    let mut explanations = Vec::new();
    cm::walk("BoQ", c::Element::BoQ(bill), &mut |trail| {
        let Some(&(name, element)) = trail.last() else {
            return;
        };
        match (name, trail.len().checked_sub(2).and_then(|i| trail.get(i))) {
            ("BoQCtgy", _) => categories.push(element.at().offset()),
            ("Item", Some(&("Itemlist", _))) if cm::has(element, "QtyDeterm") => {
                keep.extend(trail.iter().map(|(_, e)| e.at().offset()));
            }
            ("Item", Some(&("Itemlist", _))) => {
                skipped.insert(element.at().offset());
            }
            // GAEB 3.4 §7.6 describes this BVBS extension, which is not an
            // element of tgQDetermItem in the official standalone XSD.
            (_, _) => {
                if let c::Element::QDetermItem(line) = element
                    && !super::super::measurements::explanations(line).is_empty()
                {
                    explanations.push(line.at);
                }
            }
        }
    });
    if keep.is_empty() {
        open.push(doc.at(
            At::of(bill.at),
            "phase.measurements",
            "no embedded Item/QtyDeterm (GAEB §7.3)".into(),
        ));
    }
    skipped.extend(categories.into_iter().filter(|c| !keep.contains(c)));
    open.extend(explanations.into_iter().map(|at| {
        doc.at(
            At::of(at),
            "phase.extension",
            "BVBS:Explanation outside X31 schema (GAEB §7.6)".into(),
        )
    }));
    skipped
}

// The children of `element` that X31 has no place for, and the element as
// written where it did not fit its XSD: lost.
fn lose(dropped: &mut Vec<Lost>, at: Origin, element: c::Element<'_>, kept: bool, taken: &[&str]) {
    let mut lost = steps(element);
    if kept {
        lost.push(("", String::new()));
    }
    for (name, below) in lost {
        if !taken.contains(&name) {
            dropped.push(Lost {
                path: String::new(),
                within: Some((at, below)),
                reason: "the target XSD has no such element here".to_owned(),
            });
        }
    }
}

// X31 tgBoQQD moves the layout and catalogues out of BoQInfo and refers to
// the bill by its key and name. Returns the takeoff information.
fn takeoff_bill(
    target: Xsd,
    bill: &mut c::BoQ,
    key: Option<&String>,
    dropped: &mut Vec<Lost>,
) -> Option<Box<c::QtyDetermInfo>> {
    let header = bill.boq_info.take();
    bill.ref_boq_id = key.cloned();
    bill.ref_boq_name = header.as_ref().and_then(|h| h.name.clone());
    let mut header = header?;
    // What the target's tgBoQQD cannot hold stays in the header and is
    // lost with it.
    let holds = held(target);
    if holds.contains(&"BoQBkdn") {
        bill.boq_bkdn = std::mem::take(&mut header.boq_bkdn);
    }
    if holds.contains(&"Ctlg") {
        bill.ctlg = std::mem::take(&mut header.ctlg);
    }
    if holds.contains(&"CtlgAssign") {
        bill.ctlg_assign = std::mem::take(&mut header.ctlg_assign);
    }
    let info = header.qty_determ_info.take();
    lose(
        dropped,
        header.at,
        c::Element::BoQInfo(&header),
        header.kept.is_some(),
        &["Name"],
    );
    info
}

// The parts of BoQInfo that the target's tgBoQQD holds itself.
fn held(target: Xsd) -> Vec<&'static str> {
    let mut probe = c::Root::GAEB(c::GAEB {
        qty_determ: Some(Box::new(c::QtyDetermination {
            boq: Some(Box::new(c::BoQ {
                boq_bkdn: vec![c::BoQBkdn::default()],
                ctlg: vec![c::Ctlg::default()],
                ctlg_assign: vec![c::CtlgAssign::default()],
                ..Default::default()
            })),
            ..Default::default()
        })),
        ..Default::default()
    });
    let mut to = crate::model::To::new(target);
    let mut w = crate::xml::Writer::new(target.namespace(), None);
    target.write(&mut probe, &mut to, &mut w);
    ["BoQBkdn", "Ctlg", "CtlgAssign"]
        .into_iter()
        .filter(|name| {
            !to.lost
                .iter()
                .any(|l| l.path.contains(&format!("/BoQ/{name}")))
        })
        .collect()
}

// tgQtyDetermInfo with the REB method.
fn takeoff_info(
    info: Option<Box<c::QtyDetermInfo>>,
    method: Option<&str>,
) -> Box<c::QtyDetermInfo> {
    match (info, method) {
        (Some(mut info), Some(method)) => {
            if info.method_description.is_none() {
                info.method_description = Some(method.to_owned());
            }
            info
        }
        (None, Some(method)) => Box::new(c::QtyDetermInfo {
            method_description: Some(method.to_owned()),
            ..Default::default()
        }),
        (_, None) => Box::default(),
    }
}

// X31 tgPrjInfoQD carries references, not the LV project description.
fn project_reference(source: &c::Root) -> Option<Box<c::PrjInfo>> {
    let project = source.gaeb().and_then(|g| g.prj_info.as_deref());
    let prj_info = c::PrjInfo {
        ref_prj_name: project.and_then(|p| p.name_prj.clone()),
        ref_prj_id: project.and_then(|p| p.prj_id.clone()),
        ..Default::default()
    };
    (prj_info.ref_prj_name.is_some() || prj_info.ref_prj_id.is_some()).then(|| Box::new(prj_info))
}

impl Document {
    // GAEB 3.2–3.4 §§7.1–7.3. Item/Qty is the LV quantity. Only
    // Item/QtyDeterm carries the separate takeoff quantity and REB rows.
    pub(super) fn takeoff(
        &self,
        route: &'static super::Transition,
        data: &IssueData<'_>,
        supplied: Option<&str>,
    ) -> Result<Derivation, Diagnostic> {
        let mut derive = Derive::new(self, route, data)?;
        // The REB method reports its own gap.
        derive.cover(&["QtyDetermInfo/MethodDescription"]);
        let profile = self.identified()?;
        let family = profile.family.as_str();
        let missing =
            |at: Origin, name: &str| self.at(At::of(at), "gaeb.missing", format!("missing {name}"));
        let source = self
            .central()
            .ok_or_else(|| Diagnostic::unlocated("gaeb.identity", "no central model"))?;
        let group = super::super::invoice::family(source, family)
            .ok_or_else(|| missing(Origin::default(), family))?;
        let (_, bill) = super::super::measurements::bill(source, profile)
            .ok_or_else(|| missing(group.at(), "BoQ"))?;
        let header = bill
            .boq_info
            .as_deref()
            .ok_or_else(|| missing(bill.at, "BoQInfo"))?;
        let method = method(self, header, supplied, &mut derive.open)?;
        let mut key = None;
        group.children(&mut |name, child| {
            if name == "AwardInfo" {
                key = cm::text(child, "BoQID").map(str::to_owned);
            }
        });
        if data.boq_id.is_some() && data.boq_id != key.as_deref() {
            return Err(self.at(
                At::of(group.at()),
                "phase.key",
                "X31 cannot replace BoQID".into(),
            ));
        }
        let skipped = unmeasured(self, bill, &mut derive.open);
        let prj_info = project_reference(source);
        derive.transfer();
        let (name, element) = derive.model.element_mut();
        cm::walk_mut(name, element, &mut |_, element| {
            element.reborrow().retain(&mut |_, child| {
                child.is_none_or(|e| {
                    e.at().offset().is_none() || !skipped.contains(&e.at().offset())
                })
            });
        });
        let c::Root::GAEB(gaeb) = &mut derive.model else {
            return Err(Diagnostic::unlocated("gaeb.identity", "no GAEB document"));
        };
        let (at, own, ctr, mut boq) = taken(gaeb, &mut derive.dropped)
            .ok_or_else(|| Diagnostic::unlocated("gaeb.missing", "missing BoQ"))?;
        let bill_at = boq.as_ref().map_or(at, |b| b.at);
        let info = boq
            .as_deref_mut()
            .and_then(|bill| takeoff_bill(derive.target, bill, key.as_ref(), &mut derive.dropped));
        gaeb.qty_determ = Some(Box::new(c::QtyDetermination {
            prj_info,
            qty_determ_info: Some(takeoff_info(info, method)),
            dp: Some(route.target.to_string()),
            own,
            ctr,
            boq,
            at,
            ..Default::default()
        }));
        // Parts of the X31 group that older X31 XSDs have no place for.
        derive.adds(at, "/PrjInfo");
        derive.adds(bill_at, "/RefBoQID");
        derive.adds(bill_at, "/RefBoQName");
        derive.header(None, None)?;
        derive.finish()
    }
}

// The parties and bill of the award or invoice that X31 takes; the rest of
// it is lost.
type Taken = (
    Origin,
    Option<Box<c::OWN>>,
    Option<Box<c::CTR>>,
    Option<Box<c::BoQ>>,
);

fn taken(gaeb: &mut c::GAEB, dropped: &mut Vec<Lost>) -> Option<Taken> {
    if let Some(award) = gaeb.award.take() {
        let kept = award.kept.is_some();
        lose(dropped, award.at, c::Element::Award(&award), kept, TAKEN);
        let award = *award;
        return Some((award.at, award.own, award.ctr, award.boq));
    }
    let invoice = gaeb.invoice.take()?;
    let kept = invoice.kept.is_some();
    lose(
        dropped,
        invoice.at,
        c::Element::Invoice(&invoice),
        kept,
        TAKEN,
    );
    let invoice = *invoice;
    Some((invoice.at, invoice.own, invoice.ctr, invoice.boq))
}
