//! Rules on how items, categories and references within one bill relate to each other.
//! `check` walks each bill of the document: `Layout` pairs alternative groups across the
//! bill, `resolve` finds the element each reference names, and `TaxBasis` finds surcharges
//! over items with mixed VAT rates.
use super::{Findings, Rule, generated};
use crate::{
    At, Decimal, Phase, Profile,
    bill::{
        Markup,
        entry::{markup, token, whole, yes},
        section::{self, adjustment, bills, categories, component_labels, has_lots},
    },
    generated::central::{self, Element, ItemlistMember, WgChangeMember},
    model::{Origin, Trail, walk},
    pricing::Adjustment,
};
use std::collections::{HashMap, HashSet};

use super::generated::STRUCTURE_PHASES as PHASES;

#[derive(PartialEq, Eq)]
enum HoldOut {
    Base,
    Extension,
    Other,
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

/// An item that names another item of its bill, with the item it names.
struct Reference<'a> {
    item: Option<&'a central::Item>,
    target: Option<&'a central::Item>,
    // Whether the named item comes before the reference.
    preceding: bool,
}

impl Reference<'_> {
    /// The rules on `RefBaseItem`.
    const BASE: [Rule<Self>; 2] = [
        Rule {
            meta: &generated::REF_BASE_USE,
            violated: |r| role(r.target) != HoldOut::Base || role(r.item) == role(r.target),
        },
        Rule {
            meta: &generated::REF_USE_UNIT,
            violated: |r| {
                role(r.item) == HoldOut::Extension
                    && role(r.target) == HoldOut::Base
                    && unit(r.item) != unit(r.target)
            },
        },
    ];

    /// The rules on `RefRNo`.
    const REPETITION: [Rule<Self>; 2] = [
        Rule {
            meta: &generated::REF_REPETITION,
            violated: |r| {
                let base = r.preceding
                    && r.target.is_some_and(|n| {
                        n.ref_r_no.is_none() && n.ref_descr.as_deref() == Some("Ref")
                    });
                !base || r.item.and_then(|n| n.qu.as_ref()) != r.target.and_then(|n| n.qu.as_ref())
            },
        },
        // The numbers refer to the base; unchanged ones are omitted (§4.4.4).
        Rule {
            meta: &generated::REF_REPETITION_SUB,
            violated: |r| {
                r.target.zip(r.item).is_some_and(|(base, item)| {
                    let base = sub_number_set(base);
                    sub_number_set(item).iter().any(|n| !base.contains(n))
                })
            },
        },
    ];
}

/// A markup item with the markup item right before it in its item list.
struct Surcharge<'a> {
    item: &'a central::MarkupItem,
    previous: Option<&'a central::MarkupItem>,
}

impl Surcharge<'_> {
    const RULES: [Rule<Self>; 2] = [
        Rule {
            meta: &generated::MARKUP_LIST,
            violated: |s| match kind(s.item) {
                Markup::Listed => s.item.markup_sub_qty.is_empty(),
                Markup::All | Markup::Marked => !s.item.markup_sub_qty.is_empty(),
                Markup::Other => false,
            },
        },
        Rule {
            meta: &generated::MARKUP_GROUP,
            violated: |s| {
                matches!(
                    (kind(s.item), s.previous.map(kind)),
                    (Markup::All, Some(Markup::Marked)) | (Markup::Marked, Some(Markup::All))
                )
            },
        },
    ];
}

fn kind(item: &central::MarkupItem) -> Markup {
    markup(item.markup_type.as_deref())
}

// Each markup item with the markup item right before it, if any. Returns
// whether the list has a markup item.
fn surcharges(list: &central::Itemlist, out: &mut Findings) -> bool {
    let mut found = false;
    let mut previous = None;
    for member in &list.items {
        let current = match member {
            ItemlistMember::MarkupItem(item) => Some(&**item),
            _ => None,
        };
        if let Some(item) = current {
            found = true;
            out.check(
                &Surcharge::RULES,
                At::of(item.at),
                &Surcharge { item, previous },
            );
        }
        previous = current;
    }
    found
}

