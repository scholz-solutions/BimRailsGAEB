//! Collects observations on bill layout, item references and contract details.
//! The rules that judge them live in `crate::rules::structure`.

use super::boq::{self, adjustment, has_lots, markup, token, whole, yes};
use crate::{
    At, Profile,
    generated::central::{self, Element, ItemlistMember, WgChangeMember},
    model::{Trail, walk},
    pricing::Adjustment,
    rules::structure::{Contract, HoldOut, Observation, PHASES, Scope, Structure, TaxBasis},
};
use std::collections::{HashMap, HashSet};

type Observations = Vec<(At, Observation)>;

// An element that carries an ID, with its name and where it starts.
#[derive(Clone, Copy)]
struct Target<'a> {
    name: &'static str,
    element: Element<'a>,
}

impl Target<'_> {
    fn start(self) -> usize {
        self.element.at().start()
    }

    fn item(&self) -> Option<&central::Item> {
        match self.element {
            Element::Item(item) => Some(item),
            _ => None,
        }
    }
}

fn role(item: Option<&central::Item>) -> HoldOut {
    match item.and_then(|n| n.hold_out_type.as_deref()) {
        Some("BaseUseItem") => HoldOut::Base,
        Some("ExtUseItem") => HoldOut::Extension,
        _ => HoldOut::Other,
    }
}

// QU derives from xs:normalizedString, not xs:token.
fn unit(item: Option<&central::Item>) -> Option<String> {
    item?
        .qu
        .as_ref()
        .map(|v| v.replace(['\n', '\r', '\t'], " "))
}

fn sub_number_set(item: &central::Item) -> HashSet<u32> {
    item.sub_descr
        .iter()
        .filter_map(|n| whole(n.sub_d_no.as_ref()))
        .collect()
}

fn reference(
    name: &str,
    at: usize,
    parent: Element<'_>,
    target: Option<Target<'_>>,
) -> Observation {
    let before = target.filter(|n| n.start() < at);
    let parent = match parent {
        Element::Item(item) => Some(item),
        _ => None,
    };
    match name {
        "RefBaseItem" => Observation::HoldOut {
            source: role(parent),
            target: role(target.as_ref().and_then(Target::item)),
            same_unit: unit(parent) == unit(target.as_ref().and_then(Target::item)),
        },
        "RefPerfNo" => Observation::Performance {
            preceding: before.is_some_and(|n| n.name == "PerfDescr"),
        },
        "RefRNo" => Observation::Repetition {
            preceding_base: before
                .as_ref()
                .and_then(Target::item)
                .is_some_and(|n| n.ref_r_no.is_none() && n.ref_descr.as_deref() == Some("Ref")),
            same_unit: parent.and_then(|n| n.qu.as_ref())
                == target
                    .as_ref()
                    .and_then(Target::item)
                    .and_then(|n| n.qu.as_ref()),
            // The numbers refer to the base; unchanged ones are omitted (§4.4.4).
            added_sub: target.as_ref().and_then(Target::item).is_some_and(|base| {
                let base = sub_number_set(base);
                parent.is_some_and(|item| sub_number_set(item).iter().any(|n| !base.contains(n)))
            }),
        },
        _ => Observation::Markup {
            is_item: target.is_some_and(|n| n.name == "Item"),
        },
    }
}

fn surcharge(
    item: &central::MarkupItem,
    previous: Option<&central::MarkupItem>,
) -> (At, Observation) {
    let facts = Observation::Surcharge {
        kind: markup(item.markup_type.as_deref()),
        previous: previous.map(|p| markup(p.markup_type.as_deref())),
        has_list: !item.markup_sub_qty.is_empty(),
    };
    (At::of(item.at), facts)
}

// Each markup item with the markup item right before it, if any.
fn surcharges(list: &central::Itemlist) -> Vec<(At, Observation)> {
    let mut out = Vec::new();
    let mut previous = None;
    for member in &list.items {
        let current = match member {
            ItemlistMember::MarkupItem(item) => Some(&**item),
            _ => None,
        };
        if let Some(item) = current {
            out.push(surcharge(item, previous));
        }
        previous = current;
    }
    out
}

