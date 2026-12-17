//! X86 or X86ZR framework to X86ZE call-off orders, and their check against the framework.
use super::{
    Derivation, Input, calendar,
    time::{award_of, lines, nonempty, project, project_services},
};
use crate::{
    At, CallOff, Decimal, Diagnostic, Document, IssueData, Profile,
    award::{
        Issue,
        call_off::{self, Entry, Selection},
        time::{Bill, Kind},
    },
    generated::central as c,
    model::{self as cm, Origin},
};

// GAEB 3.2–3.4 §§5.1, 5.3 and X86 tgAwardInfo. MastAgrInfo is specific
// to framework agreements. An ordinary X86 does not authorize call-offs.
fn framework(doc: &Document, award: &c::Award, profile: Profile) -> Result<Bill, Diagnostic> {
    if profile.phase == crate::transition::TIME_AWARD.target {
        return project(doc, award);
    }
    if award
        .award_info
        .as_deref()
        .and_then(|i| i.mast_agr_info.as_deref())
        .is_none()
    {
        return Err(doc.at(
            At::of(award.at),
            "phase.transition",
            "X86 call-offs require a framework agreement (MastAgrInfo, GAEB §5.1)".into(),
        ));
    }
    // GAEB §§4.5.1–4.5.2, X86 tgItem/NotAppl and tgBoQCtgy/NotApplBoQ.
    project_services(doc, award, |trail| {
        let Some(&(_, node)) = trail.last() else {
            return false;
        };
        !trail
            .iter()
            .any(|&(name, e)| name == "BoQCtgy" && super::derive::unselected_category(e))
            && !super::derive::alternative(node, "ALNSerNo")
            && cm::text(node, "NotAppl") != Some("Yes")
            && cm::text(node, "ProvisAccpt") != Some("No")
    })
}

impl crate::Translated<'_, crate::central::Award> {
    /// Issue X86ZE for selected services under this X86 or X86ZR framework.
    ///
    /// # Errors
    /// Rejects inconsistent service IDs, references, values and dates.
    pub fn prepare_call_off(
        &self,
        data: &IssueData<'_>,
        order: &CallOff,
    ) -> Result<Derivation, crate::Error> {
        self.source
            .transfer(crate::transition::CALL_OFF, data, Input::CallOff(order))
    }

    /// Check X86ZE services, quantities and surcharge references against this framework.
    ///
    /// # Errors
    /// Requires an X86 or X86ZR framework and X86ZE of the same version.
    pub fn check_call_off(&self, order: &Document) -> Result<Vec<Diagnostic>, crate::Error> {
        let source = self.source.identified()?;
        let target = order.identified()?;
        if target.phase != crate::transition::CALL_OFF.target
            || source.version != target.version
            || !crate::transition::CALL_OFF.accepts(source.phase.as_str())
        {
            return Err(Diagnostic::unlocated(
                "gaeb.phase",
                "expected X86 or X86ZR and X86ZE of the same version",
            )
            .into());
        }
        let award = award_of(order)?;
        let bill = award
            .boq
            .as_deref()
            .ok_or_else(|| order.at(At::of(award.at), "gaeb.missing", "missing BoQ".into()))?;
        let mut entries = Vec::new();
        lines(bill, &mut |trail, kind| {
            if kind != Kind::Category
                && let Some(&(_, line)) = trail.last()
            {
                entries.push(entry(line));
            }
        });
        let issues = call_off::check(
            &framework(self.source, award_of(self.source)?, source)?,
            &project(order, award)?,
            &entries,
        );
        Ok(Document::with_header(
            order.report(issues),
            order,
            &[self.source],
        ))
    }
}

