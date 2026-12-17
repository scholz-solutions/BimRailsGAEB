//! Reads bills of quantities from the central model: the facts that several
//! projections share, such as markup kinds, adjustments and VAT rates.

use super::Source;
pub(crate) use crate::bill::entry::{Entry, Facts, markup, token, whole, yes};
use crate::{
    At, Decimal, Diagnostic, PositionNumber,
    generated::central::{self, BoQBodyMember, Element},
    model::{Origin, Trail, walk},
    pricing::Adjustment,
    rules::ObservedItem,
};

/// Whether the first breakdown level of a bill is the lot.
pub(super) fn has_lots(bill: &central::BoQ) -> bool {
    bill.boq_info
        .as_ref()
        .and_then(|info| info.boq_bkdn.first())
        .and_then(|level| level.type_.as_deref())
        == Some("Lot")
}

/// The categories of a bill body, in document order.
pub(super) fn categories(
    body: &central::BoQBody,
) -> impl DoubleEndedIterator<Item = &central::BoQCtgy> {
    body.items.iter().filter_map(|m| match m {
        BoQBodyMember::BoQCtgy(c) => Some(&**c),
        _ => None,
    })
}

/// The one adjustment of tgTotals, or `Err` if it states several.
pub(super) fn adjustment(totals: &central::Totals) -> Result<Option<Adjustment>, ()> {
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
pub(super) fn totals(section: Element<'_>) -> Option<&central::Totals> {
    match section {
        Element::BoQ(bill) => bill.boq_info.as_ref()?.totals.as_deref(),
        Element::BoQInfo(info) => info.totals.as_deref(),
        Element::BoQCtgy(category) => category.totals.as_deref(),
        _ => None,
    }
}

/// The ID attribute of an element, if its type has one.
pub(super) fn id(element: Element<'_>) -> Option<&str> {
    let mut found = None;
    element.attributes(&mut |name, value| {
        if name == "ID" {
            found = Some(value);
        }
    });
    found
}
// GAEB 3.1 §2.7.5.2, 3.2–3.4 §4.5.2 and tgAccepted.
pub(super) fn alternative(accepted: Option<&String>, serial: Option<&Decimal>) -> bool {
    match accepted.map(String::as_str) {
        Some("AltAccept") => return false,
        Some("BasReject") => return true,
        _ => {}
    }
    serial.is_some_and(|s| {
        matches!(
            s.lexical().trim(),
            "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"
        )
    })
}

/// Whether a category is an unselected alternative or not applicable.
pub(super) fn dropped(category: &central::BoQCtgy) -> bool {
    alternative(category.accepted.as_ref(), category.alnb_ser_no.as_ref())
        || yes(category.not_appl_boq.as_ref())
}

// GAEB 3.1 §2.7.5.2, 3.2–3.4 §4.5.2 and tgBoQCtgy/NotApplBoQ.
pub(super) fn unselected(trail: &Trail<'_>) -> bool {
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
pub(super) fn category_parts(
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

fn required_part(part: Option<&str>, at: Origin, src: Source<'_>) -> Result<String, Diagnostic> {
    part.map(token)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| src.error(At::of(at), "gaeb.missing", "missing RNoPart"))
}

/// The OZ of a position whose trail ends at it.
pub(super) fn position_number(
    trail: &Trail<'_>,
    entry: Entry<'_>,
    src: Source<'_>,
) -> Result<PositionNumber, Diagnostic> {
    Ok(PositionNumber {
        categories: category_parts(trail, src)?,
        item: required_part(entry.part(), entry.at(), src)?,
        index: entry.index().map(token).map(str::to_owned),
    })
}

/// The observations the item rules read from one position.
pub(super) fn observed(entry: Entry<'_>, trail: &Trail<'_>) -> ObservedItem {
    let mut facts = entry.facts();
    // GAEB 3.2 §4.6.2, 3.3/3.4 §4.6.3: a position inside a bill or category
    // marked with CONo is a supplement position.
    let supplement = trail.iter().any(|(_, e)| match e {
        Element::BoQCtgy(c) => c.co_no.is_some(),
        Element::BoQ(b) => b.boq_info.as_ref().is_some_and(|i| i.co_no.is_some()),
        _ => false,
    });
    if supplement {
        facts.content.scope = crate::rules::contents::Scope::Supplement;
    }
    let mut sub_prices = vec![];
    if facts.content.lead.parts
        && let Some(item) = entry.item()
    {
        for part in &item.sub_descr {
            let price = part.facts();
            if !price.components.is_empty() {
                sub_prices.push((part.at.start(), price));
            }
        }
    }
    ObservedItem {
        is_markup: entry.is_markup(),
        id: entry.id().map(str::to_owned),
        offset: entry.at().start(),
        facts,
        total: None,
        sub_prices,
    }
}

/// Every position in item lists below an element, with its observations.
pub(super) fn observe_all(name: &'static str, root: Element<'_>) -> Vec<ObservedItem> {
    let mut out = Vec::new();
    walk(name, root, &mut |trail| {
        if let Some(entry) = Entry::of(trail) {
            out.push(observed(entry, trail));
        }
    });
    out
}

/// Every position in item lists below an element, with its trail, in document order.
pub(super) fn entries<'a>(
    name: &'static str,
    element: Element<'a>,
) -> Vec<(Vec<(&'static str, Element<'a>)>, Entry<'a>)> {
    let mut out = Vec::new();
    walk(name, element, &mut |trail: &Trail<'a>| {
        if let Some(entry) = Entry::of(trail) {
            out.push((trail.to_vec(), entry));
        }
    });
    out
}
