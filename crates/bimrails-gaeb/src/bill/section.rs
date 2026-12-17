//! The sections of a bill of quantities: the bill itself and its categories,
//! with what several rules and operations read from them.

use super::entry::{Entry, alternative, token, yes};
use crate::{
    At, Diagnostic,
    generated::central::{self, BoQBodyMember, Element, ItemlistMember},
    locations::Source,
    model::{Origin, Trail},
    pricing::Adjustment,
};

/// The bills of quantities of the family a document belongs to, in document order.
pub(crate) fn bills(root: &central::Root, family: crate::Family) -> Vec<&central::BoQ> {
    use crate::Family;
    let one = match (root, family) {
        (central::Root::GAEB(x), Family::Award) => x.award.as_ref().map(|a| &a.boq),
        (central::Root::GAEB(x), Family::Invoice) => x.invoice.as_ref().map(|i| &i.boq),
        (central::Root::GAEB(x), Family::QtyDeterm) => x.qty_determ.as_ref().map(|q| &q.boq),
        (central::Root::GAEBCost(x), Family::ElementalCosting) => {
            return x
                .elemental_costing
                .as_ref()
                .map_or_else(Vec::new, |costing| costing.boq.iter().collect());
        }
        _ => None,
    };
    one.and_then(|bill| bill.as_deref()).into_iter().collect()
}

/// Whether the first breakdown level of a bill is the lot.
pub(crate) fn has_lots(bill: &central::BoQ) -> bool {
    bill.boq_info
        .as_ref()
        .and_then(|info| info.boq_bkdn.first())
        .and_then(|level| level.type_.as_deref())
        == Some("Lot")
}

/// The categories of a bill body, in document order.
pub(crate) fn categories(
    body: &central::BoQBody,
) -> impl DoubleEndedIterator<Item = &central::BoQCtgy> {
    body.items.iter().filter_map(|m| match m {
        BoQBodyMember::BoQCtgy(c) => Some(&**c),
        _ => None,
    })
}

/// What the bill and the categories above a position state for it.
#[derive(Clone, Copy, Default)]
pub(crate) struct Above {
    // GAEB 3.2 §4.6.2, 3.3/3.4 §4.6.3: a position inside a bill or category
    // marked with CONo is a supplement position.
    pub supplement: bool,
    // GAEB 3.1 §2.7.5.2, 3.2–3.4 §4.5.2: a category above is an alternative
    // that is not chosen.
    pub alternative: bool,
}

/// Visit every position of a bill in document order.
pub(crate) fn positions<'a>(bill: &'a central::BoQ, visit: &mut dyn FnMut(Entry<'a>, Above)) {
    fn below<'a>(
        body: &'a central::BoQBody,
        above: Above,
        visit: &mut dyn FnMut(Entry<'a>, Above),
    ) {
        for member in body.itemlist.iter().flat_map(|list| &list.items) {
            match member {
                ItemlistMember::Item(item) => visit(Entry::Item(item), above),
                ItemlistMember::MarkupItem(item) => visit(Entry::Markup(item), above),
                _ => {}
            }
        }
        for category in categories(body) {
            let above = Above {
                supplement: above.supplement || category.co_no.is_some(),
                alternative: above.alternative
                    || alternative(category.accepted.as_ref(), category.alnb_ser_no.as_ref()),
            };
            if let Some(inner) = &category.boq_body {
                below(inner, above, visit);
            }
        }
    }
    let above = Above {
        supplement: bill.boq_info.as_ref().is_some_and(|i| i.co_no.is_some()),
        alternative: false,
    };
    if let Some(inner) = &bill.boq_body {
        below(inner, above, visit);
    }
}

/// The positions of the bills of a document, in document order.
pub(crate) fn entries(root: &central::Root, family: crate::Family) -> Vec<Entry<'_>> {
    let mut found = Vec::new();
    for bill in bills(root, family) {
        positions(bill, &mut |entry, _| found.push(entry));
    }
    found
}