// A reference by the element that holds it.
#[derive(Clone, Copy)]
enum Link {
    Base,
    Repetition,
    Performance,
    Markup,
}

impl Link {
    // tgRefItem has no other names in an XSD.
    fn named(name: &str) -> Self {
        match name {
            "RefBaseItem" => Self::Base,
            "RefRNo" => Self::Repetition,
            "RefPerfNo" => Self::Performance,
            _ => Self::Markup,
        }
    }
}

// A reference with the element that holds it.
type Held<'a> = (Link, &'a central::RefItem, Element<'a>);

// Judge each reference with the element of the bill whose ID it names.
fn resolve<'a>(bill: &'a central::BoQ, references: Vec<Held<'a>>, out: &mut Findings) {
    if references.is_empty() {
        return;
    }
    let mut ids = HashMap::new();
    walk("BoQ", Element::BoQ(bill), &mut |trail: &Trail<'a>| {
        if let Some(&(name, element)) = trail.last()
            && let Some(id) = section::id(element)
        {
            ids.insert(id.trim(), (name, element));
        }
    });
    let item = |element| match element {
        Element::Item(item) => Some(item),
        _ => None,
    };
    for (link, reference, owner) in references {
        let at = At::of(reference.at);
        let target = reference
            .id_ref
            .as_deref()
            .and_then(|id| ids.get(id.trim()))
            .copied();
        let preceding = target.is_some_and(|(_, e)| e.at().start() < reference.at.start());
        let subject = Reference {
            item: item(owner),
            target: target.and_then(|(_, e)| item(e)),
            preceding,
        };
        match link {
            Link::Base => out.check(&Reference::BASE, at, &subject),
            Link::Repetition => out.check(&Reference::REPETITION, at, &subject),
            Link::Performance => {
                if !(preceding && matches!(target, Some((_, Element::PerfDescr(_))))) {
                    out.report(at, &generated::REF_PERFORMANCE);
                }
            }
            // An AddItem has the type of an item and is none.
            Link::Markup => {
                if target.is_none_or(|(name, _)| name != "Item") {
                    out.report(at, &generated::REF_ITEM);
                }
            }
        }
    }
}

// Of the rules on lots, only the one on references covers an X84.
fn lot_links(bill: &central::BoQ, award: Option<&central::Award>, out: &mut Findings) {
    let wages = award.and_then(|a| a.wg_change.as_deref());
    if bill.lot_grp.is_empty() && wages.is_none() {
        return;
    }
    let ids: HashSet<_> = has_lots(bill)
        .then_some(bill.boq_body.as_deref())
        .flatten()
        .into_iter()
        .flat_map(categories)
        .filter_map(|n| n.id.as_deref().map(token))
        .collect();
    let valid = |link: &central::RefBoQCtgy| {
        link.id_ref
            .as_deref()
            .is_some_and(|id| ids.contains(token(id)))
    };
    for group in &bill.lot_grp {
        if ids.is_empty() {
            out.report(At::of(group.at), &generated::OZ_LOT_GROUP);
        }
        for link in group.ref_lot_no.iter().filter(|l| !valid(l)) {
            out.report(At::of(link.at), &generated::REF_LOT);
        }
    }
    for member in wages.iter().flat_map(|w| &w.items) {
        if let WgChangeMember::RefLotNo(link) = member
            && !valid(link)
        {
            out.report(At::of(link.at), &generated::REF_LOT);
        }
    }
}

const COMPONENTS: [&str; 6] = [
    "UPComp1", "UPComp2", "UPComp3", "UPComp4", "UPComp5", "UPComp6",
];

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