fn entry(line: c::Element<'_>) -> Entry {
    let origin = line.at();
    let mut wic = None;
    line.children(&mut |name, child| {
        if name == "Description"
            && let Some(number) = cm::text(child, "WICNo")
        {
            wic = Some((At::child(child.at(), "WICNo"), number.to_owned()));
        }
    });
    let field = if matches!(line, c::Element::MaterialItem(_)) {
        "PredIT"
    } else {
        "Qty"
    };
    let mut references = Vec::new();
    line.children(&mut |name, child| {
        if name == "RefItem" {
            references.push((
                At::of(child.at()),
                cm::attribute(child, "IDRef").unwrap_or_default().to_owned(),
            ));
        }
    });
    Entry {
        original: wic.unwrap_or((At::of(origin), String::new())),
        value: cm::text(line, field).map(|v| (At::child(origin, field), Decimal::parse(v))),
        references,
    }
}

// --- On the central model ----------------------------------------------------

use super::derive::Derive;

fn decimal(value: usize) -> Option<Decimal> {
    Decimal::parse(&value.to_string())
}

fn reference(id: &str) -> c::RefItem {
    c::RefItem {
        id_ref: Some(id.to_owned()),
        ..Default::default()
    }
}

fn original(item: &Selection<'_>) -> Box<c::Description> {
    Box::new(c::Description {
        wic_no: Some(item.original.clone()),
        ..Default::default()
    })
}

// X86ZE restricts tgItem to Qty and Description/WICNo. The text and price
// of §5.3 remain in the framework identified by the original OZ.
fn ordered(item: &Selection<'_>, number: usize, width: usize) -> Option<c::ItemlistMember> {
    let id = Some(item.id.to_owned());
    let part = Some(format!("{number:0width$}"));
    let refs = || item.line.references.iter().map(|r| reference(r)).collect();
    Some(match item.kind {
        Kind::Item => c::ItemlistMember::Item(Box::new(c::Item {
            id,
            r_no_part: part,
            qty: item.line.quantity.clone(),
            description: Some(original(item)),
            ..Default::default()
        })),
        Kind::Category => return None,
        kind => {
            let member = match kind {
                Kind::Material => c::MastAgrItemsMember::MaterialItem(Box::new(c::MaterialItem {
                    id,
                    r_no_part: part,
                    pred_it: item.line.material.clone(),
                    description: Some(original(item)),
                    ..Default::default()
                })),
                Kind::Hour => c::MastAgrItemsMember::HourItem(Box::new(c::HourItem {
                    id,
                    r_no_part: part,
                    qty: item.line.quantity.clone(),
                    description: Some(original(item)),
                    ..Default::default()
                })),
                Kind::Markup => c::MastAgrItemsMember::MarkupItemCTR(Box::new(c::MarkupItemCTR {
                    id,
                    r_no_part: part,
                    ref_item: refs(),
                    description: Some(original(item)),
                    ..Default::default()
                })),
                _ => c::MastAgrItemsMember::MarkupItemOWN(Box::new(c::MarkupItemOWN {
                    id,
                    r_no_part: part,
                    ref_item: refs(),
                    description: Some(original(item)),
                    ..Default::default()
                })),
            };
            c::ItemlistMember::MastAgrItems(Box::new(c::MastAgrItems {
                items: vec![member],
                ..Default::default()
            }))
        }
    })
}

// Consecutive framework services share one MastAgrItems.
fn ordered_body(items: &[Selection<'_>], width: usize) -> c::BoQBody {
    let mut list: Vec<c::ItemlistMember> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let number = index.saturating_add(1).saturating_mul(10);
        let Some(member) = ordered(item, number, width) else {
            continue;
        };
        match (list.last_mut(), member) {
            (
                Some(c::ItemlistMember::MastAgrItems(group)),
                c::ItemlistMember::MastAgrItems(new),
            ) => {
                group.items.extend(new.items);
            }
            (_, member) => list.push(member),
        }
    }
    c::BoQBody {
        itemlist: Some(Box::new(c::Itemlist {
            items: list,
            ..Default::default()
        })),
        ..Default::default()
    }
}