fn lot_links(bill: &central::BoQ, award: Option<&central::Award>, layout: &mut Structure) {
    let wages = award.and_then(|a| a.wg_change.as_deref());
    if bill.lot_grp.is_empty() && wages.is_none() {
        return;
    }
    let ids: HashSet<_> = has_lots(bill)
        .then_some(bill.boq_body.as_deref())
        .flatten()
        .into_iter()
        .flat_map(boq::categories)
        .filter_map(|n| n.id.as_deref().map(token))
        .collect();
    let valid = |link: &central::RefBoQCtgy| {
        link.id_ref
            .as_deref()
            .is_some_and(|id| ids.contains(token(id)))
    };
    let out = &mut layout.observations;
    for group in &bill.lot_grp {
        if ids.is_empty() {
            out.push((At::of(group.at), Observation::LotGroupWithoutLots));
        }
        for link in group.ref_lot_no.iter().filter(|l| !valid(l)) {
            out.push((At::of(link.at), Observation::InvalidLotReference));
        }
    }
    for member in wages.iter().flat_map(|w| &w.items) {
        if let WgChangeMember::RefLotNo(link) = member
            && !valid(link)
        {
            out.push((At::of(link.at), Observation::InvalidLotReference));
        }
    }
}

const COMPONENTS: [&str; 6] = [
    "UPComp1", "UPComp2", "UPComp3", "UPComp4", "UPComp5", "UPComp6",
];

fn missing_labels(
    at: crate::model::Origin,
    components: [&Option<crate::Decimal>; 6],
    labels: [bool; 6],
    declared: bool,
    out: &mut Observations,
) {
    for ((component, name), present) in components.iter().zip(COMPONENTS).zip(labels) {
        if component.is_some() && !present {
            out.push((
                At::child(at, name),
                Observation::MissingComponentLabel { declared },
            ));
        }
    }
}

// GAEB 3.1 §2.8.2.1 allows gaps. NoUPComps counts labels, not the highest index.
pub(super) fn component_labels(info: &central::BoQInfo) -> [bool; 6] {
    [
        info.lbl_up_comp1.is_some(),
        info.lbl_up_comp2.is_some(),
        info.lbl_up_comp3.is_some(),
        info.lbl_up_comp4.is_some(),
        info.lbl_up_comp5.is_some(),
        info.lbl_up_comp6.is_some(),
    ]
}

fn sub_numbers(item: &central::Item, layout: &mut Structure) {
    // §4.4.4: a repetition omits unchanged subdescriptions but keeps their numbers.
    if item.sub_descr.is_empty() || item.ref_r_no.is_some() {
        return;
    }
    for (index, part) in item.sub_descr.iter().enumerate() {
        if let Some(actual) = whole(part.sub_d_no.as_ref()) {
            layout.observations.push((
                At::child(part.at, "SubDNo"),
                Observation::SubNumber {
                    ordinal: index.saturating_add(1),
                    actual,
                },
            ));
        }
    }
}

fn provisional(at: crate::model::Origin, provis: Option<&String>, layout: &mut Structure) {
    match provis.map(String::as_str) {
        Some("WithTotal") => layout.provisional(At::child(at, "Provis"), true),
        Some("WithoutTotal") => layout.provisional(At::child(at, "Provis"), false),
        _ => {}
    }
}

const REFERENCES: [&str; 4] = ["RefItem", "RefRNo", "RefPerfNo", "RefBaseItem"];

