//! A numbered position of a bill, an item or a markup item, as a view that
//! borrows from the central model: what the rules, the price calculation
//! and the operations on a document read from it.

use super::section::{category_parts, required_part};
use crate::{
    Decimal, Diagnostic, PositionNumber,
    bill::{Markup, SupplementNumber},
    generated::central::{self, Element},
    locations::Source,
    model::{Origin, Trail, walk},
    pricing::{Measure, PriceTerms},
};

// tgRNoPart, tgRNoIndex and xs:ID derive from xs:token and exclude internal whitespace.
// XSD 1.0 Part 2 §§3.3.8, 4.3.6.
pub(crate) fn token(s: &str) -> &str {
    s.trim_matches([' ', '\n', '\r', '\t'])
}

/// A decimal read as a small whole number, such as tgSubDNo or tgALNSerNo.
pub(crate) fn whole<T: std::str::FromStr>(value: Option<&Decimal>) -> Option<T> {
    value?.lexical().trim().parse().ok()
}

pub(crate) fn yes(value: Option<&String>) -> bool {
    value.map(String::as_str) == Some("Yes")
}

// GAEB 3.1 §2.8.2.11, 3.2–3.4 §4.6.1 tgMarkupType.
pub(crate) fn markup(kind: Option<&str>) -> Markup {
    match kind {
        Some("AllInCat") => Markup::All,
        Some("IdentAsMark") => Markup::Marked,
        Some("ListInSubQty") => Markup::Listed,
        _ => Markup::Other,
    }
}

// GAEB 3.1 §2.7.5.2, 3.2–3.4 §4.5.2 and tgAccepted.
pub(crate) fn alternative(accepted: Option<&String>, serial: Option<&Decimal>) -> bool {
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

// GAEB Lib tgItem. Only the item's own fields are its price; SubDescr has
// its own fields which must not be added to the main price.
impl central::Item {
    pub(crate) fn terms(&self) -> PriceTerms<'_> {
        PriceTerms {
            quantity: self.qty.as_ref(),
            billed: self.bill_qty.as_ref(),
            unit_price: self.up.as_ref(),
            components: [
                self.up_comp1.as_ref(),
                self.up_comp2.as_ref(),
                self.up_comp3.as_ref(),
                self.up_comp4.as_ref(),
                self.up_comp5.as_ref(),
                self.up_comp6.as_ref(),
            ],
            discount: self.discount_pcnt.as_ref(),
            measure: Measure::of(yes(self.qty_tbd.as_ref()), yes(self.lump_sum_item.as_ref())),
            not_offered: yes(self.not_offered.as_ref()),
            cancelled: yes(self.not_appl.as_ref()),
        }
    }
}

impl central::SubDescr {
    pub(crate) fn terms(&self) -> PriceTerms<'_> {
        PriceTerms {
            quantity: self.qty.as_ref(),
            unit_price: self.up.as_ref(),
            components: [
                self.up_comp1.as_ref(),
                self.up_comp2.as_ref(),
                self.up_comp3.as_ref(),
                self.up_comp4.as_ref(),
                self.up_comp5.as_ref(),
                self.up_comp6.as_ref(),
            ],
            measure: Measure::of(yes(self.qty_tbd.as_ref()), false),
            ..PriceTerms::default()
        }
    }
}