/// What a bill declares on unit-price components (GAEB 3.1 §2.8.2.1 allows
/// gaps: `NoUPComps` counts labels, not the highest index).
struct Breakdown<'a> {
    info: Option<&'a central::BoQInfo>,
    declared: Option<usize>,
    labels: [bool; 6],
    // Whether a position asks for the breakdown of its price.
    requested: bool,
}

impl<'a> Breakdown<'a> {
    fn of(bill: &'a central::BoQ) -> Self {
        let info = bill.boq_info.as_deref();
        Self {
            info,
            declared: info.and_then(|n| n.no_up_comps.as_ref()?.trim().parse().ok()),
            labels: info.map_or([false; 6], component_labels),
            requested: false,
        }
    }

    // GAEB 3.2–3.4 tgBoQInfo: every unit-price component used has a label.
    // X84 carries the prices alone. Its component labels belong to the X83.
    fn priced(
        &mut self,
        at: Origin,
        components: [&Option<Decimal>; 6],
        breakdown: Option<&String>,
        out: &mut Findings,
    ) {
        self.requested |= yes(breakdown);
        for ((component, name), present) in components.iter().zip(COMPONENTS).zip(self.labels) {
            if component.is_some() && !present {
                if self.declared.is_some() {
                    out.report(At::child(at, name), &generated::ITEM_COMPONENT_LABEL);
                }
                out.report(At::child(at, name), &generated::ITEM_COMPONENT_LABEL_TYPE);
            }
        }
    }

    fn count(&self, out: &mut Findings) {
        let Some(info) = self.info else {
            return;
        };
        let labels = self.labels.into_iter().filter(|&set| set).count();
        if self.declared.unwrap_or_default() != labels
            || (self.requested && self.declared.is_none())
        {
            out.report(At::of(info.at), &generated::BOQ_COMPONENTS_V31);
            out.report(At::of(info.at), &generated::BOQ_COMPONENTS);
        }
    }
}

fn sub_numbers(item: &central::Item, out: &mut Findings) {
    // §4.4.4: a repetition omits unchanged subdescriptions but keeps their numbers.
    if item.sub_descr.is_empty() || item.ref_r_no.is_some() {
        return;
    }
    for (index, part) in item.sub_descr.iter().enumerate() {
        if whole::<usize>(part.sub_d_no.as_ref()).is_some_and(|n| n != index.saturating_add(1)) {
            out.report(At::child(part.at, "SubDNo"), &generated::ITEM_SUB_NUMBER);
        }
    }
}

#[derive(Eq, PartialEq, Hash)]
enum Scope {
    Position(usize),
    Category(usize),
}

#[derive(Default)]
struct Group {
    bases: Vec<At>,
    paired: bool,
}

/// What a walk over a bill remembers to judge an element by those before it.
#[derive(Default)]
struct Layout {
    groups: HashMap<(Scope, u16), Group>,
    descriptions: HashSet<u32>,
    provisional_total: Option<bool>,
}

impl Layout {
    fn alternative(
        &mut self,
        at: Origin,
        scope: Scope,
        [group, series]: [Option<&Decimal>; 2],
        out: &mut Findings,
    ) {
        let (Some(n), Some(serial)) = (whole(group), whole::<u8>(series)) else {
            return;
        };
        let members = self.groups.entry((scope, n)).or_default();
        if serial == 0 && members.paired || serial != 0 && members.bases.is_empty() {
            out.report(At::of(at), &generated::OZ_ALTERNATIVE_ORDER);
        }
        if serial == 0 {
            members.bases.push(At::of(at));
        } else {
            members.paired = true;
        }
    }

    // GAEB 3.2–3.4 §4.5.2: an alternative position belongs to the item list that holds it.
    fn position_alternative(
        &mut self,
        at: Origin,
        list: Option<Element<'_>>,
        numbers: [Option<&Decimal>; 2],
        out: &mut Findings,
    ) {
        if numbers.iter().any(Option::is_some)
            && let Some(list) = list
        {
            self.alternative(at, Scope::Position(list.at().start()), numbers, out);
        }
    }