// GAEB 3.2–3.4 §4.5.2: an alternative position belongs to the item list that holds it.
fn position_alternative(
    layout: &mut Structure,
    at: crate::model::Origin,
    parent: Option<&(&str, Element<'_>)>,
    [group, series]: [Option<&crate::Decimal>; 2],
) {
    if (group.is_some() || series.is_some())
        && let Some((_, list)) = parent
    {
        layout.alternative(
            At::of(at),
            Scope::Position(list.at().start()),
            whole(group),
            whole(series),
        );
    }
}

// The six unit-price components of an item or a subdescription.
macro_rules! components {
    ($x:expr) => {
        [
            &$x.up_comp1,
            &$x.up_comp2,
            &$x.up_comp3,
            &$x.up_comp4,
            &$x.up_comp5,
            &$x.up_comp6,
        ]
    };
}

// GAEB 3.2–3.4 §4.5.2: an alternative category belongs to its depth.
fn category_alternative(layout: &mut Structure, trail: &Trail<'_>, category: &central::BoQCtgy) {
    let depth = trail
        .iter()
        .filter(|(_, e)| matches!(e, Element::BoQCtgy(_)))
        .count()
        .saturating_sub(1);
    if category.alnb_group_no.is_some() || category.alnb_ser_no.is_some() {
        layout.alternative(
            At::of(category.at),
            Scope::Category(depth),
            whole(category.alnb_group_no.as_ref()),
            whole(category.alnb_ser_no.as_ref()),
        );
    }
}

fn bill_observations(bill: &central::BoQ, award: Option<&central::Award>) -> Observations {
    let mut layout = Structure::default();
    let mut references = vec![];
    let info = bill.boq_info.as_deref();
    let declared = info.and_then(|n| n.no_up_comps.as_ref()?.trim().parse::<usize>().ok());
    let labels = info.map_or([false; 6], component_labels);
    let mut requested = false;
    // GAEB 3.2–3.4 tgBoQInfo: every unit-price component used has a label.
    let mut priced = |layout: &mut Structure, at, parts, breakdown: Option<&String>| {
        missing_labels(
            at,
            parts,
            labels,
            declared.is_some(),
            &mut layout.observations,
        );
        requested |= yes(breakdown);
    };
    walk("BoQ", Element::BoQ(bill), &mut |trail| {
        let Some(&(name, element)) = trail.last() else {
            return;
        };
        let parent = trail.len().checked_sub(2).and_then(|i| trail.get(i));
        match element {
            Element::Item(item) => {
                sub_numbers(item, &mut layout);
                provisional(item.at, item.provis.as_ref(), &mut layout);
                position_alternative(
                    &mut layout,
                    item.at,
                    parent,
                    [item.aln_group_no.as_ref(), item.aln_ser_no.as_ref()],
                );
                let parts = components!(item);
                priced(&mut layout, item.at, parts, item.up_bkdn.as_ref());
            }
            Element::SubDescr(part) => {
                let parts = components!(part);
                priced(&mut layout, part.at, parts, part.up_bkdn.as_ref());
            }
            Element::MarkupItem(item) => {
                provisional(item.at, item.provis.as_ref(), &mut layout);
                position_alternative(
                    &mut layout,
                    item.at,
                    parent,
                    [item.aln_group_no.as_ref(), item.aln_ser_no.as_ref()],
                );
            }
            Element::Itemlist(list) => layout.observations.extend(surcharges(list)),
            Element::BoQCtgy(category) => category_alternative(&mut layout, trail, category),
            Element::PerfDescr(description) => {
                layout.description(At::of(description.at), whole(description.perf_no.as_ref()));
            }
            Element::RefItem(link) if REFERENCES.contains(&name) => {
                if let Some(&(_, owner)) = parent {
                    references.push((name, link, owner));
                }
            }
            _ => {}
        }
    });
    if let Some(info) = info {
        layout.observations.push((
            At::of(info.at),
            Observation::Components {
                declared,
                labels: labels.into_iter().filter(|&set| set).count(),
                requested,
            },
        ));
    }
    resolve(bill, references, &mut layout.observations);
    lot_links(bill, award, &mut layout);
    layout.complete()
}

fn resolve<'a>(
    bill: &'a central::BoQ,
    references: Vec<(&'static str, &'a central::RefItem, Element<'a>)>,
    out: &mut Observations,
) {
    if references.is_empty() {
        return;
    }
    let mut ids = HashMap::new();
    walk("BoQ", Element::BoQ(bill), &mut |trail: &Trail<'a>| {
        if let Some(&(name, element)) = trail.last()
            && let Some(id) = boq::id(element)
        {
            ids.insert(id.trim(), Target { name, element });
        }
    });
    for (name, link, owner) in references {
        let target = link
            .id_ref
            .as_deref()
            .and_then(|id| ids.get(id.trim()))
            .copied();
        out.push((
            At::of(link.at),
            reference(name, link.at.start(), owner, target),
        ));
    }
}