impl Document {
    // GAEB 3.2–3.4 §5.3 and example 01 (2014-03): a new, flat OZ in
    // steps of ten. The original framework OZ is retained in WICNo.
    pub(super) fn call_off(
        &self,
        route: &'static super::Transition,
        data: &IssueData<'_>,
        order: &CallOff,
    ) -> Result<Derivation, Diagnostic> {
        let mut derive = Derive::new(self, route, data)?;
        derive.cover(&[
            "Time",
            "ProgName",
            "ProgSystem",
            "AwardInfo/ContrNo",
            "AwardInfo/ContrDate",
            "BoQInfo/Date",
            "Address/Name1",
            "Address/Street",
            "Address/PCode",
            "Address/City",
        ]);
        let (time, program) =
            derive.time_stamp(order.time.as_deref(), order.program_name.as_deref())?;
        let error = |at: Origin, code: &'static str, message: &str| {
            self.at(At::of(at), code, message.into())
        };
        let model = award_of(self)?;
        let award = model.at;
        let source = framework(self, model, self.identified()?)?;
        // X86 tgOWN/AwardNo is optional, X86ZE tgOWN requires it.
        let owner = model
            .own
            .as_deref()
            .ok_or_else(|| error(award, "gaeb.missing", "missing OWN"))?
            .at;
        let award_no = self.award_number(order, &source.award.1, owner)?;
        let info = self.award_info(order, award, &mut derive.open)?;
        let sites = self.sites(order, award, &mut derive.open)?;
        let boq = model
            .boq
            .as_deref()
            .ok_or_else(|| error(award, "gaeb.missing", "missing BoQ"))?;
        let bill = boq.at;
        let bill_info = boq
            .boq_info
            .as_deref()
            .ok_or_else(|| error(bill, "gaeb.missing", "missing BoQInfo"))?;
        let mut open = vec![];
        let selected = order
            .select(&source, &mut open)
            .map_err(|i: Issue| self.diagnostic(i))?;
        derive
            .open
            .extend(open.into_iter().map(|i| self.diagnostic(i)));
        if selected
            .iter()
            .any(|s| !super::super::lexical::NC_NAME.is_match(s.id))
        {
            return Err(error(bill, "phase.id", "invalid X86ZE ID"));
        }
        let width = (selected.len().saturating_mul(10)).to_string().len().max(4);
        if width > 14 {
            return Err(error(bill, "phase.position", "X86ZE OZ exceeds 14 digits"));
        }
        let heading = heading(route, bill_info, order, &source, width);
        let body = ordered_body(&selected, width);
        derive.transfer();
        if let Some(target) = derive.award() {
            target.award_info = Some(Box::new(info));
            target.indiv_agr_info = Some(Box::default());
            target
                .items
                .retain(|m| !matches!(m, c::AwardMember::CnstSite(_)));
            target.items.extend(sites);
            if let (Some(own), AwardNo::Set(value)) = (target.own.as_deref_mut(), award_no) {
                own.award_no = value;
            }
            if let Some(boq) = target.boq.as_deref_mut() {
                boq.boq_info = Some(Box::new(heading));
                boq.boq_body = Some(Box::new(body));
            }
        }
        derive.header(time.as_deref(), program.as_deref())?;
        derive.award_phase()?;
        derive.finish()
    }
}

// The award number of the call-off: the framework's, or the one it sets.
enum AwardNo {
    Keep,
    Set(Option<String>),
}

// GAEB 3.2–3.4 §5.3, X86ZE tgBoQInfo: the heading of the new, flat bill.
fn heading(
    route: &super::Transition,
    bill_info: &c::BoQInfo,
    order: &CallOff,
    source: &Bill,
    width: usize,
) -> c::BoQInfo {
    let mut heading = c::BoQInfo {
        date: nonempty(order.bill_date.as_deref()).map(str::to_owned),
        ..Default::default()
    };
    for &key in route.transfer.copies("BoQInfo") {
        let value = cm::text(c::Element::BoQInfo(bill_info), key).map(str::to_owned);
        match key {
            "Name" => heading.name = value,
            "LblBoQ" => heading.lbl_boq = value,
            _ => {}
        }
    }
    let label = source
        .breakdown
        .iter()
        .find(|r| r.get("Type").is_some_and(|p| p.1 == "Item"))
        .and_then(|level| level.get("LblBoQBkdn"))
        .map(|(_, label)| label.clone());
    heading.boq_bkdn = vec![c::BoQBkdn {
        type_: Some("Item".to_owned()),
        lbl_boq_bkdn: label,
        length: decimal(width),
        num: Some("Yes".to_owned()),
        ..Default::default()
    }];
    heading
}