    // GAEB 3.2–3.4 §4.5.2: an alternative category belongs to its depth.
    fn category_alternative(
        &mut self,
        trail: &Trail<'_>,
        category: &central::BoQCtgy,
        out: &mut Findings,
    ) {
        let depth = trail
            .iter()
            .filter(|(_, e)| matches!(e, Element::BoQCtgy(_)))
            .count()
            .saturating_sub(1);
        let numbers = [
            category.alnb_group_no.as_ref(),
            category.alnb_ser_no.as_ref(),
        ];
        if numbers.iter().any(Option::is_some) {
            self.alternative(category.at, Scope::Category(depth), numbers, out);
        }
    }

    fn provisional(&mut self, at: Origin, provis: Option<&str>, out: &mut Findings) {
        let total = match provis {
            Some("WithTotal") => true,
            Some("WithoutTotal") => false,
            _ => return,
        };
        if *self.provisional_total.get_or_insert(total) != total {
            out.report(At::child(at, "Provis"), &generated::BILL_PROVISIONAL_TOTAL);
        }
    }

    fn description(&mut self, description: &central::PerfDescr, out: &mut Findings) {
        let number = whole::<u32>(description.perf_no.as_ref());
        if number.is_some_and(|n| !self.descriptions.insert(n)) {
            out.report(At::of(description.at), &generated::REF_PERFORMANCE);
        }
    }

    // A base without a variant in its group.
    fn complete(self, out: &mut Findings) {
        for at in self
            .groups
            .into_values()
            .filter(|g| !g.paired)
            .flat_map(|g| g.bases)
        {
            out.report(at, &generated::OZ_ALTERNATIVE_MISSING);
        }
    }
}

// Everything that is judged within one bill, in document order. Returns
// whether the bill has a markup item.
fn whole_bill<'a>(
    bill: &'a central::BoQ,
    award: Option<&central::Award>,
    out: &mut Findings,
) -> bool {
    let start = out.len();
    let mut layout = Layout::default();
    let mut breakdown = Breakdown::of(bill);
    let mut references = vec![];
    let mut surcharged = false;
    walk("BoQ", Element::BoQ(bill), &mut |trail: &Trail<'a>| {
        let Some(&(name, element)) = trail.last() else {
            return;
        };
        let parent = trail
            .len()
            .checked_sub(2)
            .and_then(|i| trail.get(i))
            .map(|&(_, e)| e);
        match element {
            Element::Item(item) => {
                sub_numbers(item, out);
                layout.provisional(item.at, item.provis.as_deref(), out);
                let numbers = [item.aln_group_no.as_ref(), item.aln_ser_no.as_ref()];
                layout.position_alternative(item.at, parent, numbers, out);
                breakdown.priced(item.at, components!(item), item.up_bkdn.as_ref(), out);
            }
            Element::SubDescr(part) => {
                breakdown.priced(part.at, components!(part), part.up_bkdn.as_ref(), out);
            }
            Element::MarkupItem(item) => {
                layout.provisional(item.at, item.provis.as_deref(), out);
                let numbers = [item.aln_group_no.as_ref(), item.aln_ser_no.as_ref()];
                layout.position_alternative(item.at, parent, numbers, out);
            }
            Element::Itemlist(list) => surcharged |= surcharges(list, out),
            Element::BoQCtgy(category) => layout.category_alternative(trail, category, out),
            Element::PerfDescr(description) => layout.description(description, out),
            Element::RefItem(link) => {
                if let Some(owner) = parent {
                    references.push((Link::named(name), link, owner));
                }
            }
            _ => {}
        }
    });
    breakdown.count(out);
    resolve(bill, references, out);
    lot_links(bill, award, out);
    layout.complete(out);
    out.sort_from(start);
    surcharged
}