fn labels(info: &central::BoQInfo, out: &mut Observations) {
    for level in &info.boq_bkdn {
        if level.lbl_boq_bkdn.is_some()
            && let Some(part) = super::numbering::level(level)
        {
            out.push((
                At::child(level.at, "LblBoQBkdn"),
                Observation::BreakdownLabel(part.part),
            ));
        }
    }
}

// GAEB 3.2–3.4 X86 restricts tgAwardInfo: it can carry MaintInfo
// and MastAgrInfo but cannot declare SpecialType.
fn declares_type(profile: Profile) -> bool {
    use crate::generated::schemas::Xsd;
    let Some(xsd) = Xsd::ALL
        .into_iter()
        .filter(|x| {
            x.version() == profile.version.as_str()
                && x.namespace() == profile.namespace
                && x.phases().contains(&profile.phase.as_str())
        })
        .max_by_key(|x| x.date())
    else {
        return false;
    };
    // Write an award that declares a type and see whether the XSD keeps it.
    let award = central::Award {
        award_info: Some(Box::new(central::AwardInfo {
            special_type: Some("Maint".to_owned()),
            ..central::AwardInfo::default()
        })),
        ..central::Award::default()
    };
    let root = central::Root::GAEB(central::GAEB {
        award: Some(Box::new(award)),
        ..central::GAEB::default()
    });
    let mut to = crate::model::To::new(xsd);
    let mut w = crate::xml::Writer::new(xsd.namespace(), None);
    xsd.write(&root, &mut to, &mut w);
    !to.lost.iter().any(|l| l.path.ends_with("/SpecialType"))
}

fn contract_details(info: &central::AwardInfo, profile: Profile, out: &mut Observations) {
    let contract = match info.special_type.as_deref() {
        Some("Maint") => Contract::Maintenance,
        Some("MastAgree") => Contract::Framework,
        Some("MastMaintAgree") => Contract::Combined,
        None if (info.maint_info.is_some() || info.mast_agr_info.is_some())
            && declares_type(profile) =>
        {
            Contract::Unspecified
        }
        _ => return,
    };
    if let Some(detail) = &info.maint_info {
        out.push((At::of(detail.at), Observation::Maintenance(contract)));
    }
    if let Some(detail) = &info.mast_agr_info {
        out.push((At::of(detail.at), Observation::Framework(contract)));
    }
}

fn discount(totals: &central::Totals) -> Option<(At, Observation)> {
    let change = adjustment(totals).ok()??;
    if matches!(change, Adjustment::Lump(_)) {
        return None;
    }
    let base = totals.total.as_ref()?;
    let at = if totals.tot_after_disc.is_some() {
        At::child(totals.at, "TotAfterDisc")
    } else {
        At::of(totals.at)
    };
    Some((
        at,
        Observation::discount(base, &change, totals.tot_after_disc.as_ref()),
    ))
}

// Discounts of the bill and its categories, and taxes stated below the lots.
fn totals_observations(bill: &central::BoQ, out: &mut Observations) {
    let lot = has_lots(bill);
    let mut pending = vec![(Element::BoQ(bill), false)];
    while let Some((section, ordinary)) = pending.pop() {
        if let Some(totals) = boq::totals(section) {
            out.extend(discount(totals));
            if ordinary {
                if totals.vat.is_some() {
                    out.push((At::child(totals.at, "VAT"), Observation::CategoryTax));
                }
                if totals.total_gross.is_some() {
                    out.push((At::child(totals.at, "TotalGross"), Observation::CategoryTax));
                }
            }
        }
        let body = match section {
            Element::BoQ(b) => b.boq_body.as_deref(),
            Element::BoQCtgy(c) => c.boq_body.as_deref(),
            _ => None,
        };
        let top = matches!(section, Element::BoQ(_));
        pending.extend(
            body.into_iter()
                .flat_map(boq::categories)
                .rev()
                .map(|category| (Element::BoQCtgy(category), !top || !lot)),
        );
    }
}