impl Document {
    fn error(&self, at: Origin, code: &'static str, message: &str) -> Diagnostic {
        self.at(At::of(at), code, message.into())
    }

    // X86 tgOWN/AwardNo: kept as the framework states it, or set where it
    // states none.
    fn award_number(
        &self,
        order: &CallOff,
        number: &str,
        owner: Origin,
    ) -> Result<AwardNo, Diagnostic> {
        if let Some(value) = nonempty(order.award_number.as_deref()) {
            if value.chars().count() > 60 || (!number.trim().is_empty() && value != number) {
                return Err(self.error(owner, "phase.award", "invalid or changed OWN/AwardNo"));
            }
            return Ok(AwardNo::Set(Some(value.to_owned())));
        }
        Ok(if number.trim().is_empty() {
            AwardNo::Set(None)
        } else {
            AwardNo::Keep
        })
    }

    // GAEB 3.2–3.4 §5.3, X86ZE tgAwardInfo and tgBoQInfo/Date.
    fn award_info(
        &self,
        order: &CallOff,
        award: Origin,
        open: &mut Vec<Diagnostic>,
    ) -> Result<c::AwardInfo, Diagnostic> {
        let mut info = c::AwardInfo::default();
        for (key, value, slot) in [
            ("CnstStart", &order.start, Some(&mut info.cnst_start)),
            ("CnstEnd", &order.end, Some(&mut info.cnst_end)),
            ("ContrNo", &order.contract_number, Some(&mut info.contr_no)),
            (
                "ContrDate",
                &order.contract_date,
                Some(&mut info.contr_date),
            ),
            ("Date", &order.bill_date, None),
        ] {
            let code = if key == "Date" {
                "phase.bill-date"
            } else {
                "phase.contract"
            };
            let Some(text) = nonempty(value.as_deref()) else {
                if !key.starts_with("Cnst") {
                    open.push(self.error(award, code, &format!("missing X86ZE {key}")));
                }
                continue;
            };
            let valid = if key == "ContrNo" {
                text.chars().count() <= 20
            } else {
                calendar(text)
            };
            if !valid {
                return Err(self.error(award, code, &format!("invalid X86ZE {key}")));
            }
            if let Some(slot) = slot {
                *slot = Some(text.to_owned());
            }
        }
        Ok(info)
    }

    // GAEB 3.2–3.4 §5.3, X86ZE tgCnstSite.
    fn sites(
        &self,
        order: &CallOff,
        award: Origin,
        open: &mut Vec<Diagnostic>,
    ) -> Result<Vec<c::AwardMember>, Diagnostic> {
        if order.sites.is_empty() {
            open.push(self.error(award, "phase.site", "missing X86ZE CnstSite"));
        }
        let mut sites = Vec::new();
        for site in &order.sites {
            let mut address = c::Address::default();
            for (key, value, limit, slot) in [
                ("Name1", &site.name, 40, &mut address.name1),
                ("Street", &site.street, 40, &mut address.street),
                ("PCode", &site.postal_code, 20, &mut address.p_code),
                ("City", &site.city, 40, &mut address.city),
            ] {
                if value.chars().count() > limit {
                    return Err(self.error(
                        award,
                        "phase.site",
                        &format!("invalid CnstSite {key}"),
                    ));
                }
                if value.trim().is_empty() {
                    open.push(self.error(award, "phase.site", &format!("missing CnstSite {key}")));
                } else {
                    *slot = Some(value.clone());
                }
            }
            sites.push(c::AwardMember::CnstSite(Box::new(c::CnstSite {
                address: Some(Box::new(address)),
                ..Default::default()
            })));
        }
        Ok(sites)
    }
}
