//! Position numbering, breakdown levels and markup references shared by all bill documents.

pub(crate) mod entry;
pub(crate) mod section;

use crate::Decimal;

// GAEB tgCONo reserves 0 for the main contract and 999 for the entire order.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct SupplementNumber(u16);

impl SupplementNumber {
    pub(crate) fn new(number: u16) -> Option<Self> {
        (1..999).contains(&number).then_some(Self(number))
    }
}

/// A borrowed line from a bill, invoice, supplier order or quantity determination.
/// Missing terms stay absent. Values are the declared amounts before recalculation.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Line<'a> {
    /// Identifier in this document, when provided.
    pub id: Option<&'a str>,
    /// Complete OZ. Supplier orders need not use bill numbering.
    pub number: Option<PositionNumber>,
    /// Stated, billed or ordered quantity.
    pub quantity: Option<&'a Decimal>,
    /// Stated unit price.
    pub unit_price: Option<&'a Decimal>,
    /// Declared item amount or markup.
    pub total: Option<&'a Decimal>,
    /// Opening element, for use with [`crate::Document::locate`].
    pub source: crate::Span,
}

/// An ordinary position before assignment to a category.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct ItemData<'a> {
    /// ID unique within the target document.
    pub id: &'a str,
    /// Local OZ part, retaining leading zeroes.
    pub number: &'a str,
    /// Optional last character of the OZ.
    pub index: Option<&'a str>,
    /// Declared quantity.
    pub quantity: &'a Decimal,
    /// Unit of measure.
    pub unit: &'a str,
    /// Plain short description.
    pub short_text: &'a str,
}

impl<'a> ItemData<'a> {
    /// Create a position without a final index.
    #[must_use]
    pub fn new(
        id: &'a str,
        number: &'a str,
        quantity: &'a Decimal,
        unit: &'a str,
        short_text: &'a str,
    ) -> Self {
        Self {
            id,
            number,
            index: None,
            quantity,
            unit,
            short_text,
        }
    }
}

/// A bill position, distinguished by all category parts and its optional index.
/// The parts retain their original spelling, including leading zeroes.
#[derive(Clone, Debug, Default, Eq, Hash, PartialEq)]
#[non_exhaustive]
pub struct PositionNumber {
    /// Category numbers, outermost first.
    pub categories: Vec<String>,
    /// Item number within the category.
    pub item: String,
    /// Optional final character of the OZ.
    pub index: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Part {
    Lot,
    Category,
    Item,
    Index,
}

impl Part {
    // GAEB 3.1 §5.4, 3.2 §11.2.4, 3.3 §11.2.3, 3.4 §12.2.3 BoQBkdn 1.
    pub(crate) fn allows_label(&self) -> bool {
        *self == Self::Category
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Alignment {
    Left,
    Right,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Level {
    pub part: Part,
    pub width: u8,
    pub numeric: bool,
    pub alignment: Option<Alignment>,
    pub label: Option<String>,
    pub width_spelling: String,
}

#[derive(Clone, Debug)]
pub(crate) enum Markup {
    All,
    Marked,
    Listed,
    Other,
}

#[derive(Clone, Debug)]
pub(crate) struct MarkupReference {
    pub id: String,
    pub portion: Option<Portion>,
}

/// The part of a referenced position a `ListInSubQty` markup covers
/// (GAEB 3.2–3.4 §4.5.4, `MarkupItem` rule 3). Without one, the whole position.
#[derive(Clone, Debug)]
pub(crate) enum Portion {
    /// `SubQty` priced at the position's unit price.
    Quantity(Decimal),
    /// In an invoice: `SubQty` as a share of the contract `Qty`, applied to
    /// the billed amount, since markups are billed proportionally (GAEB 3.2
    /// §8.4.10, 3.3/3.4 §§8.1.3.9, 8.2.2.9).
    Share {
        sub: Decimal,
        contract: Option<Decimal>,
    },
}