// Surcharges whose basis mixes VAT rates (GAEB 3.1 §2.8.2.11).
fn surcharge_rates(bill: &central::BoQ, out: &mut Observations) {
    // ListInSubQty references may cross category boundaries.
    let mut rates = HashMap::new();
    let mut lists = Vec::new();
    walk("BoQ", Element::BoQ(bill), &mut |trail| match trail.last() {
        Some((_, Element::Item(item))) => {
            let rate = item.vat.as_ref().or_else(|| {
                trail
                    .iter()
                    .rev()
                    .find_map(|(_, e)| boq::totals(*e)?.vat.as_ref())
            });
            if let (Some(id), Some(rate)) = (&item.id, rate) {
                rates.insert(token(id), rate);
            }
        }
        Some((_, Element::Itemlist(list))) => lists.push(*list),
        _ => {}
    });
    if rates.len() < 2 {
        return;
    }
    for list in lists {
        let mut basis = TaxBasis::default();
        for node in &list.items {
            match node {
                ItemlistMember::Item(item) => {
                    let vat = item
                        .id
                        .as_deref()
                        .and_then(|id| rates.get(token(id)).copied());
                    basis.item(vat, yes(item.markup_it.as_ref()));
                }
                ItemlistMember::MarkupItem(item) => {
                    let listed = item
                        .markup_sub_qty
                        .iter()
                        .filter_map(|n| n.ref_item.as_ref()?.id_ref.as_deref())
                        .filter_map(|id| rates.get(token(id)).copied());
                    if basis.mixed(&markup(item.markup_type.as_deref()), listed) {
                        out.push((At::of(item.at), Observation::MixedVat));
                    }
                }
                _ => {}
            }
        }
    }
}

pub(super) fn observe(root: &central::Root, profile: Profile) -> Observations {
    let mut out = vec![];
    let award = root.gaeb().and_then(|g| g.award.as_deref());
    if let Some(info) = award.and_then(|a| a.award_info.as_deref()) {
        contract_details(info, profile, &mut out);
    }
    let family = profile.family.as_str();
    let mut bills = Vec::new();
    let (name, element) = root.element();
    walk(name, element, &mut |trail| {
        if let [_, (owner, _), (_, Element::BoQ(bill))] = trail
            && *owner == family
        {
            bills.push(*bill);
        }
    });
    for bill in bills {
        if profile.family != crate::Family::Award {
            let mut links = Vec::new();
            walk("BoQ", Element::BoQ(bill), &mut |trail| {
                if let [.., (_, owner), ("RefBaseItem", Element::RefItem(link))] = trail {
                    links.push(("RefBaseItem", *link, *owner));
                }
            });
            resolve(bill, links, &mut out);
            continue;
        }
        if let Some(info) = &bill.boq_info {
            labels(info, &mut out);
        }
        let start = out.len();
        if profile.phase == "84" {
            // An X84 carries lot groups, and in 3.1 the price components too.
            out.extend(bill_observations(bill, award).into_iter().filter(|(_, v)| {
                matches!(
                    v,
                    Observation::Components { .. } | Observation::InvalidLotReference
                )
            }));
        }
        // The general 3.1 Award schema permits markup types even in X84.
        if profile.phase == "84" && profile.version.translator().bill.bid.general_markup {
            walk("BoQ", Element::BoQ(bill), &mut |trail| {
                if let Some((_, Element::Itemlist(list))) = trail.last() {
                    out.extend(surcharges(list));
                }
            });
        } else if PHASES.contains(&profile.phase.as_str()) {
            out.extend(bill_observations(bill, award));
        }
        if crate::rules::ORDINARY_BILLS.contains(&profile.phase.as_str()) {
            totals_observations(bill, &mut out);
            if out
                .iter()
                .skip(start)
                .any(|(_, v)| matches!(v, Observation::Surcharge { .. }))
            {
                surcharge_rates(bill, &mut out);
            }
        }
    }
    out
}