/// The one adjustment of tgTotals, or `Err` if it states several.
pub(crate) fn adjustment(totals: &central::Totals) -> Result<Option<Adjustment>, ()> {
    match (
        &totals.discount_pcnt,
        &totals.discount_amt,
        &totals.total_lsum,
    ) {
        (None, None, None) => Ok(None),
        (Some(p), None, None) => Ok(Some(Adjustment::Percent(p.clone()))),
        (None, Some(a), None) => Ok(Some(Adjustment::Amount(a.clone()))),
        (None, None, Some(lump)) => Ok(Some(Adjustment::Lump(lump.clone()))),
        _ => Err(()),
    }
}

/// The totals of a bill or category: in `BoQInfo` for the bill.
pub(crate) fn totals(section: Element<'_>) -> Option<&central::Totals> {
    match section {
        Element::BoQ(bill) => bill.boq_info.as_ref()?.totals.as_deref(),
        Element::BoQInfo(info) => info.totals.as_deref(),
        Element::BoQCtgy(category) => category.totals.as_deref(),
        _ => None,
    }
}

/// The ID attribute of an element, if its type has one.
pub(crate) fn id(element: Element<'_>) -> Option<&str> {
    let mut found = None;
    element.attributes(&mut |name, value| {
        if name == "ID" {
            found = Some(value);
        }
    });
    found
}

/// Which of the six unit-price components of a bill have a label.
pub(crate) fn component_labels(info: &central::BoQInfo) -> [bool; 6] {
    [
        info.lbl_up_comp1.is_some(),
        info.lbl_up_comp2.is_some(),
        info.lbl_up_comp3.is_some(),
        info.lbl_up_comp4.is_some(),
        info.lbl_up_comp5.is_some(),
        info.lbl_up_comp6.is_some(),
    ]
}

/// Whether a category is an unselected alternative or not applicable.
pub(crate) fn dropped(category: &central::BoQCtgy) -> bool {
    alternative(category.accepted.as_ref(), category.alnb_ser_no.as_ref())
        || yes(category.not_appl_boq.as_ref())
}

// GAEB 3.1 §2.7.5.2, 3.2–3.4 §4.5.2 and tgBoQCtgy/NotApplBoQ.
pub(crate) fn unselected(trail: &Trail<'_>) -> bool {
    trail.iter().any(|(_, e)| match e {
        Element::BoQCtgy(c) => dropped(c),
        _ => false,
    })
}

// GAEB 3.1 §2.7.2.1, 3.2–3.4 §4.2.1: an OZ has at most five levels including
// the lot and at most 14 characters, so no numbered position lies below more
// than 13 categories. Every position copies its ancestors' parts, so deeper
// nesting would cost memory quadratic in the depth. The bound leaves room for
// the `oz.depth` rule to report moderately over-nested bills.
const MAX_CATEGORY_DEPTH: usize = 16;

/// The `RNoPart` of the categories above the last element of a trail, outermost first.
pub(crate) fn category_parts(
    trail: &Trail<'_>,
    src: Source<'_>,
) -> Result<Vec<String>, Diagnostic> {
    let mut parts = Vec::new();
    for (_, element) in trail {
        if let Element::BoQCtgy(category) = element {
            if parts.len() == MAX_CATEGORY_DEPTH {
                let at = trail.last().map_or(category.at, |(_, e)| e.at());
                return Err(src.error(
                    At::of(at),
                    "gaeb.depth",
                    &format!("more than {MAX_CATEGORY_DEPTH} nested categories"),
                ));
            }
            parts.push(required_part(
                category.r_no_part.as_deref(),
                category.at,
                src,
            )?);
        }
    }
    Ok(parts)
}

pub(crate) fn required_part(
    part: Option<&str>,
    at: Origin,
    src: Source<'_>,
) -> Result<String, Diagnostic> {
    part.map(token)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| src.error(At::of(at), "gaeb.missing", "missing RNoPart"))
}