/// A numbered position of an item list: an item or a markup item.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Entry<'a> {
    Item(&'a central::Item),
    Markup(&'a central::MarkupItem),
}

impl<'a> Entry<'a> {
    /// The position the last element of a trail is, if it lies in an item list.
    pub(crate) fn of(trail: &Trail<'a>) -> Option<Self> {
        let [.., (parent, _), (_, element)] = trail else {
            return None;
        };
        if *parent != "Itemlist" {
            return None;
        }
        match element {
            Element::Item(item) => Some(Self::Item(item)),
            Element::MarkupItem(item) => Some(Self::Markup(item)),
            _ => None,
        }
    }

    pub(crate) fn at(self) -> Origin {
        match self {
            Self::Item(x) => x.at,
            Self::Markup(x) => x.at,
        }
    }

    pub(crate) fn id(self) -> Option<&'a str> {
        match self {
            Self::Item(x) => x.id.as_deref(),
            Self::Markup(x) => x.id.as_deref(),
        }
    }

    pub(crate) const fn is_markup(self) -> bool {
        matches!(self, Self::Markup(_))
    }

    pub(crate) fn part(self) -> Option<&'a str> {
        match self {
            Self::Item(x) => x.r_no_part.as_deref(),
            Self::Markup(x) => x.r_no_part.as_deref(),
        }
    }

    pub(crate) fn index(self) -> Option<&'a str> {
        match self {
            Self::Item(x) => x.r_no_index.as_deref(),
            Self::Markup(x) => x.r_no_index.as_deref(),
        }
    }

    /// What the position states to be priced. A markup item states its
    /// discount and whether it applies; its percentage is not a unit price.
    pub(crate) fn terms(self) -> PriceTerms<'a> {
        match self {
            Self::Item(x) => x.terms(),
            Self::Markup(x) => PriceTerms {
                discount: x.discount_pcnt.as_ref(),
                cancelled: yes(x.not_appl.as_ref()),
                ..PriceTerms::default()
            },
        }
    }

    // tgItem/CONo and COStatus.
    pub(crate) fn change(self) -> (Option<&'a Decimal>, Option<&'a str>) {
        match self {
            Self::Item(x) => (x.co_no.as_ref(), x.co_status.as_deref()),
            Self::Markup(x) => (x.co_no.as_ref(), x.co_status.as_deref()),
        }
    }

    /// The supplement the position belongs to, by its `CONo`.
    pub(crate) fn supplement(self) -> Option<SupplementNumber> {
        whole::<u16>(self.change().0).and_then(SupplementNumber::new)
    }

    /// Whether the total of the position is left out of the sums of its
    /// bill by what the position itself states: a provisional position
    /// without total or an alternative (GAEB 3.1 §2.7.5.2–3, 3.2–3.4 §4.5.2–3).
    pub(crate) fn unit_only(self) -> bool {
        let (provis, accepted) = self.provisional();
        let left_out = match accepted.map(String::as_str) {
            Some("Yes") => false,
            Some("No") => true,
            _ => provis.map(String::as_str) == Some("WithoutTotal"),
        };
        left_out || alternative(self.accepted(), self.serial())
    }

    pub(crate) fn description(self) -> Option<&'a central::Description> {
        match self {
            Self::Item(x) => x.description.as_deref(),
            Self::Markup(x) => x.description.as_deref(),
        }
    }

    pub(crate) fn total(self) -> Option<&'a Decimal> {
        match self {
            Self::Item(x) => x.it.as_ref(),
            Self::Markup(x) => x.it.as_ref(),
        }
    }

    pub(crate) fn accepted(self) -> Option<&'a String> {
        match self {
            Self::Item(x) => x.accepted.as_ref(),
            Self::Markup(x) => x.accepted.as_ref(),
        }
    }

    pub(crate) fn serial(self) -> Option<&'a Decimal> {
        match self {
            Self::Item(x) => x.aln_ser_no.as_ref(),
            Self::Markup(x) => x.aln_ser_no.as_ref(),
        }
    }

    pub(crate) fn provisional(self) -> (Option<&'a String>, Option<&'a String>) {
        match self {
            Self::Item(x) => (x.provis.as_ref(), x.provis_accpt.as_ref()),
            Self::Markup(x) => (x.provis.as_ref(), x.provis_accpt.as_ref()),
        }
    }

    pub(crate) fn item(self) -> Option<&'a central::Item> {
        match self {
            Self::Item(x) => Some(x),
            Self::Markup(_) => None,
        }
    }

    pub(crate) fn markup(self) -> Option<&'a central::MarkupItem> {
        match self {
            Self::Item(_) => None,
            Self::Markup(x) => Some(x),
        }
    }
}

/// The OZ of a position whose trail ends at it.
pub(crate) fn position_number(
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
pub(crate) fn entries<'a>(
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