// An X84 carries lot groups, and in 3.1 the price components too.
fn bid(bill: &central::BoQ, award: Option<&central::Award>, out: &mut Findings) {
    let start = out.len();
    let mut breakdown = Breakdown::of(bill);
    walk("BoQ", Element::BoQ(bill), &mut |trail| match trail.last() {
        Some((_, Element::Item(item))) => breakdown.requested |= yes(item.up_bkdn.as_ref()),
        Some((_, Element::SubDescr(part))) => breakdown.requested |= yes(part.up_bkdn.as_ref()),
        _ => {}
    });
    breakdown.count(out);
    lot_links(bill, award, out);
    out.sort_from(start);
}

fn labels(info: &central::BoQInfo, out: &mut Findings) {
    for level in &info.boq_bkdn {
        if level.lbl_boq_bkdn.is_some()
            && super::numbering::level(level).is_some_and(|l| !l.part.allows_label())
        {
            out.report(At::child(level.at, "LblBoQBkdn"), &generated::BOQ_LABEL);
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
                && profile.phase.of(*x)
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
    let mut root = central::Root::GAEB(central::GAEB {
        award: Some(Box::new(award)),
        ..central::GAEB::default()
    });
    let mut to = crate::model::To::new(xsd);
    let mut w = crate::xml::Writer::new(xsd.namespace(), None);
    xsd.write(&mut root, &mut to, &mut w);
    !to.lost.iter().any(|l| l.path.ends_with("/SpecialType"))
}

fn contract_details(info: &central::AwardInfo, profile: Profile, out: &mut Findings) {
    let (maintenance, framework) = match info.special_type.as_deref() {
        Some("Maint") => (true, false),
        Some("MastAgree") => (false, true),
        Some("MastMaintAgree") => (true, true),
        None if (info.maint_info.is_some() || info.mast_agr_info.is_some())
            && declares_type(profile) =>
        {
            (false, false)
        }
        _ => return,
    };
    if let Some(detail) = &info.maint_info
        && !maintenance
    {
        out.report(At::of(detail.at), &generated::AWARD_MAINTENANCE);
    }
    if let Some(detail) = &info.mast_agr_info
        && !framework
    {
        out.report(At::of(detail.at), &generated::AWARD_FRAMEWORK);
    }
}

fn discount(totals: &central::Totals, out: &mut Findings) {
    let Ok(Some(change)) = adjustment(totals) else {
        return;
    };
    let Some(base) = totals
        .total
        .as_ref()
        .filter(|_| !matches!(change, Adjustment::Lump(_)))
    else {
        return;
    };
    let net = totals.tot_after_disc.as_ref();
    if net.is_none_or(|v| v.value() != &change.apply(base.value())) {
        let at = if net.is_some() {
            At::child(totals.at, "TotAfterDisc")
        } else {
            At::of(totals.at)
        };
        out.report(at, &generated::TOTAL_DISCOUNT);
    }
}

// Discounts of the bill and its categories, and taxes stated below the lots.
fn totals(bill: &central::BoQ, out: &mut Findings) {
    let lot = has_lots(bill);
    let mut pending = vec![(Element::BoQ(bill), false)];
    while let Some((part, ordinary)) = pending.pop() {
        if let Some(stated) = section::totals(part) {
            discount(stated, out);
            if ordinary {
                if stated.vat.is_some() {
                    out.report(At::child(stated.at, "VAT"), &generated::TOTAL_CATEGORY_TAX);
                }
                if stated.total_gross.is_some() {
                    out.report(
                        At::child(stated.at, "TotalGross"),
                        &generated::TOTAL_CATEGORY_TAX,
                    );
                }
            }
        }
        let body = match part {
            Element::BoQ(b) => b.boq_body.as_deref(),
            Element::BoQCtgy(c) => c.boq_body.as_deref(),
            _ => None,
        };
        let top = matches!(part, Element::BoQ(_));
        pending.extend(
            body.into_iter()
                .flat_map(categories)
                .rev()
                .map(|category| (Element::BoQCtgy(category), !top || !lot)),
        );
    }
}

#[derive(Default)]
struct Rates<'a> {
    first: Option<&'a Decimal>,
    mixed: bool,
}

impl<'a> Rates<'a> {
    fn add(&mut self, rate: &'a Decimal) {
        self.mixed |= self.first.get_or_insert(rate).value() != rate.value();
    }
}

#[derive(Default)]
struct TaxBasis<'a> {
    all: Rates<'a>,
    marked: Rates<'a>,
    after_markup: bool,
}

