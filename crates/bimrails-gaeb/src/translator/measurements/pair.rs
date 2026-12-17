//! Reads takeoff entries from X31 or a bill and checks an X31 against its source bill by OZ.

use super::{Diagnostic, Document, Edition, Profile, Sequence, entry, items};
use crate::Phase;
use crate::{
    At,
    generated::central::{self, Element},
    measurement::{QtyDeterm, bill, method, pair},
    rules::numbering::{breakdown, level},
    transition,
    translator::Source,
};
use std::collections::BTreeMap;

// The key of a catalog assignment of a takeoff row: the row and the fields in
// document order, so that X31 and its bill compare by content.
pub(super) fn assignment(row: &str, field: &central::CtlgAssign) -> String {
    let mut key = format!("{row}\0CtlgAssign\0");
    for (name, value) in [("CtlgID", &field.ctlg_id), ("CtlgCode", &field.ctlg_code)] {
        if let Some(value) = value {
            key.push('\0');
            key.push_str(name);
            key.push('\0');
            key.push_str(value);
        }
    }
    // GAEB 3.3/2021 §7.4.3, 3.3/2023 and 3.4 §7.5.3, tgCtlgAssignQuantity.
    // The same decimal can denote a percentage or an absolute quantity.
    if let Some(quantity) = &field.quantity {
        key.push_str("\0Quantity\0");
        if let Some(kind) = &quantity.type_ {
            key.push_str(kind);
            key.push('\0');
        }
        if let Some(number) = &quantity.value {
            key.push_str(&number.value().normalized().to_string());
        }
    }
    key
}

// The key of a BVBS explanation of a takeoff row.
pub(super) fn explained(row: &str, value: &str) -> String {
    format!("{row}\0Explanation\0{value}")
}

// The breakdown declarations of a bill: in BoQInfo, or in the BoQ of an X31.
fn declarations(bill: &central::BoQ) -> &[central::BoQBkdn] {
    match &bill.boq_info {
        Some(info) => &info.boq_bkdn,
        None => &bill.boq_bkdn,
    }
}

fn field(node: &central::BoQBkdn, name: &str) -> Option<String> {
    match name {
        "Type" => node.type_.clone(),
        "Length" => node.length.as_ref().map(|n| {
            let value = n.lexical();
            value
                .trim()
                .parse::<u8>()
                .map_or_else(|_| value.to_owned(), |n| n.to_string())
        }),
        "Num" => node.num.clone(),
        "Alignment" => node.alignment.clone(),
        _ => None,
    }
}

fn present(node: &central::BoQBkdn, name: &str) -> bool {
    match name {
        "Type" => node.type_.is_some(),
        "Length" => node.length.is_some(),
        "Num" => node.num.is_some(),
        "Alignment" => node.alignment.is_some(),
        _ => false,
    }
}

// Preserve field-level diagnostics even when a declaration cannot be projected.
fn unparsed_changes(
    source: &central::Root,
    profile: Profile,
    reply: &central::Root,
    reply_profile: Profile,
) -> Vec<[bool; 4]> {
    let (Some((_, a)), Some((_, b))) = (
        bill(source, profile.family),
        bill(reply, reply_profile.family),
    ) else {
        return vec![];
    };
    declarations(a)
        .iter()
        .zip(declarations(b))
        .map(|(a, b)| pair::LEVEL_FIELDS.map(|name| field(a, name) != field(b, name)))
        .collect()
}

fn offsets(node: &central::BoQBkdn) -> [At; 4] {
    pair::LEVEL_FIELDS.map(|name| {
        if present(node, name) {
            At::child(node.at, name)
        } else {
            At::of(node.at)
        }
    })
}

fn group_parts(
    group: Element<'_>,
) -> (
    Option<&central::OWN>,
    Option<&central::AwardInfo>,
    Option<&central::PrjInfo>,
) {
    match group {
        Element::Award(x) => (x.own.as_deref(), x.award_info.as_deref(), None),
        Element::Invoice(x) => (x.own.as_deref(), None, None),
        Element::QtyDetermination(x) => (x.own.as_deref(), None, x.prj_info.as_deref()),
        _ => (None, None, None),
    }
}

