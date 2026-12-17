//! Reads bills of quantities from the central model: the facts that several
//! projections share, such as markup kinds, adjustments and VAT rates.

use super::Source;
pub(crate) use crate::bill::entry::{Entry, alternative, markup, token, whole, yes};
pub(crate) use crate::bill::section::{
    adjustment, bills, categories, component_labels, id, totals,
};
use crate::{
    At, Diagnostic, PositionNumber,
    generated::central::{self, Element},
    model::{Origin, Trail, walk},
};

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