impl<'a> TaxBasis<'a> {
    // GAEB 3.1 §2.8.2.11: consecutive surcharges refer to the same group.
    fn item(&mut self, rate: Option<&'a Decimal>, marked: bool) {
        if self.after_markup {
            *self = Self::default();
        }
        if let Some(rate) = rate {
            self.all.add(rate);
            if marked {
                self.marked.add(rate);
            }
        }
    }

    fn mixed(&mut self, kind: &Markup, listed: impl Iterator<Item = &'a Decimal>) -> bool {
        self.after_markup = true;
        match kind {
            Markup::All => self.all.mixed,
            Markup::Marked => self.marked.mixed,
            Markup::Listed => {
                let mut rates = Rates::default();
                for rate in listed {
                    rates.add(rate);
                }
                rates.mixed
            }
            Markup::Other => false,
        }
    }
}

// Surcharges whose basis mixes VAT rates (GAEB 3.1 §2.8.2.11).
fn surcharge_rates(bill: &central::BoQ, out: &mut Findings) {
    // ListInSubQty references may cross category boundaries.
    let mut rates = HashMap::new();
    let mut lists = Vec::new();
    walk("BoQ", Element::BoQ(bill), &mut |trail| match trail.last() {
        Some((_, Element::Item(item))) => {
            let rate = item.vat.as_ref().or_else(|| {
                trail
                    .iter()
                    .rev()
                    .find_map(|(_, e)| section::totals(*e)?.vat.as_ref())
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
                    if basis.mixed(&kind(item), listed) {
                        out.report(At::of(item.at), &generated::MARKUP_VAT);
                    }
                }
                _ => {}
            }
        }
    }
}

// The bill of an award: what applies depends on its phase.
fn award_bill(
    bill: &central::BoQ,
    award: Option<&central::Award>,
    profile: Profile,
    out: &mut Findings,
) {
    if let Some(info) = &bill.boq_info {
        labels(info, out);
    }
    let bid_phase = profile.phase == Phase::X84;
    if bid_phase {
        bid(bill, award, out);
    }
    let mut surcharged = false;
    // The general 3.1 Award schema permits markup types even in X84.
    if bid_phase && profile.version.translator().bill.bid.general_markup {
        walk("BoQ", Element::BoQ(bill), &mut |trail| {
            if let Some((_, Element::Itemlist(list))) = trail.last() {
                surcharged |= surcharges(list, out);
            }
        });
    } else if PHASES.contains(&profile.phase) {
        surcharged = whole_bill(bill, award, out);
    }
    if super::ORDINARY_BILLS.contains(&profile.phase) {
        totals(bill, out);
        if surcharged {
            surcharge_rates(bill, out);
        }
    }
}

pub(super) fn check(root: &central::Root, profile: Profile, out: &mut Findings) {
    let award = root.gaeb().and_then(|g| g.award.as_deref());
    if let Some(info) = award.and_then(|a| a.award_info.as_deref()) {
        contract_details(info, profile, out);
    }
    for bill in bills(root, profile.family) {
        if profile.family == crate::Family::Award {
            award_bill(bill, award, profile, out);
            continue;
        }
        // Other bills state base items for extensions and nothing else of this group.
        let mut links = Vec::new();
        walk("BoQ", Element::BoQ(bill), &mut |trail| {
            if let [.., (_, owner), ("RefBaseItem", Element::RefItem(link))] = trail {
                links.push((Link::Base, *link, *owner));
            }
        });
        resolve(bill, links, out);
    }
}
