//! Assignments to catalogues.

use bimrails_gaeb_derive::Gaeb;

/// Assignment to an entry of a catalogue.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct CatalogueAssignment {
    /// Identifier of the catalogue.
    #[gaeb(path = "CtlgID", required, max_len = "100")]
    pub catalogue_id: Option<String>,
    /// Key of the entry.
    #[gaeb(path = "CtlgCode", required, max_len = "100")]
    pub code: Option<String>,
    /// Quantity assigned to the entry.
    #[gaeb(path = "Quantity", since = "3.3")]
    pub quantity: Option<CatalogueQuantity>,
}

/// Quantity of a catalogue assignment.
#[derive(Debug, Clone, Default, PartialEq, Eq, Gaeb)]
pub struct CatalogueQuantity {
    /// The quantity.
    #[gaeb(text, required, digits = "16,6")]
    pub value: Option<String>,
    /// Absolute or percentage.
    #[gaeb(attr = "Type")]
    pub kind: Option<QuantityKind>,
}

/// Kind of a catalogue quantity.
#[derive(Debug, Clone, PartialEq, Eq, Gaeb)]
pub enum QuantityKind {
    /// Absolute quantity.
    #[gaeb(value = "Absolut")]
    Absolute,
    /// Percentage.
    #[gaeb(value = "Pct")]
    Percent,
    /// A value outside the schema; not written.
    #[gaeb(other)]
    Other(String),
}