// The fields an X31 repeats from its bill (RefPrjName, RefPrjID, RefBoQName,
// RefBoQID, AwardNo), under their X31 names.
fn references(
    root: &central::Root,
    group: Element<'_>,
    boq: &central::BoQ,
    standalone: bool,
) -> crate::measurement::Fields {
    let (own, award_info, own_project) = group_parts(group);
    let project = if standalone {
        own_project
    } else {
        match root {
            central::Root::GAEB(g) => g.prj_info.as_deref(),
            central::Root::GAEBCost(_) => None,
        }
    };
    let mut references = BTreeMap::new();
    let mut put = |name: &'static str, origin, child: &'static str, value: Option<&String>| {
        if let Some(value) = value {
            references.insert(name, (At::child(origin, child), value.clone()));
        }
    };
    match (project, standalone) {
        (Some(p), true) => {
            put("RefPrjName", p.at, "RefPrjName", p.ref_prj_name.as_ref());
            put("RefPrjID", p.at, "RefPrjID", p.ref_prj_id.as_ref());
        }
        (Some(p), false) => {
            put("RefPrjName", p.at, "NamePrj", p.name_prj.as_ref());
            put("RefPrjID", p.at, "PrjID", p.prj_id.as_ref());
        }
        (None, _) => {}
    }
    if standalone {
        put(
            "RefBoQName",
            boq.at,
            "RefBoQName",
            boq.ref_boq_name.as_ref(),
        );
        put("RefBoQID", boq.at, "RefBoQID", boq.ref_boq_id.as_ref());
    } else {
        if let Some(info) = &boq.boq_info {
            put("RefBoQName", info.at, "Name", info.name.as_ref());
        }
        if let Some(info) = award_info {
            put("RefBoQID", info.at, "BoQID", info.boq_id.as_ref());
        }
    }
    if let Some(own) = own {
        put("AwardNo", own.at, "AwardNo", own.award_no.as_ref());
    }
    references
}

pub(super) fn read(
    root: &central::Root,
    profile: Profile,
    embedded_only: bool,
    src: Source<'_>,
) -> Result<QtyDeterm, Diagnostic> {
    let (group, boq) = bill(root, profile.family).ok_or_else(|| {
        let (_, element) = root.element();
        src.error(At::of(element.at()), "gaeb.missing", "missing BoQ")
    })?;
    let standalone = profile.phase == Phase::X31;
    if !standalone && boq.boq_info.is_none() {
        return Err(src.error(At::of(boq.at), "gaeb.missing", "missing BoQInfo"));
    }
    let references = references(root, group, boq, standalone);
    // GAEB 3.2–3.4 §§7.1, 7.2.1, 7.5.2. Embedded methods belong to BoQInfo.
    let (info, method) = method(group, boq);
    let edition = method.and_then(|m| Edition::of(m));
    let levels = breakdown(declarations(boq), profile);
    let fallback: Vec<_>;
    let sequence = if edition == Some(Edition::Reb1979) {
        let order = if let Some(levels) = &levels {
            levels
        } else {
            fallback = declarations(boq).iter().filter_map(level).collect();
            &fallback
        };
        Sequence::new(order)
    } else {
        None
    };
    let entries = items(boq)
        .into_iter()
        .filter(|(_, item)| !embedded_only || item.qty_determ.is_some())
        .map(|(trail, item)| entry(&trail, item, sequence.as_ref(), src))
        .collect::<Result<_, _>>()?;
    Ok(QtyDeterm {
        at: boq.at.start(),
        references,
        info_at: info.start(),
        method_at: method.map(|_| At::child(info, "MethodDescription")),
        edition,
        levels,
        level_offsets: declarations(boq).iter().map(offsets).collect(),
        entries,
    })
}

impl<T: crate::TakeoffSource> crate::Translated<'_, T> {
    /// Check X31 against the source LV and any embedded takeoff data by complete OZ.
    ///
    /// # Errors
    /// Requires readable bills of the same version and an X31 response.
    pub fn check_measurements(&self, reply: &Document) -> Result<Vec<Diagnostic>, crate::Error> {
        let source = self.source.identified()?;
        let target = reply.identified()?;
        if source.version != target.version
            || target.phase != Phase::X31
            || transition::find(source.phase, target.phase).is_none()
        {
            return Err(Diagnostic::unlocated(
                "gaeb.phase",
                "expected an LV and X31 of the same version",
            )
            .into());
        }
        let missing = || Diagnostic::unlocated("gaeb.identity", "no central model");
        let root = self.source.central().ok_or_else(missing)?;
        let bill = super::project(root, source, self.source.source())?;
        let reply_root = reply.central().ok_or_else(missing)?;
        let response = super::project(reply_root, target, reply.source())?;
        let unparsed = if bill.levels.is_some() && response.levels.is_some() {
            vec![]
        } else {
            unparsed_changes(root, source, reply_root, target)
        };
        let issues = reply.report(pair::check(&bill, &response, unparsed));
        Ok(Document::with_header(issues, reply, &[self.source]))
    }
}
